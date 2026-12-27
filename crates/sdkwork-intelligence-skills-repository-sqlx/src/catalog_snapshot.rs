//! In-process snapshot of one tenant's marketplace skill catalog.
//!
//! The marketplace skill listing already reads the `skill_catalog_card`
//! materialized view for an unfiltered page, but it still pays one round trip
//! for the usability guard, one for the rank-ordered page and one for the total
//! on every request. This module keeps the whole tenant's card set in the
//! process, in the same `catalog_rank` order, so an unfiltered page is a slice
//! of memory and the read-model statement stays the fallback.
//!
//! The snapshot is keyed to the tenant's `skills_catalog_read_state` row: catalog
//! writes bump that row inside their own transaction, the catalog-sync loader
//! bumps it after its mirror commit, and the materialized view refresh marks the
//! cache dirty once the view moved. A database whose state row does not exist
//! yet reports "no generation", so every tick refills.
//!
//! Only an unfiltered, policy-open request whose tenant view is entirely visible
//! uses the snapshot. A keyword, a category selector, an enabled role policy, a
//! tenant without usable cards or another tenant keeps the existing page path.

use async_trait::async_trait;
use sdkwork_skills_contract::SkillRecord;
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::CatalogViewFilter;
use sdkwork_utils_rust::OffsetListPageParams;
use sdkwork_web_bootstrap::CatalogLoader;
use sqlx::{PgPool, Row};

use crate::postgres::{
    catalog_card_usable, catalog_state_count_applies, row_to_skill, CATALOG_CARD_COUNT_SQL,
    CATALOG_CARD_SNAPSHOT_SQL,
};

/// The catalog generation probe: one primary-key read per refresh tick.
pub(crate) const SKILL_CATALOG_REVISION_SQL: &str =
    "SELECT revision FROM skills_catalog_read_state WHERE tenant_id = $1";

/// Generation and maintained size in the same primary-key read, for a fill.
const SKILL_CATALOG_STATE_SQL: &str =
    "SELECT revision, item_count FROM skills_catalog_read_state WHERE tenant_id = $1";

/// Seeds the tenant's read-state row from a fill that already counted the view.
const SEED_CATALOG_READ_STATE_SQL: &str = "INSERT INTO skills_catalog_read_state \
     (tenant_id, revision, item_count, refreshed_at) \
     VALUES ($1, 1, $2, CURRENT_TIMESTAMP) \
     ON CONFLICT (tenant_id) DO NOTHING";

/// One tenant's ordered catalog card rows plus the generation they represent.
///
/// `rows` is the `skill_catalog_card` projection in `catalog_rank` order, so a
/// page is a slice of this vector and `total_items` is the same total the
/// read-model page reports.
#[derive(Debug, Clone)]
pub struct SkillCatalogSnapshot {
    /// The tenant these cards belong to; another tenant keeps the SQL path.
    pub tenant_id: u64,
    /// The single organization every card in this snapshot belongs to, when
    /// the tenant view holds exactly one organization lane. A multi-organization
    /// tenant has `None`, so no caller can read another organization's cards
    /// through the tenant-wide snapshot.
    pub organization_id: Option<u64>,
    /// The `skills_catalog_read_state.revision` the rows were read at.
    pub generation: u64,
    /// The tenant catalog size at `generation`.
    pub total_items: i64,
    /// Whether the tenant's view may serve the unfiltered page: it is populated
    /// and holds no visibility-scoped rows the live predicate would hide.
    pub card_usable: bool,
    /// Catalog card rows in `catalog_rank` order.
    pub rows: Vec<SkillRecord>,
}

/// Reads and publishes one tenant's skill catalog snapshot.
pub struct SkillCatalogLoader {
    pool: PgPool,
    tenant_id: u64,
    window_rows: i64,
}

impl SkillCatalogLoader {
    /// Build a loader for one tenant, pinning the default head of the ranking.
    pub fn new(pool: PgPool, tenant_id: u64) -> Self {
        Self {
            pool,
            tenant_id,
            window_rows: DEFAULT_SNAPSHOT_WINDOW_ROWS,
        }
    }

    /// Pin `window_rows` leading cards instead of the default head.
    pub fn with_window_rows(mut self, window_rows: i64) -> Self {
        self.window_rows = window_rows.max(0);
        self
    }

    /// The tenant this loader snapshots.
    pub fn tenant_id(&self) -> u64 {
        self.tenant_id
    }
}

/// Rows one tenant may pin in memory: the first pages readers actually open.
///
/// The catalog holds hundreds of thousands of rows, so pinning all of them would
/// cost a hundred-odd megabytes per tenant per process. The snapshot therefore
/// holds the head of the ranking; a page past it is answered by the indexed
/// `catalog_rank` range read, which is sub-millisecond at any depth.
const DEFAULT_SNAPSHOT_WINDOW_ROWS: i64 = 4_096;

/// The row ceiling to snapshot, from `<PREFIX>_CATALOG_SNAPSHOT_ROWS`.
///
/// `0` disables the window (the whole view), which is only appropriate for a
/// small tenant; a negative or unparsable value falls back to the default.
pub fn snapshot_window_rows_from_env(prefix: &str) -> i64 {
    std::env::var(format!("{prefix}_CATALOG_SNAPSHOT_ROWS"))
        .ok()
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .filter(|value| *value >= 0)
        .unwrap_or(DEFAULT_SNAPSHOT_WINDOW_ROWS)
}

/// Reads one tenant's catalog head out of the materialized card read model.
///
/// The view is read in `catalog_rank` order up to `window_rows`, which is the
/// order the paged statement slices. The state row is read first: a write that
/// commits after it bumps the revision, so the next probe notices and refills. A
/// missing state row means "no generation" (`0`) and the refresher refills every
/// tick.
pub async fn read_skill_catalog(
    pool: &PgPool,
    tenant_id: u64,
    window_rows: i64,
) -> Result<SkillCatalogSnapshot, String> {
    let state = sqlx::query(SKILL_CATALOG_STATE_SQL)
        .bind(i64::try_from(tenant_id).map_err(|_| "tenant_id exceeds i64".to_string())?)
        .fetch_optional(pool)
        .await
        .map_err(|error| format!("read skill catalog state failed: {error}"))?;
    let missing_state_row = state.is_none();
    let (generation, total_hint) = match state.as_ref() {
        Some(row) => {
            let revision = row
                .try_get::<i64, _>("revision")
                .map_err(|error| format!("decode skill catalog revision failed: {error}"))?;
            let item_count = row
                .try_get::<i64, _>("item_count")
                .map_err(|error| format!("decode skill catalog size failed: {error}"))?;
            let revision = u64::try_from(revision)
                .map_err(|_| "skill catalog revision is negative".to_string())?;
            // A negative count means a content write invalidated the materialized
            // projection. Keep the old rows in memory for diagnostics, but force
            // `card_usable = false` so every listing uses the live SQL path until
            // the next successful card refresh publishes an accurate total.
            (revision, (item_count >= 0).then_some(item_count))
        }
        None => (0, None),
    };

    let organization_id = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT CASE WHEN COUNT(DISTINCT organization_id) = 1
                     THEN MIN(organization_id) ELSE NULL END
         FROM skill_catalog_card WHERE tenant_id = $1",
    )
    .bind(i64::try_from(tenant_id).map_err(|_| "tenant_id exceeds i64".to_string())?)
    .fetch_one(pool)
    .await
    .map_err(|error| format!("read skill catalog organization scope failed: {error}"))?
    .map(|value| {
        u64::try_from(value)
            .map_err(|_| "skill catalog organization_id is negative".to_string())
    })
    .transpose()?;

    let card_usable = catalog_card_usable(pool, tenant_id, None)
        .await
        .map_err(|error| error.to_string())?;

    let rows = sqlx::query(CATALOG_CARD_SNAPSHOT_SQL)
        .bind(i64::try_from(tenant_id).map_err(|_| "tenant_id exceeds i64".to_string())?)
        .bind(window_rows.max(0))
        .fetch_all(pool)
        .await
        .map_err(|error| format!("read skill catalog cards failed: {error}"))?;
    let rows = rows
        .iter()
        .map(row_to_skill)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    // A tenant with no read-state row would otherwise recompute the exact total
    // on every listing. The snapshot only holds the head of the ranking now, so
    // the total comes from the view's own count; seeding the row from it keeps
    // the maintained count correct from the first boot.
    let total_items = match total_hint {
        Some(count) => count,
        None => {
            let count = sqlx::query_scalar::<_, i64>(CATALOG_CARD_COUNT_SQL)
                .bind(i64::try_from(tenant_id).map_err(|_| "tenant_id exceeds i64".to_string())?)
                .fetch_one(pool)
                .await
                .map_err(|error| format!("count skill catalog cards failed: {error}"))?;
            if missing_state_row {
                let _ = seed_catalog_read_state(pool, tenant_id, count).await;
            }
            count
        }
    };
    Ok(SkillCatalogSnapshot {
        tenant_id,
        organization_id,
        generation,
        total_items,
        card_usable,
        rows,
    })
}

/// Create the tenant's read-state row from a fill that already counted the view.
///
/// Best-effort: a role that cannot write the row still serves the snapshot, with
/// the measured total for this generation.
async fn seed_catalog_read_state(
    pool: &PgPool,
    tenant_id: u64,
    item_count: i64,
) -> Result<(), String> {
    sqlx::query(SEED_CATALOG_READ_STATE_SQL)
        .bind(i64::try_from(tenant_id).map_err(|_| "tenant_id exceeds i64".to_string())?)
        .bind(item_count)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|error| format!("seed skill catalog read state failed: {error}"))
}

#[async_trait]
impl CatalogLoader for SkillCatalogLoader {
    type Item = SkillCatalogSnapshot;

    async fn probe(&self) -> Result<Option<u64>, String> {
        let row = sqlx::query(SKILL_CATALOG_REVISION_SQL)
            .bind(i64::try_from(self.tenant_id).map_err(|_| "tenant_id exceeds i64".to_string())?)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| format!("probe skill catalog generation failed: {error}"))?;
        match row {
            Some(row) => {
                let revision = row
                    .try_get::<i64, _>("revision")
                    .map_err(|error| format!("decode skill catalog revision failed: {error}"))?;
                let revision = u64::try_from(revision)
                    .map_err(|_| "skill catalog revision is negative".to_string())?;
                Ok(Some(revision))
            }
            // No state row: report "no generation" so every tick refills.
            None => Ok(None),
        }
    }

    async fn fill(&self) -> Result<(u64, Self::Item), String> {
        let snapshot = read_skill_catalog(&self.pool, self.tenant_id, self.window_rows).await?;
        Ok((snapshot.generation, snapshot))
    }
}

/// Slices one page out of the snapshot, or `None` when the request is not the
/// unfiltered shape the read model already serves.
///
/// The guard is exactly [`catalog_state_count_applies`] plus the view usability
/// the paged read checks before choosing the card statement, so the snapshot
/// and the fallback cannot disagree about which requests they answer.
pub(crate) fn page_from_snapshot(
    snapshot: &SkillCatalogSnapshot,
    tenant_id: u64,
    organization_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> Option<(Vec<SkillRecord>, i64)> {
    if snapshot.tenant_id != tenant_id
        || snapshot.organization_id != Some(organization_id)
        || !snapshot.card_usable
        || !catalog_state_count_applies(keyword, filter, visibility)
    {
        return None;
    }
    let offset = usize::try_from(params.offset).ok()?;
    let page_size = usize::try_from(params.page_size).ok()?;
    // A page may be served from memory when every row it can return is pinned:
    // either the whole page sits inside the head, or the page runs past the true
    // end of the catalog, where a short page *is* the correct answer. A page
    // that stops inside the head but asks for rows beyond it would come back
    // short, and one wholly past the head would come back empty — both fall back
    // to the indexed range read, which answers at any depth.
    let window = i64::try_from(snapshot.rows.len()).unwrap_or(i64::MAX);
    let requested_end = params.offset.saturating_add(params.page_size);
    if requested_end > window && requested_end < snapshot.total_items {
        return None;
    }
    let items = snapshot
        .rows
        .iter()
        .skip(offset)
        .take(page_size)
        .cloned()
        .collect();
    Some((items, snapshot.total_items))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::postgres::list_skills_page;
    use sdkwork_skills_contract::SkillVisibility;
    use sdkwork_utils_rust::data_visibility::{VisibilityPolicy, VisibilityViewer};
    use sdkwork_web_bootstrap::CatalogCache;
    use sqlx::postgres::PgPoolOptions;
    use std::sync::Arc;

    fn open_visibility() -> VisibilityFilter {
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default())
    }

    fn restricted_visibility() -> VisibilityFilter {
        VisibilityFilter::new(
            &VisibilityPolicy::role_restricted(),
            VisibilityViewer::default(),
        )
    }

    fn page(page: i64, page_size: i64) -> OffsetListPageParams {
        OffsetListPageParams {
            page,
            page_size,
            offset: (page - 1) * page_size,
        }
    }

    fn record(key: &str) -> SkillRecord {
        SkillRecord {
            id: 1,
            uuid: format!("skill.{key}"),
            tenant_id: 100_001,
            organization_id: 0,
            skill_key: key.to_string(),
            package_key: format!("pkg-{key}"),
            package_id: 1,
            name: key.to_string(),
            summary: None,
            description: None,
            market_status: "published".to_string(),
            visibility: SkillVisibility::Tenant,
            review_status: "approved".to_string(),
            categories: Vec::new(),
            enabled: true,
            featured: false,
            install_count: 0,
            tags: Vec::new(),
            allowed_role_codes: Vec::new(),
            version: 1,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
            deleted_at: None,
        }
    }

    fn snapshot(rows: Vec<SkillRecord>) -> SkillCatalogSnapshot {
        SkillCatalogSnapshot {
            tenant_id: 100_001,
            organization_id: Some(0),
            generation: 3,
            total_items: i64::try_from(rows.len()).expect("row count fits i64"),
            card_usable: true,
            rows,
        }
    }

    fn cache(snapshot: SkillCatalogSnapshot) -> Arc<CatalogCache<SkillCatalogSnapshot>> {
        let cache = Arc::new(CatalogCache::new("skills-test"));
        cache.publish(snapshot.generation, snapshot);
        cache
    }

    /// A pool whose statements can never run: any query fails to connect.
    ///
    /// The acquire timeout is short so the two tests that prove a statement was
    /// reached fail fast instead of waiting for the default 30 s acquire.
    fn unreachable_pool() -> PgPool {
        PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_millis(200))
            .connect_lazy("postgres://catalog:catalog@127.0.0.1:1/unreachable")
            .expect("build a lazy test pool")
    }

    fn assert_reached_the_pool(error: &sdkwork_intelligence_skills_service::SkillsServiceError) {
        let text = error.to_string().to_lowercase();
        assert!(
            text.contains("refused") || text.contains("connect"),
            "the request reached the pool: {error}"
        );
    }

    #[test]
    fn unfiltered_page_is_a_slice_of_the_rank_ordered_snapshot() {
        let snapshot = snapshot(vec![record("alpha"), record("beta"), record("gamma")]);
        let (items, total) = page_from_snapshot(
            &snapshot,
            100_001,
            0,
            page(2, 2),
            None,
            &CatalogViewFilter::all_data(),
            &open_visibility(),
        )
        .expect("the unfiltered page is served from the snapshot");
        assert_eq!(
            items
                .iter()
                .map(|item| item.skill_key.as_str())
                .collect::<Vec<_>>(),
            vec!["gamma"]
        );
        assert_eq!(total, 3, "the total is the tenant catalog size");
    }

    #[test]
    fn filtering_policy_and_unusable_views_never_read_the_snapshot() {
        let snapshot = snapshot(vec![record("alpha")]);
        let all = CatalogViewFilter::all_data();
        let open = open_visibility();

        assert!(page_from_snapshot(&snapshot, 100_001, 0, page(1, 20), None, &all, &open).is_some());
        assert!(
            page_from_snapshot(&snapshot, 100_001, 0, page(1, 20), Some("alpha"), &all, &open)
                .is_none()
        );
        assert!(page_from_snapshot(
            &snapshot,
            100_001,
            0,
            page(1, 20),
            None,
            &CatalogViewFilter::from_query(Some("coding"), None),
            &open
        )
        .is_none());
        assert!(page_from_snapshot(
            &snapshot,
            100_001,
            0,
            page(1, 20),
            None,
            &all,
            &restricted_visibility()
        )
        .is_none());
        assert!(page_from_snapshot(&snapshot, 200_002, 0, page(1, 20), None, &all, &open).is_none());

        let unusable = SkillCatalogSnapshot {
            card_usable: false,
            ..snapshot
        };
        assert!(
            page_from_snapshot(&unusable, 100_001, 0, page(1, 20), None, &all, &open).is_none(),
            "a tenant with scoped cards keeps the live statement"
        );
    }

    #[test]
    fn one_organization_never_reads_another_organizations_snapshot() {
        let snapshot = snapshot(vec![record("alpha")]);
        let all = CatalogViewFilter::all_data();
        let open = open_visibility();

        assert!(
            page_from_snapshot(&snapshot, 100_001, 0, page(1, 20), None, &all, &open).is_some(),
            "the organization that owns the snapshotted cards uses the snapshot"
        );
        assert!(
            page_from_snapshot(&snapshot, 100_001, 42, page(1, 20), None, &all, &open).is_none(),
            "a foreign organization falls back to the exact-scope SQL statement"
        );
        let multi_organization = SkillCatalogSnapshot {
            organization_id: None,
            ..snapshot
        };
        assert!(
            page_from_snapshot(&multi_organization, 100_001, 0, page(1, 20), None, &all, &open)
                .is_none(),
            "a tenant snapshot holding several organizations never serves an organization lane"
        );
    }

    #[tokio::test]
    async fn an_unfiltered_request_does_not_run_the_page_statement() {
        let cache = cache(snapshot(vec![record("alpha"), record("beta")]));
        let (items, total) = list_skills_page(
            &unreachable_pool(),
            Some(cache.as_ref()),
            100_001,
            0,
            0,
            page(1, 20),
            None,
            &CatalogViewFilter::all_data(),
            &open_visibility(),
        )
        .await
        .expect("an unfiltered page over a populated snapshot must not touch the pool");
        assert_eq!(
            items
                .iter()
                .map(|item| item.skill_key.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "beta"]
        );
        assert_eq!(total, 2);
    }

    #[tokio::test]
    async fn a_keyword_request_still_runs_the_page_statement() {
        let cache = cache(snapshot(vec![record("alpha")]));
        let error = list_skills_page(
            &unreachable_pool(),
            Some(cache.as_ref()),
            100_001,
            0,
            0,
            page(1, 20),
            Some("alpha"),
            &CatalogViewFilter::all_data(),
            &open_visibility(),
        )
        .await
        .err()
        .expect("a keyword request must run the page statement");
        assert_reached_the_pool(&error);
    }

    #[tokio::test]
    async fn an_empty_cache_falls_back_to_the_page_statement() {
        let empty = Arc::new(CatalogCache::<SkillCatalogSnapshot>::new("skills-test"));
        let error = list_skills_page(
            &unreachable_pool(),
            Some(empty.as_ref()),
            100_001,
            0,
            0,
            page(1, 20),
            None,
            &CatalogViewFilter::all_data(),
            &open_visibility(),
        )
        .await
        .err()
        .expect("an unpublished cache must fall back to the page statement");
        assert_reached_the_pool(&error);
    }

    #[test]
    fn the_loader_reads_the_documented_state_columns() {
        assert_eq!(
            SKILL_CATALOG_REVISION_SQL,
            "SELECT revision FROM skills_catalog_read_state WHERE tenant_id = $1"
        );
        assert_eq!(
            SKILL_CATALOG_STATE_SQL,
            "SELECT revision, item_count FROM skills_catalog_read_state WHERE tenant_id = $1"
        );
        // The snapshot pins the head of the ranking instead of the whole view:
        // hundreds of thousands of cards would cost a hundred-odd megabytes per
        // tenant, and a page past the head is one indexed range read anyway.
        assert!(CATALOG_CARD_SNAPSHOT_SQL.contains("FROM skill_catalog_card c"));
        assert!(CATALOG_CARD_SNAPSHOT_SQL.contains("JOIN skills_package p ON p.id = c.package_id"));
        assert!(CATALOG_CARD_SNAPSHOT_SQL.contains("p.package_key AS package_key"));
        assert!(CATALOG_CARD_SNAPSHOT_SQL.contains("ORDER BY c.catalog_rank"));
        assert!(CATALOG_CARD_SNAPSHOT_SQL.contains("c.catalog_rank <= $2"));
        assert!(!CATALOG_CARD_SNAPSHOT_SQL.contains("LIMIT"));
        assert!(!CATALOG_CARD_SNAPSHOT_SQL.contains("OFFSET"));
        assert_eq!(DEFAULT_SNAPSHOT_WINDOW_ROWS, 4_096);
    }

    #[test]
    fn a_page_outside_the_pinned_head_falls_back_to_the_range_read() {
        let snapshot = SkillCatalogSnapshot {
            tenant_id: 1,
            organization_id: Some(0),
            generation: 1,
            total_items: 10_000,
            card_usable: true,
            rows: (0..100)
                .map(|index| record(&format!("skill-{index}")))
                .collect(),
        };
        let unfiltered = open_visibility();
        let filter = CatalogViewFilter::default();
        // Inside the head: served from memory, and the total is the tenant size.
        let served = page_from_snapshot(&snapshot, 1, 0, page(1, 48), None, &filter, &unfiltered)
            .expect("a head page is served from the snapshot");
        assert_eq!(48, served.0.len());
        assert_eq!(10_000, served.1);
        // The window ends at row 100 while the catalog continues to 10,000, so a
        // page straddling that edge must not be answered short from the head.
        assert!(page_from_snapshot(&snapshot, 1, 0, page(3, 48), None, &filter, &unfiltered).is_none());
        // Past the head: the range read answers at any depth.
        assert!(page_from_snapshot(&snapshot, 1, 0, page(100, 48), None, &filter, &unfiltered).is_none());

        // When the head *is* the whole catalog, the last page is legitimately
        // short and the snapshot still answers it.
        let small = SkillCatalogSnapshot {
            tenant_id: 1,
            organization_id: Some(0),
            generation: 1,
            total_items: 100,
            card_usable: true,
            rows: (0..100)
                .map(|index| record(&format!("small-{index}")))
                .collect(),
        };
        let tail = page_from_snapshot(&small, 1, 0, page(3, 48), None, &filter, &unfiltered)
            .expect("the last page of a fully pinned catalog is served");
        assert_eq!(4, tail.0.len());
        assert_eq!(100, tail.1);
    }
}
