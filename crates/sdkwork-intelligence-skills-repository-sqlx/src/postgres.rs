use sdkwork_database_id::SnowflakeIdGenerator;
use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use sdkwork_intelligence_skills_service::{
    FeaturedShelfAdminRecord, SkillsResult, SkillsServiceError, UpsertFeaturedShelfCommand,
};
use sdkwork_skills_contract::{
    normalize_allowed_role_codes, PublicMarketPublicationRecord, SkillArtifactRecord,
    SkillArtifactSource, SkillArtifactStatus, SkillCapabilityRecord, SkillCategoryRecord,
    SkillInstallationRecord, SkillLifecycleStatus, SkillPackageRecord, SkillPackageSummary,
    SkillRecord, SkillVisibility, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::{role_restricted_predicate, VisibilityFilter};
use sdkwork_utils_rust::{CatalogViewFilter, OffsetListPageParams, LIST_TOTAL_SQL_COLUMN};
use sdkwork_web_bootstrap::CatalogCache;
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::BTreeMap;

use crate::catalog_snapshot::{page_from_snapshot, SkillCatalogSnapshot};
use crate::json_util::{
    json_value_from_text, json_value_to_text, string_list_from_json, string_list_to_json,
    string_map_from_json, timestamp_to_rfc3339,
};
use crate::support::{
    artifact_status, capability_risk, int64_to_uint64, invocation, lifecycle, map_sqlx, new_uuid,
    next_id, optional_int64_to_uint64, optional_uint64_to_int64, search_pattern, subject_kind,
    uint64_to_int64, visibility,
};

fn row_to_package(row: &sqlx::postgres::PgRow) -> SkillsResult<SkillPackageRecord> {
    Ok(SkillPackageRecord {
        id: int64_to_uint64(row.try_get("id").map_err(map_sqlx)?, "id")?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: int64_to_uint64(row.try_get("tenant_id").map_err(map_sqlx)?, "tenant_id")?,
        organization_id: int64_to_uint64(
            row.try_get("organization_id").map_err(map_sqlx)?,
            "organization_id",
        )?,
        owner_user_id: int64_to_uint64(
            row.try_get("owner_user_id").map_err(map_sqlx)?,
            "owner_user_id",
        )?,
        skill_key: row.try_get("skill_key").map_err(map_sqlx)?,
        package_key: row.try_get("package_key").map_err(map_sqlx)?,
        code: row.try_get("code").map_err(map_sqlx)?,
        display_name: row.try_get("display_name").map_err(map_sqlx)?,
        summary: row.try_get("summary").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        categories: string_list_from_json(
            &row.try_get::<String, _>("category_codes_json")
                .map_err(map_sqlx)?,
            "category_codes_json",
        )?,
        tags: string_list_from_json(
            &row.try_get::<String, _>("tags_json").map_err(map_sqlx)?,
            "tags_json",
        )?,
        allowed_role_codes: string_list_from_json(
            &row.try_get::<String, _>("allowed_role_codes_json")
                .map_err(map_sqlx)?,
            "allowed_role_codes_json",
        )?,
        cover_ref: row.try_get("cover_ref").map_err(map_sqlx)?,
        screenshot_refs: string_list_from_json(
            &row.try_get::<String, _>("screenshot_refs_json")
                .map_err(map_sqlx)?,
            "screenshot_refs_json",
        )?,
        status: lifecycle(row.try_get("status").map_err(map_sqlx)?)?,
        visibility: visibility(row.try_get("visibility").map_err(map_sqlx)?)?,
        featured: row.try_get::<i16, _>("featured").map_err(map_sqlx)? != 0,
        sort_weight: row.try_get("sort_weight").map_err(map_sqlx)?,
        version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

pub(crate) fn row_to_skill(row: &sqlx::postgres::PgRow) -> SkillsResult<SkillRecord> {
    Ok(SkillRecord {
        id: int64_to_uint64(row.try_get("id").map_err(map_sqlx)?, "id")?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: int64_to_uint64(row.try_get("tenant_id").map_err(map_sqlx)?, "tenant_id")?,
        organization_id: int64_to_uint64(
            row.try_get("organization_id").map_err(map_sqlx)?,
            "organization_id",
        )?,
        skill_key: row.try_get("skill_key").map_err(map_sqlx)?,
        package_key: row.try_get("package_key").map_err(map_sqlx)?,
        package_id: int64_to_uint64(row.try_get("package_id").map_err(map_sqlx)?, "package_id")?,
        name: row.try_get("display_name").map_err(map_sqlx)?,
        summary: row.try_get("summary").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        market_status: row.try_get("market_status").map_err(map_sqlx)?,
        visibility: visibility(row.try_get("visibility").map_err(map_sqlx)?)?,
        review_status: row.try_get("review_status").map_err(map_sqlx)?,
        categories: string_list_from_json(
            &row.try_get::<String, _>("category_codes_json")
                .map_err(map_sqlx)?,
            "category_codes_json",
        )?,
        enabled: row.try_get::<i16, _>("enabled").map_err(map_sqlx)? != 0,
        featured: row.try_get::<i16, _>("featured").map_err(map_sqlx)? != 0,
        install_count: int64_to_uint64(
            row.try_get("install_count").map_err(map_sqlx)?,
            "install_count",
        )?,
        tags: string_list_from_json(
            &row.try_get::<String, _>("tags_json").map_err(map_sqlx)?,
            "tags_json",
        )?,
        allowed_role_codes: string_list_from_json(
            &row.try_get::<String, _>("allowed_role_codes_json")
                .map_err(map_sqlx)?,
            "allowed_role_codes_json",
        )?,
        version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_category(row: &sqlx::postgres::PgRow) -> SkillsResult<SkillCategoryRecord> {
    Ok(SkillCategoryRecord {
        id: int64_to_uint64(row.try_get("id").map_err(map_sqlx)?, "id")?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: int64_to_uint64(row.try_get("tenant_id").map_err(map_sqlx)?, "tenant_id")?,
        organization_id: int64_to_uint64(
            row.try_get("organization_id").map_err(map_sqlx)?,
            "organization_id",
        )?,
        category_type: row.try_get("category_type").map_err(map_sqlx)?,
        code: row.try_get("code").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        parent_id: optional_int64_to_uint64(
            row.try_get("parent_id").map_err(map_sqlx)?,
            "parent_id",
        )?,
        sort_weight: row.try_get("sort_weight").map_err(map_sqlx)?,
        icon_ref: row.try_get("icon_ref").map_err(map_sqlx)?,
        tags: string_list_from_json(
            row.try_get::<serde_json::Value, _>("tags_json")
                .map_err(map_sqlx)?
                .to_string()
                .as_str(),
            "tags_json",
        )?,
        attributes: string_map_from_json(
            row.try_get::<serde_json::Value, _>("attributes_json")
                .map_err(map_sqlx)?
                .to_string()
                .as_str(),
            "attributes_json",
        )?,
        permission_code: row.try_get("permission_code").map_err(map_sqlx)?,
        visible: row.try_get::<i16, _>("visible").map_err(map_sqlx)? != 0,
        status: row.try_get("status").map_err(map_sqlx)?,
        version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
    })
}

fn row_to_capability(row: &sqlx::postgres::PgRow) -> SkillsResult<SkillCapabilityRecord> {
    Ok(SkillCapabilityRecord {
        id: int64_to_uint64(row.try_get("id").map_err(map_sqlx)?, "id")?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: int64_to_uint64(row.try_get("tenant_id").map_err(map_sqlx)?, "tenant_id")?,
        organization_id: int64_to_uint64(
            row.try_get("organization_id").map_err(map_sqlx)?,
            "organization_id",
        )?,
        capability_key: row.try_get("capability_key").map_err(map_sqlx)?,
        display_name: row.try_get("display_name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        risk_level: capability_risk(&row.try_get::<String, _>("risk_level").map_err(map_sqlx)?)?,
        status: row.try_get("status").map_err(map_sqlx)?,
        version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
    })
}

fn row_to_artifact(row: &sqlx::postgres::PgRow) -> SkillsResult<SkillArtifactRecord> {
    Ok(SkillArtifactRecord {
        id: int64_to_uint64(row.try_get("id").map_err(map_sqlx)?, "id")?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: int64_to_uint64(row.try_get("tenant_id").map_err(map_sqlx)?, "tenant_id")?,
        package_id: int64_to_uint64(row.try_get("package_id").map_err(map_sqlx)?, "package_id")?,
        version_label: row.try_get("version_label").map_err(map_sqlx)?,
        source: serde_json::from_str(&row.try_get::<String, _>("source_json").map_err(map_sqlx)?)
            .map_err(|error| {
            SkillsServiceError::Repository(format!("invalid artifact source json: {error}"))
        })?,
        invocation_kind: invocation(
            &row.try_get::<String, _>("invocation_kind")
                .map_err(map_sqlx)?,
        )?,
        entrypoint: row.try_get("entrypoint").map_err(map_sqlx)?,
        input_schema: json_value_from_text(
            &row.try_get::<String, _>("input_schema_json")
                .map_err(map_sqlx)?,
            "input_schema_json",
        )?,
        output_schema: json_value_from_text(
            &row.try_get::<String, _>("output_schema_json")
                .map_err(map_sqlx)?,
            "output_schema_json",
        )?,
        config_schema: json_value_from_text(
            &row.try_get::<String, _>("config_schema_json")
                .map_err(map_sqlx)?,
            "config_schema_json",
        )?,
        default_config: json_value_from_text(
            &row.try_get::<String, _>("default_config_json")
                .map_err(map_sqlx)?,
            "default_config_json",
        )?,
        security_profile_id: row.try_get("security_profile_id").map_err(map_sqlx)?,
        status: artifact_status(&row.try_get::<String, _>("status").map_err(map_sqlx)?)?,
        capability_keys: string_list_from_json(
            &row.try_get::<String, _>("capability_keys_json")
                .map_err(map_sqlx)?,
            "capability_keys_json",
        )?,
        published_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("published_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        yanked_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("yanked_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
    })
}

fn row_to_installation(row: &sqlx::postgres::PgRow) -> SkillsResult<SkillInstallationRecord> {
    Ok(SkillInstallationRecord {
        id: int64_to_uint64(row.try_get("id").map_err(map_sqlx)?, "id")?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: int64_to_uint64(row.try_get("tenant_id").map_err(map_sqlx)?, "tenant_id")?,
        organization_id: int64_to_uint64(
            row.try_get("organization_id").map_err(map_sqlx)?,
            "organization_id",
        )?,
        subject_kind: subject_kind(&row.try_get::<String, _>("subject_kind").map_err(map_sqlx)?)?,
        subject_id: int64_to_uint64(row.try_get("subject_id").map_err(map_sqlx)?, "subject_id")?,
        skill_id: int64_to_uint64(row.try_get("skill_id").map_err(map_sqlx)?, "skill_id")?,
        package_id: int64_to_uint64(row.try_get("package_id").map_err(map_sqlx)?, "package_id")?,
        artifact_id: int64_to_uint64(row.try_get("artifact_id").map_err(map_sqlx)?, "artifact_id")?,
        installed_by_user_id: int64_to_uint64(
            row.try_get("installed_by_user_id").map_err(map_sqlx)?,
            "installed_by_user_id",
        )?,
        install_status: row.try_get("install_status").map_err(map_sqlx)?,
        enabled: row.try_get::<i16, _>("enabled").map_err(map_sqlx)? != 0,
        config: json_value_from_text(
            &row.try_get::<String, _>("config_json").map_err(map_sqlx)?,
            "config_json",
        )?,
        version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
        installed_at: timestamp_to_rfc3339(row.try_get("installed_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
    })
}

const PACKAGE_SELECT: &str = r#"
    SELECT p.id, p.uuid, p.tenant_id, p.organization_id, p.owner_user_id,
           s.skill_key, p.package_key, p.code, p.display_name, p.summary, p.description,
           COALESCE((
               SELECT jsonb_agg(c.code ORDER BY c.code)::text
               FROM skills_category_binding b
               JOIN skills_category c ON c.id = b.category_id AND c.deleted_at IS NULL
                 AND c.visible = 1 AND c.status = 1
               WHERE b.skill_id = s.id
           ), '[]') AS category_codes_json,
           p.tags_json,
           COALESCE((
               SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code)::text
               FROM skills_visibility_grant vg
               WHERE vg.tenant_id = p.tenant_id AND vg.resource_id = p.id
           ), '[]') AS allowed_role_codes_json,
           p.cover_ref, p.screenshot_refs::text AS screenshot_refs_json,
           p.status, p.visibility, p.featured,
           p.sort_weight, p.version,
           p.created_at, p.updated_at, p.deleted_at
    FROM skills_package p
    JOIN skills_definition s ON s.package_id = p.id
      AND s.organization_id = p.organization_id AND s.deleted_at IS NULL
"#;

const SKILL_SELECT: &str = r#"
    SELECT s.id, s.uuid, s.tenant_id, s.organization_id, s.skill_key, s.package_id,
           p.package_key, p.display_name, p.summary, p.description, s.market_status, p.visibility,
           s.review_status,
           COALESCE((
               SELECT jsonb_agg(c.code ORDER BY c.code)::text
               FROM skills_category_binding b
               JOIN skills_category c ON c.id = b.category_id AND c.deleted_at IS NULL
                 AND c.visible = 1 AND c.status = 1
               WHERE b.skill_id = s.id
           ), '[]') AS category_codes_json,
           s.enabled, s.featured, s.install_count, p.tags_json,
           COALESCE((
               SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code)::text
               FROM skills_visibility_grant vg
               WHERE vg.tenant_id = p.tenant_id AND vg.resource_id = p.id
           ), '[]') AS allowed_role_codes_json,
           s.version,
           s.created_at, s.updated_at, s.deleted_at
    FROM skills_definition s
    JOIN skills_package p ON p.id = s.package_id AND p.deleted_at IS NULL
"#;

const ARTIFACT_SELECT: &str = r#"
    SELECT a.id, a.uuid, a.tenant_id, a.package_id, a.version_label, a.source_json,
           a.invocation_kind, a.entrypoint,
           a.input_schema_json, a.output_schema_json, a.config_schema_json,
           a.default_config_json, a.security_profile_id, a.status,
           COALESCE((
               SELECT jsonb_agg(c.capability_key ORDER BY c.capability_key)::text
               FROM skills_artifact_capability ac
               JOIN skills_capability c ON c.id = ac.capability_id AND c.deleted_at IS NULL
               WHERE ac.artifact_id = a.id
           ), '[]') AS capability_keys_json,
           a.published_at, a.yanked_at, a.created_at
    FROM skills_artifact a
"#;

const INSTALLATION_SELECT: &str = r#"
    SELECT i.id, i.uuid, i.tenant_id, i.organization_id, i.subject_kind, i.subject_id,
           s.id AS skill_id, i.package_id, i.artifact_id, i.installed_by_user_id,
           i.install_status, i.enabled, i.config_json, i.version, i.installed_at, i.updated_at
    FROM skills_installation i
    JOIN skills_definition s
      ON s.tenant_id=i.tenant_id AND s.organization_id=i.organization_id
     AND s.package_id=i.package_id AND s.deleted_at IS NULL
"#;

/// Category half of the catalog view, mirroring
/// `CatalogViewFilter::allows_any_category`.
///
/// A record is in view when one of its `skills_category_binding` rows joins a
/// live `skills_category` whose `code` equals the filter. `category_param` is
/// the positional placeholder holding the optional selector: `NULL` keeps every
/// category, so the predicate only ever narrows the caller's tenant and
/// visibility scope. The bound value is already canonical lowercase, so only
/// the stored code is folded for the comparison.
fn catalog_category_predicate(category_param: &str, catalog_only: bool) -> String {
    // The marketplace facet resolves only visible, enabled categories; the
    // admin inventory keeps filtering by any live category code.
    let category_gate = if catalog_only {
        "AND filter_category.visible = 1 AND filter_category.status = 1"
    } else {
        ""
    };
    format!(
        "({category_param}::text IS NULL
          OR EXISTS (
              SELECT 1
              FROM skills_category_binding filter_binding
              JOIN skills_category filter_category
                ON filter_category.id = filter_binding.category_id
               AND filter_category.deleted_at IS NULL
               {category_gate}
              WHERE filter_binding.skill_id = s.id
                AND lower(filter_category.code) = {category_param}::text
          ))"
    )
}

/// Keyword half of the skill catalog view.
///
/// A blank keyword keeps every row: the caller passes `'%'`, and the leading
/// equality lets the planner fold the whole predicate away instead of running
/// three `ILIKE` branches per joined row. A real keyword matches the package
/// copy or the skill key.
///
/// The blank-keyword fold is what keeps the unindexed-text cost out of the
/// common listing: without it every joined row would evaluate three `ILIKE`s.
/// A real keyword still evaluates them per row, because `display_name` and
/// `summary` live on the joined package and the visibility branches already
/// force a scan; the trigram indexes from `0008_skills_catalog_read_indexes`
/// serve the standalone keyword path.
///
/// `keyword_param` is a compile-time constant of the calling statement (a
/// positional placeholder such as `$4`); never pass caller input.
fn skill_keyword_predicate(keyword_param: &str) -> String {
    format!(
        "({keyword_param}::text = '%'
          OR p.display_name ILIKE {keyword_param}
          OR s.skill_key ILIKE {keyword_param}
          OR COALESCE(p.summary, '') ILIKE {keyword_param})"
    )
}

/// Keyword half of the package catalog view, mirroring
/// [`skill_keyword_predicate`] for statements that never join a definition.
fn package_keyword_predicate(keyword_param: &str) -> String {
    format!(
        "({keyword_param}::text = '%'
          OR p.display_name ILIKE {keyword_param}
          OR p.package_key ILIKE {keyword_param}
          OR p.code ILIKE {keyword_param})"
    )
}

/// Admin preview filter over the normalized grant table.
///
/// The backend-admin catalog is a management view: an empty scope keeps every
/// package, and a populated scope narrows to open packages plus those granting
/// one of its codes. This is a view filter, not the security boundary — the
/// consumer marketplace applies the tenant policy instead.
fn catalog_role_scope_predicate(role_param: &str) -> String {
    format!(
        "(cardinality({role_param}::text[]) = 0
          OR p.role_restricted = FALSE
          OR EXISTS (
              SELECT 1
              FROM skills_visibility_grant preview_grant
              WHERE preview_grant.tenant_id = p.tenant_id
                AND preview_grant.resource_id = p.id
                AND preview_grant.role_code = ANY({role_param}::text[])
          ))"
    )
}

/// Paged skill package listing over `PACKAGE_SELECT`.
fn skill_packages_page_sql() -> String {
    let category_predicate = catalog_category_predicate("$5", false);
    let role_predicate = catalog_role_scope_predicate("$6");
    format!(
        "SELECT package_rows.*, COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM ({PACKAGE_SELECT}
               WHERE p.tenant_id = $1 AND p.organization_id = $8
                 AND p.deleted_at IS NULL AND p.status <> 4
                 AND ($2 = '%' OR p.display_name ILIKE $2 OR p.package_key ILIKE $2 OR p.code ILIKE $2)
                 AND {category_predicate}
                 AND {role_predicate}
                 AND ($7::smallint IS NULL OR p.status = $7)
         ) package_rows
         ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4"
    )
}

/// Aggregate package counts over the exact row set and filter predicates of
/// [`skill_packages_page_sql`], without a pagination window.
///
/// The statement binds the resolved tenant and organization exactly, as the
/// list does: a `TENANT` login resolves to organization `0`, an
/// `ORGANIZATION` login to its own organization. Every non-deleted row
/// (`status <> 4`) participates, and the same keyword, category, role and
/// lifecycle filters narrow the aggregate that narrows the page.
fn skill_packages_summary_sql() -> String {
    let category_predicate = catalog_category_predicate("$3", false);
    let role_predicate = catalog_role_scope_predicate("$4");
    let keyword_predicate = package_keyword_predicate("$2");
    format!(
        "SELECT COUNT(*) AS total,
                COUNT(*) FILTER (WHERE p.status = 1) AS active,
                COUNT(*) FILTER (WHERE p.status = 2) AS disabled,
                COUNT(*) FILTER (WHERE p.featured = 1) AS featured
         FROM skills_package p
         JOIN skills_definition s ON s.package_id = p.id
           AND s.organization_id = p.organization_id AND s.deleted_at IS NULL
         WHERE p.tenant_id = $1 AND p.organization_id = $6
           AND p.deleted_at IS NULL AND p.status <> 4
           AND {keyword_predicate}
           AND {category_predicate}
           AND {role_predicate}
           AND ($5::smallint IS NULL OR p.status = $5)"
    )
}

/// Raw curated shelves of one scope, each with its members in curation order.
///
/// The shelf rows carry the copy and the presentation kind; the member rows carry
/// the package keys. Two queries and one grouping keep a catalog from loading
/// records it did not ask for. This is not the viewer-scoped consumer read; the
/// route layer applies shelf audience/role gates and resolves each member key.
pub async fn list_featured_shelves(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> SkillsResult<Vec<FeaturedShelfRecord>> {
    Ok(
        list_featured_shelves_inner(pool, tenant_id, organization_id, scope, true)
            .await?
            .into_iter()
            .map(|record| record.shelf)
            .collect(),
    )
}

/// Curated shelves of one scope including the governance columns Admin edits.
///
/// The admin surface keeps disabled or deleted package keys in the member set:
/// removing them from this projection would silently delete curation when an
/// operator saves an unrelated shelf edit. The consuming App surface instead
/// uses [`list_featured_shelves`], which hides unavailable Skill packages.
pub async fn list_featured_shelves_admin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
    list_featured_shelves_inner(pool, tenant_id, organization_id, scope, false).await
}

/// Public-market featured shelves of one scope: the verified tenant's
/// tenant-global bucket (`organization_id = 0`), the exact rows a TENANT
/// login curates and sees.
pub async fn list_public_featured_shelves(
    pool: &PgPool,
    tenant_id: u64,
    scope: &str,
) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
    list_featured_shelves_admin(pool, tenant_id, 0, scope).await
}

/// One public-market featured shelf by its stable code.
pub async fn get_public_featured_shelf(
    pool: &PgPool,
    tenant_id: u64,
    scope: &str,
    shelf_code: &str,
) -> SkillsResult<FeaturedShelfAdminRecord> {
    list_public_featured_shelves(pool, tenant_id, scope)
        .await?
        .into_iter()
        .find(|shelf| shelf.shelf.shelf_code == shelf_code)
        .ok_or_else(|| SkillsServiceError::NotFound(format!("public featured shelf {shelf_code}")))
}

async fn list_featured_shelves_inner(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    catalog_only: bool,
) -> SkillsResult<Vec<FeaturedShelfAdminRecord>> {
    let tenant_id = uint64_to_int64(tenant_id, "tenant_id")?;
    let shelf_rows = sqlx::query(
        r#"
        SELECT id, uuid, shelf_code, scope, kind, title, description, organization_id, created_by,
               title_locales_json::text AS title_locales_json,
               description_locales_json::text AS description_locales_json,
               artwork_url, sort_order, visibility,
               allowed_role_codes_json::text AS allowed_role_codes_json
        FROM skills_featured_shelf
        WHERE tenant_id = $1 AND scope = $2
          AND organization_id = $3 AND lifecycle_status = 1
        ORDER BY sort_order ASC, shelf_code ASC
        "#,
    )
    .bind(tenant_id)
    .bind(scope)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;

    if shelf_rows.is_empty() {
        return Ok(Vec::new());
    }

    let item_rows = sqlx::query(
        r#"
        SELECT item.featured_id, item.item_key, item.sort_order,
               item.install_with_collection, item.display_name, item.display_description
        FROM skills_featured_shelf_item AS item
        JOIN skills_featured_shelf AS shelf ON shelf.id = item.featured_id
        WHERE shelf.tenant_id = $1 AND shelf.scope = $2
          AND shelf.organization_id = $4
          AND shelf.lifecycle_status = 1 AND item.lifecycle_status = 1
          AND (
              $2 <> 'skill'
              OR EXISTS (
                  SELECT 1 FROM skills_package p
                  WHERE p.tenant_id = shelf.tenant_id
                    AND p.organization_id = shelf.organization_id
                    AND p.package_key = item.item_key
                    AND ($3 = FALSE OR (p.status = 1 AND p.deleted_at IS NULL))
              )
              OR (
                  $3 = FALSE
                  AND NOT EXISTS (
                      SELECT 1 FROM skills_package foreign_pkg
                      WHERE foreign_pkg.tenant_id = shelf.tenant_id
                        AND foreign_pkg.organization_id <> shelf.organization_id
                        AND foreign_pkg.package_key = item.item_key
                  )
              )
          )
        ORDER BY item.sort_order ASC, item.item_key ASC
        "#,
    )
    .bind(tenant_id)
    .bind(scope)
    .bind(catalog_only)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;

    let mut items_by_shelf: BTreeMap<i64, Vec<FeaturedShelfItemRecord>> = BTreeMap::new();
    for row in item_rows.iter() {
        let featured_id: i64 = row.try_get("featured_id").map_err(map_sqlx)?;
        items_by_shelf
            .entry(featured_id)
            .or_default()
            .push(FeaturedShelfItemRecord {
                item_key: row.try_get("item_key").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
                install_with_collection: row
                    .try_get("install_with_collection")
                    .map_err(map_sqlx)?,
                display_name: row.try_get("display_name").map_err(map_sqlx)?,
                display_description: row.try_get("display_description").map_err(map_sqlx)?,
            });
    }

    let mut shelves = Vec::with_capacity(shelf_rows.len());
    for row in shelf_rows.iter() {
        let id: i64 = row.try_get("id").map_err(map_sqlx)?;
        let title_locales: String = row.try_get("title_locales_json").map_err(map_sqlx)?;
        let description_locales: String =
            row.try_get("description_locales_json").map_err(map_sqlx)?;
        let allowed_role_codes: String =
            row.try_get("allowed_role_codes_json").map_err(map_sqlx)?;
        shelves.push(FeaturedShelfAdminRecord {
            shelf: FeaturedShelfRecord {
                id: id.to_string(),
                uuid: row.try_get("uuid").map_err(map_sqlx)?,
                shelf_code: row.try_get("shelf_code").map_err(map_sqlx)?,
                scope: row.try_get("scope").map_err(map_sqlx)?,
                kind: row.try_get("kind").map_err(map_sqlx)?,
                title: row.try_get("title").map_err(map_sqlx)?,
                description: row.try_get("description").map_err(map_sqlx)?,
                title_locales: json_from_text(&title_locales, "featured title locales")?,
                description_locales: json_from_text(
                    &description_locales,
                    "featured description locales",
                )?,
                artwork_url: row.try_get("artwork_url").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
                items: items_by_shelf.remove(&id).unwrap_or_default(),
            },
            visibility: row.try_get("visibility").map_err(map_sqlx)?,
            allowed_role_codes: string_list_from_json(
                &allowed_role_codes,
                "featured allowed role codes",
            )?,
            organization_id: int64_to_uint64(
                row.try_get("organization_id").map_err(map_sqlx)?,
                "organization_id",
            )?,
            created_by: int64_to_uint64(
                row.try_get("created_by").map_err(map_sqlx)?,
                "created_by",
            )?,
        });
    }
    Ok(shelves)
}

/// Place or replace one shelf and its whole member set.
///
/// The shelf row is upserted on its natural key, then the member set is replaced:
/// members still listed are updated, members no longer listed are removed, and a
/// removal is the same request as an edit. Everything runs in one transaction so
/// a reader never sees a shelf with half of its members.
pub async fn upsert_featured_shelf(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: &UpsertFeaturedShelfCommand,
) -> SkillsResult<FeaturedShelfAdminRecord> {
    let tenant_id = uint64_to_int64(tenant_id, "tenant_id")?;
    let operator_id = uint64_to_int64(operator_id, "operator_id")?;
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let visibility = command.visibility.as_deref().unwrap_or("public");
    let roles = string_list_to_json(
        &normalize_allowed_role_codes(&command.allowed_role_codes),
        "featured shelf roles",
    )?;
    let title_locales = json_value_to_text(&command.title_locales, "featured title locales")?;
    let description_locales =
        json_value_to_text(&command.description_locales, "featured description locales")?;

    let row = sqlx::query(
        r#"
        INSERT INTO skills_featured_shelf (
            id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, description,
            title_locales_json, description_locales_json, artwork_url, sort_order, visibility,
            allowed_role_codes_json, version, created_by, updated_by
        )
        VALUES ($1, $2, $3, $16, $4, $5, $6, $7, $8, $9::jsonb, $10::jsonb, $11, $12, $13,
                $14::jsonb, 1, $15, $15)
        ON CONFLICT (tenant_id, organization_id, scope, shelf_code) DO UPDATE SET
            kind = EXCLUDED.kind,
            title = EXCLUDED.title,
            description = EXCLUDED.description,
            title_locales_json = EXCLUDED.title_locales_json,
            description_locales_json = EXCLUDED.description_locales_json,
            artwork_url = EXCLUDED.artwork_url,
            sort_order = EXCLUDED.sort_order,
            visibility = EXCLUDED.visibility,
            allowed_role_codes_json = EXCLUDED.allowed_role_codes_json,
            lifecycle_status = 1,
            deleted_at = NULL,
            version = skills_featured_shelf.version + 1,
            updated_at = CURRENT_TIMESTAMP,
            updated_by = EXCLUDED.updated_by
        RETURNING id, uuid, shelf_code, scope, kind, title, description, organization_id, created_by,
                  title_locales_json::text AS title_locales_json,
                  description_locales_json::text AS description_locales_json,
                  artwork_url, sort_order, visibility,
                  allowed_role_codes_json::text AS allowed_role_codes_json
        "#,
    )
    .bind(next_id(id_generator)?)
    .bind(new_uuid())
    .bind(tenant_id)
    .bind(command.shelf_code.trim())
    .bind(command.scope.as_str())
    .bind(command.kind.as_str())
    .bind(command.title.trim())
    .bind(command.description.as_deref())
    .bind(title_locales)
    .bind(description_locales)
    .bind(command.artwork_url.as_deref())
    .bind(command.sort_order)
    .bind(visibility)
    .bind(roles)
    .bind(operator_id)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    let shelf_id: i64 = row.try_get("id").map_err(map_sqlx)?;

    // Replace the member set: delete what the command no longer lists, then
    // upsert the rest in its own order.
    let keys: Vec<String> = command
        .members
        .iter()
        .map(|member| member.item_key.trim().to_string())
        .collect();
    if command.scope.as_str() == "skill" && !keys.is_empty() {
        let own = sqlx::query_scalar::<_, String>(
            "SELECT package_key FROM skills_package
             WHERE tenant_id = $1 AND organization_id = $2
               AND package_key = ANY($3::text[]) AND deleted_at IS NULL",
        )
        .bind(tenant_id)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(keys.as_slice())
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        let foreign = sqlx::query_scalar::<_, String>(
            "SELECT DISTINCT package_key FROM skills_package
             WHERE tenant_id = $1 AND organization_id <> $2
               AND package_key = ANY($3::text[])",
        )
        .bind(tenant_id)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(keys.as_slice())
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        let leaked = keys
            .iter()
            .find(|key| foreign.contains(key) && !own.contains(key))
            .cloned();
        if let Some(leaked) = leaked {
            return Err(SkillsServiceError::InvalidArgument(format!(
                "featured member belongs to another organization's skill catalog: {leaked}"
            )));
        }
    }
    sqlx::query(
        r#"
        DELETE FROM skills_featured_shelf_item
        WHERE featured_id = $1 AND item_key <> ALL($2::text[])
        "#,
    )
    .bind(shelf_id)
    .bind(keys.as_slice())
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    for member in &command.members {
        sqlx::query(
            r#"
            INSERT INTO skills_featured_shelf_item (
                id, uuid, tenant_id, featured_id, item_key, display_name,
                display_description, sort_order, install_with_collection, version,
                created_by, updated_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 1, $10, $10)
            ON CONFLICT (featured_id, item_key) DO UPDATE SET
                display_name = EXCLUDED.display_name,
                display_description = EXCLUDED.display_description,
                sort_order = EXCLUDED.sort_order,
                install_with_collection = EXCLUDED.install_with_collection,
                lifecycle_status = 1,
                deleted_at = NULL,
                version = skills_featured_shelf_item.version + 1,
                updated_at = CURRENT_TIMESTAMP,
                updated_by = EXCLUDED.updated_by
            "#,
        )
        .bind(next_id(id_generator)?)
        .bind(new_uuid())
        .bind(tenant_id)
        .bind(shelf_id)
        .bind(member.item_key.trim())
        .bind(member.display_name.as_deref())
        .bind(member.display_description.as_deref())
        .bind(member.sort_order)
        .bind(member.install_with_collection)
        .bind(operator_id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }

    tx.commit().await.map_err(map_sqlx)?;

    let title_locales: String = row.try_get("title_locales_json").map_err(map_sqlx)?;
    let description_locales: String = row.try_get("description_locales_json").map_err(map_sqlx)?;
    let allowed_role_codes: String = row.try_get("allowed_role_codes_json").map_err(map_sqlx)?;
    let mut items: Vec<FeaturedShelfItemRecord> = command
        .members
        .iter()
        .map(|member| FeaturedShelfItemRecord {
            item_key: member.item_key.trim().to_string(),
            sort_order: member.sort_order,
            install_with_collection: member.install_with_collection,
            display_name: member.display_name.clone(),
            display_description: member.display_description.clone(),
        })
        .collect();
    items.sort_by(|left, right| {
        left.sort_order
            .cmp(&right.sort_order)
            .then_with(|| left.item_key.cmp(&right.item_key))
    });
    Ok(FeaturedShelfAdminRecord {
        shelf: FeaturedShelfRecord {
            id: shelf_id.to_string(),
            uuid: row.try_get("uuid").map_err(map_sqlx)?,
            shelf_code: row.try_get("shelf_code").map_err(map_sqlx)?,
            scope: row.try_get("scope").map_err(map_sqlx)?,
            kind: row.try_get("kind").map_err(map_sqlx)?,
            title: row.try_get("title").map_err(map_sqlx)?,
            description: row.try_get("description").map_err(map_sqlx)?,
            title_locales: json_from_text(&title_locales, "featured title locales")?,
            description_locales: json_from_text(
                &description_locales,
                "featured description locales",
            )?,
            artwork_url: row.try_get("artwork_url").map_err(map_sqlx)?,
            sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
            items,
        },
        visibility: row.try_get("visibility").map_err(map_sqlx)?,
        allowed_role_codes: string_list_from_json(
            &allowed_role_codes,
            "featured allowed role codes",
        )?,
        organization_id: int64_to_uint64(
            row.try_get("organization_id").map_err(map_sqlx)?,
            "organization_id",
        )?,
        created_by: int64_to_uint64(row.try_get("created_by").map_err(map_sqlx)?, "created_by")?,
    })
}

/// Remove one shelf and its members in one transaction.
pub async fn delete_featured_shelf(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    shelf_code: &str,
) -> SkillsResult<()> {
    let tenant_id = uint64_to_int64(tenant_id, "tenant_id")?;
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    sqlx::query(
        r#"
        DELETE FROM skills_featured_shelf_item
        WHERE featured_id IN (
            SELECT id FROM skills_featured_shelf
            WHERE tenant_id = $1 AND scope = $2 AND shelf_code = $3
              AND organization_id = $4
        )
        "#,
    )
    .bind(tenant_id)
    .bind(scope)
    .bind(shelf_code)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM skills_featured_shelf WHERE tenant_id = $1 AND scope = $2 AND shelf_code = $3 AND organization_id = $4",
    )
    .bind(tenant_id)
    .bind(scope)
    .bind(shelf_code)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(())
}

/// Parse a JSON column into a value, naming the field in the error.
fn json_from_text(input: &str, field: &str) -> SkillsResult<serde_json::Value> {
    serde_json::from_str(input)
        .map_err(|error| SkillsServiceError::Repository(format!("invalid {field} json: {error}")))
}

pub async fn list_skill_packages_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    lifecycle_status: Option<SkillLifecycleStatus>,
) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let sql = skill_packages_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(lifecycle_code)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_package)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(search_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(filter.category_code())
            .bind(filter.role_codes().to_vec())
            .bind(lifecycle_code)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn summarize_skill_packages(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    lifecycle_status: Option<SkillLifecycleStatus>,
) -> SkillsResult<SkillPackageSummary> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let sql = skill_packages_summary_sql();
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(search_pattern(keyword))
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(lifecycle_code)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)?;
    Ok(SkillPackageSummary {
        total: row.try_get("total").map_err(map_sqlx)?,
        active: row.try_get("active").map_err(map_sqlx)?,
        disabled: row.try_get("disabled").map_err(map_sqlx)?,
        featured: row.try_get("featured").map_err(map_sqlx)?,
    })
}

/// Paged owner-scoped skill package listing over `PACKAGE_SELECT`.
fn owned_skill_packages_page_sql() -> String {
    format!(
        "SELECT package_rows.*, COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM ({PACKAGE_SELECT}
               WHERE p.tenant_id = $1 AND p.owner_user_id = $2
                 AND p.organization_id = $6 AND p.deleted_at IS NULL
                 AND p.status <> 4
                 AND ($3 = '%' OR p.display_name ILIKE $3 OR p.package_key ILIKE $3 OR p.code ILIKE $3)
         ) package_rows
         ORDER BY updated_at DESC, code ASC LIMIT $4 OFFSET $5"
    )
}

pub async fn list_owned_skill_packages_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    owner_user_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
    let sql = owned_skill_packages_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(owner_user_id, "owner_user_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_package)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(uint64_to_int64(owner_user_id, "owner_user_id")?)
            .bind(search_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_skill_package(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
) -> SkillsResult<SkillPackageRecord> {
    let sql = format!(
        "{PACKAGE_SELECT} WHERE p.tenant_id = $1 AND p.id = $2
         AND p.organization_id = $3 AND p.deleted_at IS NULL LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(package_id, "package_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_package)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))
}

/// One package from the public tiers by id (`marketplace.public.import`
/// source): the verified tenant's `organization_id = 0` bucket or the
/// platform-global tier, never the caller's organization. A package outside
/// those tiers collapses to the same `NotFound` as a missing package.
pub async fn get_public_skill_package(
    pool: &PgPool,
    tenant_id: u64,
    package_id: u64,
) -> SkillsResult<SkillPackageRecord> {
    let sql = format!(
        "{PACKAGE_SELECT} WHERE p.id = $2
         AND ((p.tenant_id = $1 AND p.organization_id = 0)
              OR (p.tenant_id = 0 AND p.organization_id = 0))
         AND p.deleted_at IS NULL LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(package_id, "package_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_package)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))
}

/// The caller organization's own package for one package key, if any.
pub async fn get_organization_skill_package_by_key(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_key: &str,
) -> SkillsResult<Option<SkillPackageRecord>> {
    let sql = format!(
        "{PACKAGE_SELECT} WHERE p.tenant_id = $1 AND p.organization_id = $2
           AND p.package_key = $3 AND p.deleted_at IS NULL LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(package_key)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref().map(row_to_package).transpose()
}

/// One active public-market package by package key, preferring the verified
/// tenant's tenant-global tier over the platform-global tier.
pub async fn get_public_skill_package_by_key(
    pool: &PgPool,
    tenant_id: u64,
    package_key: &str,
) -> SkillsResult<SkillPackageRecord> {
    let sql = format!(
        "{PACKAGE_SELECT} WHERE p.package_key = $2 AND p.deleted_at IS NULL
           AND p.status = 1
           AND ((p.tenant_id = $1 AND p.organization_id = 0)
                OR (p.tenant_id = 0 AND p.organization_id = 0))
         ORDER BY CASE WHEN p.tenant_id = $1 THEN 0 ELSE 1 END, p.id ASC LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(package_key)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_package)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("public skill package {package_key}")))
}

/// The tenant's role-restriction policy for this catalog.
///
/// A tenant that never configured the catalog reads the default policy
/// (restriction off, version 1) without materializing a row; the first admin
/// write creates it.
pub async fn get_visibility_policy(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> SkillsResult<VisibilityPolicyRecord> {
    let row = sqlx::query(
        "SELECT role_restriction_enabled, version, updated_at, updated_by
         FROM skills_visibility_policy WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    match row {
        Some(row) => Ok(VisibilityPolicyRecord {
            role_restriction_enabled: row.try_get("role_restriction_enabled").map_err(map_sqlx)?,
            version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
            updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
            updated_by: int64_to_uint64(
                row.try_get("updated_by").map_err(map_sqlx)?,
                "updated_by",
            )?,
        }),
        None => Ok(VisibilityPolicyRecord {
            role_restriction_enabled: false,
            version: 1,
            updated_at: String::new(),
            updated_by: 0,
        }),
    }
}

/// Turns role restriction on or off for one tenant with optimistic concurrency.
///
/// `expected_version = 0` creates the tenant's first policy row; any other
/// value must match the stored version.
pub async fn update_visibility_policy(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    role_restriction_enabled: bool,
    expected_version: u64,
    updated_by: u64,
) -> SkillsResult<VisibilityPolicyRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = uint64_to_int64(tenant_id, "tenant_id")?;
    let organization = uint64_to_int64(organization_id, "organization_id")?;
    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT version FROM skills_visibility_policy
         WHERE tenant_id = $1 AND organization_id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(organization)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    match existing {
        None if expected_version > 1 => {
            return Err(SkillsServiceError::Conflict(
                "visibility policy was created concurrently".to_string(),
            ));
        }
        None => {
            sqlx::query(
                "INSERT INTO skills_visibility_policy
                     (tenant_id, organization_id, role_restriction_enabled, version, updated_at, updated_by)
                 VALUES ($1, $2, $3, 1, CURRENT_TIMESTAMP, $4)",
            )
            .bind(tenant)
            .bind(organization)
            .bind(role_restriction_enabled)
            .bind(uint64_to_int64(updated_by, "updated_by")?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
        Some(version) if int64_to_uint64(version, "version")? != expected_version => {
            return Err(SkillsServiceError::Conflict(
                "visibility policy version changed".to_string(),
            ));
        }
        Some(_) => {
            sqlx::query(
                "UPDATE skills_visibility_policy
                 SET role_restriction_enabled = $3,
                     version = version + 1,
                     updated_at = CURRENT_TIMESTAMP,
                     updated_by = $4
                 WHERE tenant_id = $1 AND organization_id = $2",
            )
            .bind(tenant)
            .bind(organization)
            .bind(role_restriction_enabled)
            .bind(uint64_to_int64(updated_by, "updated_by")?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
    }

    let record = get_visibility_policy_in_tx(&mut tx, tenant_id, organization_id).await?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(record)
}

async fn get_visibility_policy_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: u64,
    organization_id: u64,
) -> SkillsResult<VisibilityPolicyRecord> {
    let row = sqlx::query(
        "SELECT role_restriction_enabled, version, updated_at, updated_by
         FROM skills_visibility_policy WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx)?;
    Ok(VisibilityPolicyRecord {
        role_restriction_enabled: row.try_get("role_restriction_enabled").map_err(map_sqlx)?,
        version: int64_to_uint64(row.try_get("version").map_err(map_sqlx)?, "version")?,
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        updated_by: int64_to_uint64(row.try_get("updated_by").map_err(map_sqlx)?, "updated_by")?,
    })
}

/// Replaces every role grant of one package and keeps `role_restricted` in the
/// same transaction.
async fn replace_visibility_grants(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
    role_codes: &[String],
) -> SkillsResult<()> {
    let tenant = uint64_to_int64(tenant_id, "tenant_id")?;
    let resource = uint64_to_int64(package_id, "package_id")?;
    let grants = normalize_allowed_role_codes(role_codes);
    sqlx::query("DELETE FROM skills_visibility_grant WHERE tenant_id = $1 AND resource_id = $2")
        .bind(tenant)
        .bind(resource)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    if !grants.is_empty() {
        sqlx::query(
            "INSERT INTO skills_visibility_grant (tenant_id, resource_id, role_code)
             SELECT $1, $2, UNNEST($3::text[])",
        )
        .bind(tenant)
        .bind(resource)
        .bind(&grants)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    }
    sqlx::query(
        "UPDATE skills_package SET role_restricted = $3
         WHERE tenant_id = $1 AND id = $2 AND organization_id = $4",
    )
    .bind(tenant)
    .bind(resource)
    .bind(!grants.is_empty())
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx)?;
    Ok(())
}

/// Advances one tenant's catalog generation after a write.
///
/// `cards_changed` invalidates the materialized projection and its maintained
/// total. Status, content, and deletion writes must do this because the card
/// view can otherwise keep serving a disabled package until its periodic
/// rebuild. Install-count updates only advance the generation: they change a
/// displayed counter but do not change which rows the live predicate returns.
///
/// The upsert also covers a tenant whose state row was never seeded. The bump
/// stays in the caller's transaction so a rolled-back write cannot invalidate
/// the cache.
async fn bump_catalog_read_revision(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: u64,
    cards_changed: bool,
) -> SkillsResult<()> {
    let tenant_id = uint64_to_int64(tenant_id, "tenant_id")?;
    if cards_changed {
        sqlx::query(
            "INSERT INTO skills_catalog_read_state
                 (tenant_id, revision, item_count, refreshed_at)
             VALUES ($1, 2, -1, CURRENT_TIMESTAMP)
             ON CONFLICT (tenant_id) DO UPDATE SET
                 revision = skills_catalog_read_state.revision + 1,
                 item_count = -1",
        )
        .bind(tenant_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    } else {
        sqlx::query(
            "UPDATE skills_catalog_read_state
             SET revision = revision + 1
             WHERE tenant_id = $1",
        )
        .bind(tenant_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    }
    Ok(())
}

/// Paged marketplace skill package listing over `PACKAGE_SELECT`.
///
/// The role predicate is only in the statement when the tenant's policy is
/// enabled, so a deployment that never opted in pays no subquery cost.
fn marketplace_skill_packages_page_sql(role_restriction_enabled: bool) -> String {
    let category_predicate = catalog_category_predicate("$7", true);
    let keyword_predicate = package_keyword_predicate("$4");
    let role_predicate = role_restriction_enabled
        .then(|| {
            format!(
                "AND {}",
                role_restricted_predicate("p", "skills_visibility_grant", "$8")
            )
        })
        .unwrap_or_default();
    format!(
        "SELECT package_rows.*, COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM ({PACKAGE_SELECT}
               WHERE p.tenant_id = $1 AND p.deleted_at IS NULL AND p.status = 1
                 AND p.organization_id = $2
                 AND (p.visibility IN (1, 2, 3)
                      OR (p.visibility = 0 AND p.owner_user_id = $3))
                 AND {keyword_predicate}
                 AND {category_predicate}
                 {role_predicate}
         ) package_rows
         ORDER BY featured DESC, sort_weight DESC, created_at DESC, id DESC LIMIT $5 OFFSET $6"
    )
}

pub async fn list_marketplace_skill_packages_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> SkillsResult<(Vec<SkillPackageRecord>, i64)> {
    let sql = marketplace_skill_packages_page_sql(visibility.is_enabled());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(filter.category_code());
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    let rows = query.fetch_all(pool).await.map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_package)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let mut first_page_query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .bind(uint64_to_int64(user_id, "user_id")?)
            .bind(search_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(filter.category_code());
        if visibility.is_enabled() {
            first_page_query = first_page_query.bind(visibility.viewer().role_codes().to_vec());
        }
        let first_page_row = first_page_query
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_marketplace_skill_package(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    package_id: u64,
    visibility: &VisibilityFilter,
) -> SkillsResult<SkillPackageRecord> {
    let role_predicate = visibility
        .is_enabled()
        .then(|| {
            format!(
                "AND {}",
                role_restricted_predicate("p", "skills_visibility_grant", "$5")
            )
        })
        .unwrap_or_default();
    let sql = format!(
        "{PACKAGE_SELECT}
         WHERE p.tenant_id = $1 AND p.id = $2 AND p.status = 1 AND p.deleted_at IS NULL
           AND p.organization_id = $3
           AND (p.visibility IN (1, 2, 3)
                OR (p.visibility = 0 AND p.owner_user_id = $4))
           {role_predicate}
         LIMIT 1"
    );
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(package_id, "package_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?);
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    let row = query.fetch_optional(pool).await.map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_package)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))
}

/// Whether one `package_key` is a catalogue-visible package to this viewer.
///
/// Mirrors the audience, lifecycle and role predicate of
/// [`get_marketplace_skill_package`], so a curated shelf item can only name a
/// package the marketplace itself would show the caller.
pub async fn catalog_skill_package_visible(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    package_key: &str,
    visibility: &VisibilityFilter,
) -> SkillsResult<bool> {
    let role_predicate = visibility
        .is_enabled()
        .then(|| {
            format!(
                "AND {}",
                role_restricted_predicate("p", "skills_visibility_grant", "$5")
            )
        })
        .unwrap_or_default();
    let sql = format!(
        "SELECT EXISTS (
             SELECT 1 FROM skills_package p
             WHERE p.tenant_id = $1 AND p.package_key = $2
               AND p.status = 1 AND p.deleted_at IS NULL
               AND p.organization_id = $3
               AND (p.visibility IN (1, 2, 3)
                    OR (p.visibility = 0 AND p.owner_user_id = $4))
               {role_predicate}
         )"
    );
    let mut query = sqlx::query_scalar::<_, bool>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(package_key)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?);
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    query.fetch_one(pool).await.map_err(map_sqlx)
}

/// Matching rows of the marketplace skill catalog.
///
/// The page and the fallback count share this predicate so the two statements
/// can never disagree about which rows the listing contains. The keyword and
/// category placeholders move with the caller's bind order; the role predicate
/// only appears when the tenant opted into role restriction.
fn skills_catalog_predicate(
    role_restriction_enabled: bool,
    category_param: &str,
    keyword_param: &str,
    role_param: &str,
) -> String {
    let category_predicate = catalog_category_predicate(category_param, true);
    let keyword_predicate = skill_keyword_predicate(keyword_param);
    let role_predicate = role_restriction_enabled
        .then(|| {
            format!(
                "AND {}",
                role_restricted_predicate("p", "skills_visibility_grant", role_param)
            )
        })
        .unwrap_or_default();
    format!(
        "s.tenant_id = $1 AND s.organization_id = $2
         AND s.deleted_at IS NULL AND s.enabled = 1
         AND s.market_status = 'published' AND s.review_status = 'approved'
         AND p.status = 1
         AND p.organization_id = $2
         AND (p.visibility IN (1, 2, 3)
              OR (p.visibility = 0 AND p.owner_user_id = $3))
         AND {keyword_predicate}
         AND {category_predicate}
         {role_predicate}"
    )
}

/// Paged marketplace skill listing over `SKILL_SELECT`.
///
/// The statement applies `LIMIT` directly to the catalog join instead of
/// wrapping it in a derived table that also computes `COUNT(*) OVER()`. A
/// window total above `LIMIT` has to materialize every matching row first,
/// which makes the package join run once per catalog row; the direct ordered
/// scan lets PostgreSQL walk `idx_skills_definition_catalog_seek` and stop
/// after the requested page.
fn skills_page_sql(role_restriction_enabled: bool) -> String {
    format!(
        "{SKILL_SELECT}
         WHERE {}
         ORDER BY s.featured DESC, s.created_at DESC, s.id DESC LIMIT $5 OFFSET $6",
        skills_catalog_predicate(role_restriction_enabled, "$7", "$4", "$8")
    )
}

/// Exact row count of the marketplace skill catalog page predicate.
///
/// This is the last-resort total for a tenant whose state row is absent. It is
/// exact but scans the joined predicate, so the maintained
/// `skills_catalog_read_state.item_count` normally answers instead.
fn skills_total_sql(role_restriction_enabled: bool) -> String {
    format!(
        "SELECT COUNT(*)
         FROM skills_definition s
         JOIN skills_package p ON p.id = s.package_id AND p.deleted_at IS NULL
         WHERE {}",
        skills_catalog_predicate(role_restriction_enabled, "$5", "$4", "$6")
    )
}

/// Public-market half of the catalog view (`marketplace.public.list`).
///
/// The scope is deliberately inverted relative to [`skills_catalog_predicate`]:
/// instead of the caller's resolved organization, the statement reads the two
/// shared tiers an `ORGANIZATION` login may browse under the base-data
/// fallback declared in `specs/organization-global-fallback.json`
/// (`API_SPEC.md` section 10.4.2): the tenant-global tier
/// (`tenant_id = $1`, the verified tenant, with `organization_id = 0`) and
/// the platform-global tier (`tenant_id = 0`, `organization_id = 0`). The
/// package join re-binds the definition's own tier, so a definition can never
/// surface a package from another tier, and every returned record carries
/// its `tenant_id`/`organization_id`, keeping the tiers distinguishable.
/// Every other predicate mirrors the marketplace catalog exactly.
fn public_skills_catalog_predicate(
    role_restriction_enabled: bool,
    category_param: &str,
    keyword_param: &str,
    role_param: &str,
) -> String {
    let category_predicate = catalog_category_predicate(category_param, true);
    let keyword_predicate = skill_keyword_predicate(keyword_param);
    let role_predicate = role_restriction_enabled
        .then(|| {
            format!(
                "AND {}",
                role_restricted_predicate("p", "skills_visibility_grant", role_param)
            )
        })
        .unwrap_or_default();
    format!(
        "((s.tenant_id = $1 AND s.organization_id = 0)
           OR (s.tenant_id = 0 AND s.organization_id = 0))
         AND s.deleted_at IS NULL AND s.enabled = 1
         AND s.market_status = 'published' AND s.review_status = 'approved'
         AND p.status = 1 AND p.tenant_id = s.tenant_id AND p.organization_id = s.organization_id
         AND (p.visibility IN (1, 2, 3)
              OR (p.visibility = 0 AND p.owner_user_id = $2))
         AND {keyword_predicate}
         AND {category_predicate}
         {role_predicate}"
    )
}

/// Paged public-market listing over `SKILL_SELECT`. Bind order: `$1` verified
/// tenant, `$2` user id, `$3` keyword pattern, `$4` page size, `$5` offset,
/// `$6` category code, `$7` role codes (role-restricted pages only).
fn public_skills_page_sql(role_restriction_enabled: bool) -> String {
    format!(
        "{SKILL_SELECT}
         WHERE {}
         ORDER BY s.featured DESC, s.created_at DESC, s.id DESC LIMIT $4 OFFSET $5",
        public_skills_catalog_predicate(role_restriction_enabled, "$6", "$3", "$7")
    )
}

/// Exact row count of the public-market page predicate. Bind order: `$1`
/// verified tenant, `$2` user id, `$3` keyword pattern, `$4` category code,
/// `$5` role codes (role-restricted pages only).
fn public_skills_total_sql(role_restriction_enabled: bool) -> String {
    format!(
        "SELECT COUNT(*)
         FROM skills_definition s
         JOIN skills_package p ON p.id = s.package_id AND p.deleted_at IS NULL
         WHERE {}",
        public_skills_catalog_predicate(role_restriction_enabled, "$4", "$3", "$5")
    )
}

/// Page fetch from the materialized catalog card read model.
///
/// Aliases match [`SKILL_SELECT`] so [`row_to_skill`] maps the read model
/// exactly like the live join. The view carries the definition fields the live
/// projection returned; the published/approved predicate guarantees the
/// constant status columns, and the view rows are already non-deleted.
///
/// The projection is one macro so the paged statement and the whole-tenant
/// snapshot statement decode every row through the same aliases.
macro_rules! catalog_card_columns {
    () => {
        "c.skill_id AS id,
                c.uuid,
                c.tenant_id,
                c.definition_organization_id AS organization_id,
                c.skill_key,
                p.package_key AS package_key,
                c.package_id,
                c.display_name,
                c.summary,
                c.description,
                1::smallint AS enabled,
                c.featured,
                c.install_count,
                c.tags_json,
                c.version,
                c.created_at,
                c.updated_at,
                NULL::timestamptz AS deleted_at,
                'published'::text AS market_status,
                c.visibility,
                'approved'::text AS review_status,
                c.category_codes::text AS category_codes_json,
                c.allowed_role_codes::text AS allowed_role_codes_json"
    };
}

const CATALOG_CARD_PAGE_SQL: &str = concat!(
    "SELECT ",
    catalog_card_columns!(),
    "
    FROM skill_catalog_card c
    JOIN skills_package p ON p.id = c.package_id
    WHERE c.tenant_id = $1 AND c.catalog_rank > $2 AND c.catalog_rank <= $3
    ORDER BY c.catalog_rank"
);

/// Whole-tenant card read for the process snapshot: the same projection in the
/// same `catalog_rank` order, with no limit or offset.
pub(crate) const CATALOG_CARD_SNAPSHOT_SQL: &str = concat!(
    "SELECT ",
    catalog_card_columns!(),
    "
FROM skill_catalog_card c
JOIN skills_package p ON p.id = c.package_id
WHERE c.tenant_id = $1 AND c.catalog_rank <= $2
ORDER BY c.catalog_rank"
);

pub(crate) const CATALOG_CARD_COUNT_SQL: &str =
    "SELECT COUNT(*) FROM skill_catalog_card WHERE tenant_id = $1";

/// Which statement serves one skills page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkillsPageSource {
    CatalogCard,
    Live,
}

/// The read model only serves an unfiltered, role-unrestricted page whose
/// tenant view is populated and contains no visibility-scoped rows the live
/// predicate would hide.
fn skills_page_source(
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
    catalog_card_usable: bool,
) -> SkillsPageSource {
    if catalog_card_usable && catalog_state_count_applies(keyword, filter, visibility) {
        SkillsPageSource::CatalogCard
    } else {
        SkillsPageSource::Live
    }
}

/// Inclusive rank bounds for one offset page: `(after_rank, through_rank)`.
fn catalog_rank_bounds(params: &OffsetListPageParams) -> (i64, i64) {
    (
        params.offset,
        params.offset.saturating_add(params.page_size),
    )
}

pub async fn list_skills_page(
    pool: &PgPool,
    cache: Option<&CatalogCache<SkillCatalogSnapshot>>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> SkillsResult<(Vec<SkillRecord>, i64)> {
    // The process snapshot already holds this tenant's cards in rank order, so
    // an unfiltered, policy-open page skips the usability, page and total round
    // trips. Every other shape keeps the read-model/live statement below.
    if let Some(cache) = cache.filter(|cache| !cache.is_dirty()) {
        if let Some(snapshot) = cache.load() {
            if let Some(page) = page_from_snapshot(
                &snapshot,
                tenant_id,
                organization_id,
                params,
                keyword,
                filter,
                visibility,
            ) {
                return Ok(page);
            }
        }
    }
    let card_usable = if catalog_state_count_applies(keyword, filter, visibility) {
        catalog_card_usable(pool, tenant_id, Some(organization_id)).await?
    } else {
        false
    };
    if skills_page_source(keyword, filter, visibility, card_usable) == SkillsPageSource::CatalogCard
    {
        let rows = catalog_card_page(pool, tenant_id, params).await?;
        let items = rows
            .iter()
            .map(row_to_skill)
            .collect::<SkillsResult<Vec<_>>>()?;
        let total = match catalog_item_count(pool, tenant_id).await? {
            Some(total) => total,
            None => count_catalog_card_rows(pool, tenant_id).await?,
        };
        return Ok((items, total));
    }

    let sql = skills_page_sql(visibility.is_enabled());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(filter.category_code());
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    let rows = query.fetch_all(pool).await.map_err(map_sqlx)?;
    let items = rows
        .iter()
        .map(row_to_skill)
        .collect::<SkillsResult<Vec<_>>>()?;
    let state_total = if catalog_state_count_applies(keyword, filter, visibility) {
        catalog_item_count(pool, tenant_id)
            .await?
            .filter(|total| *total >= 0)
    } else {
        None
    };
    let total = match state_total {
        Some(total) => total,
        None => {
            count_skills_catalog_rows(
                pool,
                tenant_id,
                organization_id,
                user_id,
                keyword,
                filter,
                visibility,
            )
            .await?
        }
    };
    Ok((items, total))
}

/// Paged public-market listing (`marketplace.public.list`).
///
/// The live statement only: the materialized card read model is keyed by the
/// caller's exact tenant view, while the public tiers span the verified
/// tenant's `organization_id = 0` bucket and the platform-global tier, so no
/// snapshot shortcut applies. The page and its fallback count share
/// [`public_skills_catalog_predicate`].
pub async fn list_public_skills_page(
    pool: &PgPool,
    tenant_id: u64,
    user_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> SkillsResult<(Vec<SkillRecord>, i64)> {
    let sql = public_skills_page_sql(visibility.is_enabled());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(filter.category_code());
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    let rows = query.fetch_all(pool).await.map_err(map_sqlx)?;
    let items = rows
        .iter()
        .map(row_to_skill)
        .collect::<SkillsResult<Vec<_>>>()?;
    let total =
        count_public_skills_catalog_rows(pool, tenant_id, user_id, keyword, filter, visibility)
            .await?;
    Ok((items, total))
}

async fn count_public_skills_catalog_rows(
    pool: &PgPool,
    tenant_id: u64,
    user_id: u64,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> SkillsResult<i64> {
    let sql = public_skills_total_sql(visibility.is_enabled());
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?)
        .bind(search_pattern(keyword))
        .bind(filter.category_code());
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    query
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)
        .and_then(|row| {
            row.try_get::<i64, _>(0)
                .map_err(|error| SkillsServiceError::Repository(error.to_string()))
        })
}

/// Whether the tenant's materialized cards are populated and entirely visible
/// to the unfiltered marketplace predicate.
///
/// Visibility-scoped rows (organization or owner-only) would need a viewer
/// predicate that the precomputed rank cannot apply without leaving holes in
/// the page, so such tenants keep the live statement instead. A negative
/// maintained count likewise means a content write made the view stale.
pub(crate) async fn catalog_card_usable(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: Option<u64>,
) -> SkillsResult<bool> {
    let tenant = uint64_to_int64(tenant_id, "tenant_id")?;
    let result = match organization_id {
        Some(organization_id) => {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (
                     SELECT 1 FROM skill_catalog_card
                     WHERE tenant_id = $1 AND organization_id = $2
                 )
                 AND NOT EXISTS (
                     SELECT 1 FROM skill_catalog_card
                     WHERE tenant_id = $1
                       AND (organization_id <> $2 OR visibility NOT IN (1, 3))
                 )
                 AND NOT EXISTS (
                     SELECT 1 FROM skills_catalog_read_state
                     WHERE tenant_id = $1 AND item_count = -1
                 )",
            )
            .bind(tenant)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .fetch_one(pool)
            .await
        }
        None => {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM skill_catalog_card WHERE tenant_id = $1)
                 AND NOT EXISTS (
                     SELECT 1 FROM skill_catalog_card
                     WHERE tenant_id = $1 AND visibility NOT IN (1, 3)
                 )
                 AND NOT EXISTS (
                     SELECT 1 FROM skills_catalog_read_state
                     WHERE tenant_id = $1 AND item_count = -1
                 )",
            )
            .bind(tenant)
            .fetch_one(pool)
            .await
        }
    };
    result.map_err(map_sqlx)
}

async fn catalog_card_page(
    pool: &PgPool,
    tenant_id: u64,
    params: OffsetListPageParams,
) -> SkillsResult<Vec<sqlx::postgres::PgRow>> {
    let (after_rank, through_rank) = catalog_rank_bounds(&params);
    sqlx::query(CATALOG_CARD_PAGE_SQL)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(after_rank)
        .bind(through_rank)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)
}

async fn count_catalog_card_rows(pool: &PgPool, tenant_id: u64) -> SkillsResult<i64> {
    sqlx::query_scalar::<_, i64>(CATALOG_CARD_COUNT_SQL)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)
}

const CATALOG_CARD_REFRESH_LOCK_KEY: &str = "sdkwork.skills.skill_catalog_card.refresh";

/// Rebuilds the materialized catalog cards and reports `(elapsed_ms, rows)`.
///
/// The scheduler is a later phase; this function is the single refresh entry
/// point. `CONCURRENTLY` needs the unique `(tenant_id, skill_id)` index the
/// migration creates, and cannot run inside a transaction block.
pub async fn refresh_catalog_card(pool: &PgPool) -> SkillsResult<(u64, i64)> {
    Ok(try_refresh_catalog_card(pool).await?.unwrap_or((0, -1)))
}

/// Rebuilds the materialized catalog cards while holding a session advisory
/// lock, returning `None` when another process already owns the refresh.
///
/// The materialized view has hundreds of thousands of rows, so the refresh runs
/// on one dedicated connection with an extended statement/lock guard and
/// restores the pooled session settings before returning.
pub async fn try_refresh_catalog_card(pool: &PgPool) -> SkillsResult<Option<(u64, i64)>> {
    let started = std::time::Instant::now();
    let mut conn = pool.acquire().await.map_err(map_sqlx)?;
    let acquired: bool =
        sqlx::query_scalar("SELECT pg_try_advisory_lock(hashtext(current_schema() || ':' || $1))")
            .bind(CATALOG_CARD_REFRESH_LOCK_KEY)
            .fetch_one(&mut *conn)
            .await
            .map_err(map_sqlx)?;
    if !acquired {
        return Ok(None);
    }

    let original_statement_timeout: String = sqlx::query_scalar("SHOW statement_timeout")
        .fetch_one(&mut *conn)
        .await
        .map_err(map_sqlx)?;
    let original_lock_timeout: String = sqlx::query_scalar("SHOW lock_timeout")
        .fetch_one(&mut *conn)
        .await
        .map_err(map_sqlx)?;
    let configure = async {
        sqlx::query("SELECT set_config('statement_timeout', '180s', false)")
            .execute(&mut *conn)
            .await
            .map_err(map_sqlx)?;
        sqlx::query("SELECT set_config('lock_timeout', '30s', false)")
            .execute(&mut *conn)
            .await
            .map_err(map_sqlx)?;
        Ok::<(), SkillsServiceError>(())
    }
    .await;
    let result = match configure {
        Ok(()) => refresh_catalog_card_on_connection(&mut conn, started).await,
        Err(error) => Err(error),
    };
    let restore = async {
        sqlx::query("SELECT set_config('statement_timeout', $1, false)")
            .bind(&original_statement_timeout)
            .execute(&mut *conn)
            .await
            .map_err(map_sqlx)?;
        sqlx::query("SELECT set_config('lock_timeout', $1, false)")
            .bind(&original_lock_timeout)
            .execute(&mut *conn)
            .await
            .map_err(map_sqlx)?;
        Ok::<(), SkillsServiceError>(())
    }
    .await;
    let unlock = sqlx::query("SELECT pg_advisory_unlock(hashtext(current_schema() || ':' || $1))")
        .bind(CATALOG_CARD_REFRESH_LOCK_KEY)
        .execute(&mut *conn)
        .await;
    if restore.is_err() || unlock.is_err() {
        // Never return a connection with modified session guards to the pool.
        let _ = conn.detach();
    }
    result.map(Some)
}

async fn refresh_catalog_card_on_connection(
    conn: &mut sqlx::PgConnection,
    started: std::time::Instant,
) -> SkillsResult<(u64, i64)> {
    // Capture the generations before the concurrent rebuild. A content commit
    // landing during the refresh advances its tenant's revision and leaves
    // `item_count = -1`; the conditional count update must not overwrite that
    // invalidation with the snapshot this refresh just replaced.
    let revisions = sqlx::query_as::<_, (i64, i64)>(
        "SELECT tenant_id, revision FROM skills_catalog_read_state",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(map_sqlx)?;
    sqlx::query("REFRESH MATERIALIZED VIEW CONCURRENTLY skill_catalog_card")
        .execute(&mut *conn)
        .await
        .map_err(map_sqlx)?;
    let row_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM skill_catalog_card")
        .fetch_one(&mut *conn)
        .await
        .map_err(map_sqlx)?;
    let tenant_counts = sqlx::query_as::<_, (i64, i64)>(
        "SELECT tenant_id, COUNT(*) FROM skill_catalog_card GROUP BY tenant_id",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(map_sqlx)?;
    for (tenant_id, revision) in revisions {
        let count = tenant_counts
            .iter()
            .find(|(candidate, _)| *candidate == tenant_id)
            .map(|(_, count)| *count)
            .unwrap_or(0);
        sqlx::query(
            "UPDATE skills_catalog_read_state
             SET item_count = $3, revision = revision + 1,
                 refreshed_at = CURRENT_TIMESTAMP
             WHERE tenant_id = $1 AND revision = $2 AND item_count = -1",
        )
        .bind(tenant_id)
        .bind(revision)
        .bind(count)
        .execute(&mut *conn)
        .await
        .map_err(map_sqlx)?;
    }
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok((elapsed_ms, row_count))
}

/// Whether the tenant state row's `item_count` describes this request.
///
/// `item_count` is the unfiltered tenant catalog size. A keyword or category
/// narrows the result set, and an enabled role policy adds a grant predicate;
/// those requests must use the exact count so `total_pages` and `has_more`
/// describe the page that was actually returned.
pub(crate) fn catalog_state_count_applies(
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> bool {
    search_pattern(keyword) == "%" && filter.category_code().is_none() && !visibility.is_enabled()
}

/// The maintained item count for one tenant, when the read model has a row.
async fn catalog_item_count(pool: &PgPool, tenant_id: u64) -> SkillsResult<Option<i64>> {
    sqlx::query_scalar::<_, i64>(
        "SELECT item_count FROM skills_catalog_read_state WHERE tenant_id = $1",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)
}

/// Exact total used until the tenant's read-model state row exists.
async fn count_skills_catalog_rows(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    visibility: &VisibilityFilter,
) -> SkillsResult<i64> {
    let sql = skills_total_sql(visibility.is_enabled());
    let mut query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?)
        .bind(search_pattern(keyword))
        .bind(filter.category_code());
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    query.fetch_one(pool).await.map_err(map_sqlx)
}

pub async fn get_skill(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    skill_key: &str,
    visibility: &VisibilityFilter,
) -> SkillsResult<SkillRecord> {
    let role_predicate = visibility
        .is_enabled()
        .then(|| {
            format!(
                "AND {}",
                role_restricted_predicate("p", "skills_visibility_grant", "$5")
            )
        })
        .unwrap_or_default();
    let sql = format!(
        "{SKILL_SELECT}
         WHERE s.tenant_id = $1 AND s.organization_id = $3 AND s.skill_key = $2
           AND s.deleted_at IS NULL
           AND s.enabled = 1 AND s.market_status = 'published' AND s.review_status = 'approved'
           AND p.status = 1
           AND p.organization_id = $3
           AND (p.visibility IN (1, 2, 3)
                OR (p.visibility = 0 AND p.owner_user_id = $4))
           {role_predicate}
         LIMIT 1"
    );
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(skill_key)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?);
    if visibility.is_enabled() {
        query = query.bind(visibility.viewer().role_codes().to_vec());
    }
    let row = query.fetch_optional(pool).await.map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_skill)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(skill_key.to_string()))
}

/// Whether an empty page has to re-read the first row to recover the total.
///
/// [`page`] only sees the `COUNT(*) OVER()` total when the window returns at
/// least one row, so a page past the end would otherwise report `0`. The paged
/// readers then re-run their statement as `LIMIT 1 OFFSET 0`, which keeps the
/// reported total independent of the requested page. Page one never needs the
/// extra round trip: an empty first page really has no matching rows.
fn needs_first_page_refetch(items_len: usize, offset: i64) -> bool {
    items_len == 0 && offset > 0
}

/// Reads the window total (`LIST_TOTAL_SQL_COLUMN`) carried by one paged row.
fn row_total(row: &sqlx::postgres::PgRow) -> i64 {
    row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN).unwrap_or(0)
}

/// Splits a paged result set into its items and exact total.
///
/// The total is the `COUNT(*) OVER()` column the paged listings select, so it is
/// exact for any page that returns rows. An empty result reports `0` here
/// because no row carries the total; the paged readers then re-read the first
/// row via [`needs_first_page_refetch`] so the reported total does not depend on
/// the requested page.
fn page<T>(
    rows: Vec<sqlx::postgres::PgRow>,
    mapper: fn(&sqlx::postgres::PgRow) -> SkillsResult<T>,
) -> SkillsResult<(Vec<T>, i64)> {
    let total = rows.first().map(row_total).unwrap_or(0);
    let items = rows.iter().map(mapper).collect::<SkillsResult<Vec<_>>>()?;
    Ok((items, total))
}

pub async fn get_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_id: u64,
) -> SkillsResult<SkillCategoryRecord> {
    let row = sqlx::query(
        "SELECT id, uuid, tenant_id, organization_id, category_type, code, name, description,
                parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                permission_code, visible, status, version,
                created_at, updated_at
         FROM skills_category
         WHERE id=$1 AND tenant_id=$2 AND organization_id=$3
           AND deleted_at IS NULL LIMIT 1",
    )
    .bind(uint64_to_int64(category_id, "category_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill category {category_id}")))
}

/// Paged skill category listing.
fn categories_page_sql() -> String {
    format!(
        "SELECT id, uuid, tenant_id, organization_id, category_type, code, name, description,
                parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                permission_code, visible, status, version,
                created_at, updated_at,
                COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM skills_category
         WHERE category_type = $1 AND tenant_id = $2
           AND organization_id = $8 AND deleted_at IS NULL
           AND ($3 = '%' OR name ILIKE $3 OR code ILIKE $3)
           AND (NOT $6::boolean OR (visible = 1 AND status = 1))
           AND ($7::smallint IS NULL OR status = $7)
         ORDER BY sort_weight ASC, created_at DESC, id DESC LIMIT $4 OFFSET $5"
    )
}

/// Paged public-market category listing: only the shared tenant-global
/// (`organization_id = 0`) tier of the verified tenant plus the
/// platform-global (`tenant_id = 0, organization_id = 0`) tier.
fn public_categories_page_sql() -> String {
    format!(
        "SELECT id, uuid, tenant_id, organization_id, category_type, code, name, description,
                parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                permission_code, visible, status, version,
                created_at, updated_at,
                COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM skills_category
         WHERE category_type = $1
           AND ((tenant_id = $2 AND organization_id = 0)
                OR (tenant_id = 0 AND organization_id = 0))
           AND deleted_at IS NULL
           AND ($3 = '%' OR name ILIKE $3 OR code ILIKE $3)
           AND (NOT $6::boolean OR (visible = 1 AND status = 1))
           AND ($7::smallint IS NULL OR status = $7)
         ORDER BY sort_weight ASC, created_at DESC, id DESC LIMIT $4 OFFSET $5"
    )
}

pub async fn list_public_categories_page(
    pool: &PgPool,
    tenant_id: u64,
    category_type: &str,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    visible_only: bool,
    status: Option<i16>,
) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
    let sql = public_categories_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(category_type)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(visible_only)
        .bind(status)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_category)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(category_type)
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(search_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(visible_only)
            .bind(status)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

/// One public-market category by id from the shared tiers.
pub async fn get_public_category(
    pool: &PgPool,
    tenant_id: u64,
    category_id: u64,
) -> SkillsResult<SkillCategoryRecord> {
    let row = sqlx::query(
        "SELECT id, uuid, tenant_id, organization_id, category_type, code, name, description,
                parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                permission_code, visible, status, version,
                created_at, updated_at
         FROM skills_category
         WHERE id=$1
           AND ((tenant_id=$2 AND organization_id=0)
                OR (tenant_id=0 AND organization_id=0))
           AND deleted_at IS NULL LIMIT 1",
    )
    .bind(uint64_to_int64(category_id, "category_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("public skill category {category_id}")))
}

pub async fn list_categories_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_type: &str,
    params: OffsetListPageParams,
    keyword: Option<&str>,
    visible_only: bool,
    status: Option<i16>,
) -> SkillsResult<(Vec<SkillCategoryRecord>, i64)> {
    let sql = categories_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(category_type)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(visible_only)
        .bind(status)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_category)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(category_type)
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(search_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(visible_only)
            .bind(status)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn upsert_category(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    record: SkillCategoryRecord,
) -> SkillsResult<SkillCategoryRecord> {
    let tags_json = serde_json::to_value(&record.tags)
        .map_err(|error| SkillsServiceError::Repository(format!("encode tags failed: {error}")))?;
    let attributes_json = serde_json::to_value(&record.attributes).map_err(|error| {
        SkillsServiceError::Repository(format!("encode attributes failed: {error}"))
    })?;
    let row = if record.id == 0 {
        sqlx::query(
            "INSERT INTO skills_category (
                 id, uuid, tenant_id, organization_id, category_type, code, name, description,
                 parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                 permission_code, visible, status, version
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,1)
             RETURNING id, uuid, tenant_id, organization_id, category_type, code, name,
                       description, parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                       permission_code, visible, status, version, created_at, updated_at",
        )
        .bind(next_id(id_generator)?)
        .bind(new_uuid())
        .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(record.organization_id, "organization_id")?)
        .bind(&record.category_type)
        .bind(&record.code)
        .bind(&record.name)
        .bind(&record.description)
        .bind(optional_uint64_to_int64(record.parent_id, "parent_id")?)
        .bind(record.sort_weight)
        .bind(&record.icon_ref)
        .bind(tags_json)
        .bind(attributes_json)
        .bind(&record.permission_code)
        .bind(i16::from(record.visible))
        .bind(record.status)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)?
    } else {
        sqlx::query(
            "UPDATE skills_category SET name=$4, description=$5, parent_id=$6,
                    sort_weight=$7, icon_ref=$8, tags_json=$9, attributes_json=$10,
                    permission_code=$11, visible=$12, status=$13,
                    version=version+1, updated_at=CURRENT_TIMESTAMP
             WHERE id=$1 AND tenant_id = $2 AND organization_id = $14 AND version=$3
               AND deleted_at IS NULL
             RETURNING id, uuid, tenant_id, organization_id, category_type, code, name,
                       description, parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                       permission_code, visible, status, version, created_at, updated_at",
        )
        .bind(uint64_to_int64(record.id, "id")?)
        .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(record.version, "version")?)
        .bind(&record.name)
        .bind(&record.description)
        .bind(optional_uint64_to_int64(record.parent_id, "parent_id")?)
        .bind(record.sort_weight)
        .bind(&record.icon_ref)
        .bind(tags_json)
        .bind(attributes_json)
        .bind(&record.permission_code)
        .bind(i16::from(record.visible))
        .bind(record.status)
        .bind(uint64_to_int64(record.organization_id, "organization_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?
        .ok_or_else(|| SkillsServiceError::Conflict("category version changed".to_string()))?
    };
    row_to_category(&row)
}

/// Soft-deletes one live category and returns the tombstoned record.
pub async fn delete_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_id: u64,
) -> SkillsResult<SkillCategoryRecord> {
    let row = sqlx::query(
        "UPDATE skills_category
         SET status=2, deleted_at=CURRENT_TIMESTAMP, version=version+1,
             updated_at=CURRENT_TIMESTAMP
         WHERE id=$1 AND tenant_id = $2 AND organization_id = $3
           AND deleted_at IS NULL
         RETURNING id, uuid, tenant_id, organization_id, category_type, code, name,
                   description, parent_id, sort_weight, icon_ref, tags_json, attributes_json,
                   permission_code, visible, status, version, created_at, updated_at",
    )
    .bind(uint64_to_int64(category_id, "category_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill category {category_id}")))
}

/// Number of live skills filed under one category.
pub async fn count_skills_in_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_id: u64,
) -> SkillsResult<i64> {
    let row = sqlx::query(
        "SELECT COUNT(*) AS skill_count
         FROM skills_category_binding b
         JOIN skills_definition d
           ON d.id = b.skill_id AND d.tenant_id = b.tenant_id
          AND d.organization_id = $3 AND d.deleted_at IS NULL
         WHERE b.tenant_id = $1 AND b.category_id = $2",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(category_id, "category_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_one(pool)
    .await
    .map_err(map_sqlx)?;
    row.try_get::<i64, _>("skill_count").map_err(map_sqlx)
}

/// Rewrites one sibling group's order in one statement.
pub async fn apply_category_order(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    orders: &[(u64, i32)],
) -> SkillsResult<()> {
    if orders.is_empty() {
        return Ok(());
    }
    let ids = orders
        .iter()
        .map(|(id, _)| uint64_to_int64(*id, "category_id"))
        .collect::<SkillsResult<Vec<_>>>()?;
    let sort_weights = orders.iter().map(|(_, order)| *order).collect::<Vec<_>>();
    let result = sqlx::query(
        "WITH ordered AS (
             SELECT *
             FROM unnest($2::bigint[], $3::integer[]) AS entries(category_id, sort_weight)
         )
         UPDATE skills_category AS category
         SET sort_weight = ordered.sort_weight,
             version = category.version + 1,
             updated_at = CURRENT_TIMESTAMP
         FROM ordered
         WHERE category.tenant_id = $1
           AND category.organization_id = $4
           AND category.id = ordered.category_id
           AND category.deleted_at IS NULL",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(ids)
    .bind(sort_weights)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(pool)
    .await
    .map_err(map_sqlx)?;
    let expected = u64::try_from(orders.len()).unwrap_or(u64::MAX);
    if result.rows_affected() != expected {
        return Err(SkillsServiceError::NotFound(
            "one or more skill categories no longer exist".to_string(),
        ));
    }
    Ok(())
}

/// Paged skill capability listing.
fn capabilities_page_sql() -> String {
    format!(
        "SELECT id, uuid, tenant_id, organization_id, capability_key, display_name,
                description, risk_level, status, version, created_at, updated_at,
                COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM skills_capability
         WHERE tenant_id IN (0,$1) AND organization_id IN (0,$5)
           AND deleted_at IS NULL
           AND ($2='%' OR capability_key ILIKE $2 OR display_name ILIKE $2)
         ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4"
    )
}

pub async fn list_capabilities_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    params: OffsetListPageParams,
    keyword: Option<&str>,
) -> SkillsResult<(Vec<SkillCapabilityRecord>, i64)> {
    let sql = capabilities_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(search_pattern(keyword))
        .bind(params.page_size)
        .bind(params.offset)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_capability)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(search_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_capability(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    capability_id: u64,
) -> SkillsResult<SkillCapabilityRecord> {
    let row = sqlx::query(
        "SELECT id, uuid, tenant_id, organization_id, capability_key, display_name,
                description, risk_level, status, version, created_at, updated_at
         FROM skills_capability
         WHERE id=$1 AND tenant_id IN (0,$2) AND organization_id IN (0,$3)
           AND deleted_at IS NULL LIMIT 1",
    )
    .bind(uint64_to_int64(capability_id, "capability_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_capability)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill capability {capability_id}")))
}

pub async fn upsert_capability(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    record: SkillCapabilityRecord,
) -> SkillsResult<SkillCapabilityRecord> {
    let row = if record.id == 0 {
        sqlx::query(
            "INSERT INTO skills_capability (
                 id, uuid, tenant_id, organization_id, capability_key, display_name,
                 description, risk_level, status, version
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,1)
             RETURNING id, uuid, tenant_id, organization_id, capability_key, display_name,
                       description, risk_level, status, version, created_at, updated_at",
        )
        .bind(next_id(id_generator)?)
        .bind(new_uuid())
        .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(record.organization_id, "organization_id")?)
        .bind(&record.capability_key)
        .bind(&record.display_name)
        .bind(&record.description)
        .bind(record.risk_level.as_str())
        .bind(record.status)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)?
    } else {
        sqlx::query(
            "UPDATE skills_capability SET display_name=$4, description=$5, risk_level=$6,
                    status=$7, version=version+1, updated_at=CURRENT_TIMESTAMP
             WHERE id=$1 AND tenant_id = $2 AND organization_id = $8 AND version=$3
               AND deleted_at IS NULL
             RETURNING id, uuid, tenant_id, organization_id, capability_key, display_name,
                       description, risk_level, status, version, created_at, updated_at",
        )
        .bind(uint64_to_int64(record.id, "id")?)
        .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(record.version, "version")?)
        .bind(&record.display_name)
        .bind(&record.description)
        .bind(record.risk_level.as_str())
        .bind(record.status)
        .bind(uint64_to_int64(record.organization_id, "organization_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?
        .ok_or_else(|| SkillsServiceError::Conflict("capability version changed".to_string()))?
    };
    row_to_capability(&row)
}

/// Paged artifact listing for one package over `ARTIFACT_SELECT`.
fn artifacts_page_sql() -> String {
    format!(
        "SELECT artifact_rows.*, COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM ({ARTIFACT_SELECT} WHERE a.tenant_id=$1 AND a.package_id=$2
               AND a.package_id IN (
                   SELECT p.id FROM skills_package p
                   WHERE p.tenant_id=$1 AND p.organization_id=$5 AND p.deleted_at IS NULL
               )) artifact_rows
         ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4"
    )
}

pub async fn list_artifacts_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
    params: OffsetListPageParams,
) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
    let sql = artifacts_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(package_id, "package_id")?)
        .bind(params.page_size)
        .bind(params.offset)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_artifact)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(uint64_to_int64(package_id, "package_id")?)
            .bind(1_i64)
            .bind(0_i64)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

/// One artifact of one package, scoped by tenant and package.
pub async fn get_scoped_artifact(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
    artifact_id: u64,
) -> SkillsResult<SkillArtifactRecord> {
    let sql = format!(
        "{ARTIFACT_SELECT} WHERE a.tenant_id=$1 AND a.package_id=$2 AND a.id=$3
             AND a.package_id IN (
                 SELECT p.id FROM skills_package p
                 WHERE p.tenant_id=$1 AND p.organization_id=$4 AND p.deleted_at IS NULL
             ) LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(package_id, "package_id")?)
        .bind(uint64_to_int64(artifact_id, "artifact_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_artifact)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill artifact {artifact_id}")))
}

/// Paged installable artifact listing for a package visible to the caller.
fn installable_artifacts_page_sql() -> String {
    format!(
        "SELECT artifact_rows.*, COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM ({ARTIFACT_SELECT}
               JOIN skills_package p
                 ON p.id=a.package_id AND p.tenant_id=a.tenant_id AND p.deleted_at IS NULL
               JOIN skills_definition s
                 ON s.package_id=p.id AND s.tenant_id=p.tenant_id
                  AND s.organization_id=p.organization_id AND s.deleted_at IS NULL
               WHERE a.tenant_id=$1 AND a.package_id=$2 AND a.status='published'
                 AND p.status=1
                 AND s.enabled=1 AND s.market_status='published' AND s.review_status='approved'
                 AND p.organization_id=$3
                 AND (p.visibility IN (1, 2, 3)
                      OR (p.visibility=0 AND p.owner_user_id=$4))
         ) artifact_rows
         ORDER BY published_at DESC, created_at DESC, id DESC LIMIT $5 OFFSET $6"
    )
}

pub async fn list_installable_artifacts_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    package_id: u64,
    params: OffsetListPageParams,
) -> SkillsResult<(Vec<SkillArtifactRecord>, i64)> {
    let sql = installable_artifacts_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(package_id, "package_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(uint64_to_int64(user_id, "user_id")?)
        .bind(params.page_size)
        .bind(params.offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_artifact)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(uint64_to_int64(package_id, "package_id")?)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .bind(uint64_to_int64(user_id, "user_id")?)
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn create_artifact(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    artifact: SkillArtifactRecord,
) -> SkillsResult<SkillArtifactRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let owns_package = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM skills_package
         WHERE id=$1 AND tenant_id=$2 AND organization_id=$3 AND deleted_at IS NULL)",
    )
    .bind(uint64_to_int64(artifact.package_id, "package_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if !owns_package {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {}",
            artifact.package_id
        )));
    }
    let artifact_id = insert_artifact(&mut tx, id_generator, organization_id, artifact).await?;
    tx.commit().await.map_err(map_sqlx)?;
    get_artifact(
        pool,
        tenant_id,
        organization_id,
        int64_to_uint64(artifact_id, "artifact_id")?,
    )
    .await
}

/// Updates one existing artifact version within the owning package scope.
/// Status columns advance monotonically (published_at/yanked_at), capability
/// bindings are replaced as a set, and an update that would leave an active
/// package without any published artifact is rejected inside the transaction.
pub async fn update_artifact(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    artifact: SkillArtifactRecord,
) -> SkillsResult<SkillArtifactRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = uint64_to_int64(tenant_id, "tenant_id")?;
    let organization = uint64_to_int64(organization_id, "organization_id")?;
    let package_id = uint64_to_int64(artifact.package_id, "package_id")?;
    let artifact_id = uint64_to_int64(artifact.id, "artifact_id")?;
    let owns_package = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM skills_package
         WHERE id=$1 AND tenant_id=$2 AND organization_id=$3 AND deleted_at IS NULL)",
    )
    .bind(package_id)
    .bind(tenant)
    .bind(organization)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if !owns_package {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {}",
            artifact.package_id
        )));
    }
    let current_status = sqlx::query_scalar::<_, String>(
        "SELECT status FROM skills_artifact
         WHERE id=$1 AND tenant_id=$2 AND package_id=$3 FOR UPDATE",
    )
    .bind(artifact_id)
    .bind(tenant)
    .bind(package_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?
    .ok_or_else(|| SkillsServiceError::NotFound(format!("skill artifact {}", artifact.id)))?;
    if current_status != artifact.status.as_str()
        && crate::support::artifact_status(&current_status)? != SkillArtifactStatus::Draft
        && artifact.status == SkillArtifactStatus::Draft
    {
        return Err(SkillsServiceError::InvalidArgument(
            "a published artifact cannot return to draft".to_string(),
        ));
    }
    let source_json = serde_json::to_string(&artifact.source).map_err(|error| {
        SkillsServiceError::Repository(format!("encode artifact source json failed: {error}"))
    })?;
    let input_schema_json = json_value_to_text(&artifact.input_schema, "input_schema")?;
    let output_schema_json = json_value_to_text(&artifact.output_schema, "output_schema")?;
    let config_schema_json = json_value_to_text(&artifact.config_schema, "config_schema")?;
    let default_config_json = json_value_to_text(&artifact.default_config, "default_config")?;
    let (artifact_ref, checksum_sha256, size_bytes) = artifact_source_columns(&artifact.source);
    let status = artifact.status.as_str();
    let updated = sqlx::query(
        "UPDATE skills_artifact SET
             version_label=$4, source_json=$5, artifact_ref=$6, checksum_sha256=$7,
             size_bytes=$8, invocation_kind=$9, entrypoint=$10,
             input_schema_json=$11, output_schema_json=$12, config_schema_json=$13,
             default_config_json=$14, security_profile_id=$15, status=$16,
             published_at = CASE
                 WHEN $16 = 'draft' THEN NULL
                 ELSE COALESCE(published_at, CURRENT_TIMESTAMP)
             END,
             yanked_at = CASE
                 WHEN $16 = 'published' THEN NULL
                 WHEN $16 = 'yanked' THEN CURRENT_TIMESTAMP
                 ELSE NULL
             END
         WHERE id=$1 AND tenant_id=$2 AND package_id=$3",
    )
    .bind(artifact_id)
    .bind(tenant)
    .bind(package_id)
    .bind(&artifact.version_label)
    .bind(source_json)
    .bind(artifact_ref)
    .bind(checksum_sha256)
    .bind(size_bytes)
    .bind(artifact.invocation_kind.as_str())
    .bind(&artifact.entrypoint)
    .bind(input_schema_json)
    .bind(output_schema_json)
    .bind(config_schema_json)
    .bind(default_config_json)
    .bind(&artifact.security_profile_id)
    .bind(status)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if updated.rows_affected() != 1 {
        return Err(SkillsServiceError::NotFound(format!(
            "skill artifact {}",
            artifact.id
        )));
    }
    sqlx::query("DELETE FROM skills_artifact_capability WHERE artifact_id=$1 AND tenant_id=$2")
        .bind(artifact_id)
        .bind(tenant)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    for key in &artifact.capability_keys {
        let capability_id = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM skills_capability
             WHERE capability_key=$1 AND status=1 AND deleted_at IS NULL
               AND ((tenant_id=$2 AND organization_id=$3)
                    OR (tenant_id=$2 AND organization_id=0)
                    OR (tenant_id=0 AND organization_id=0))
             ORDER BY CASE
                 WHEN tenant_id=$2 AND organization_id=$3 THEN 0
                 WHEN tenant_id=$2 AND organization_id=0 THEN 1
                 ELSE 2
             END, id ASC
             LIMIT 1",
        )
        .bind(key)
        .bind(tenant)
        .bind(organization)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_sqlx)?
        .ok_or_else(|| SkillsServiceError::InvalidArgument(format!("unknown capability: {key}")))?;
        sqlx::query(
            "INSERT INTO skills_artifact_capability
             (id, tenant_id, artifact_id, capability_id, required) VALUES ($1,$2,$3,$4,1)",
        )
        .bind(next_id(id_generator)?)
        .bind(tenant)
        .bind(artifact_id)
        .bind(capability_id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    if artifact.status != SkillArtifactStatus::Published {
        let leaves_active_without_published = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(
                 SELECT 1 FROM skills_package p
                 WHERE p.id=$1 AND p.tenant_id=$2 AND p.organization_id=$3
                   AND p.status=1 AND p.deleted_at IS NULL
                   AND NOT EXISTS (
                       SELECT 1 FROM skills_artifact a
                       WHERE a.tenant_id=p.tenant_id AND a.package_id=p.id
                         AND a.status='published'
                   )
             )",
        )
        .bind(package_id)
        .bind(tenant)
        .bind(organization)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        if leaves_active_without_published {
            return Err(SkillsServiceError::InvalidArgument(
                "an active package requires a published artifact".to_string(),
            ));
        }
    }
    bump_catalog_read_revision(&mut tx, tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    get_artifact(pool, tenant_id, organization_id, artifact.id).await
}

async fn get_artifact(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    artifact_id: u64,
) -> SkillsResult<SkillArtifactRecord> {
    let sql = format!(
        "{ARTIFACT_SELECT} WHERE a.id=$1 AND a.tenant_id=$2
         AND a.package_id IN (
             SELECT p.id FROM skills_package p
             WHERE p.tenant_id=$2 AND p.organization_id=$3 AND p.deleted_at IS NULL
         ) LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(artifact_id, "artifact_id")?)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_artifact)
        .transpose()?
        .ok_or_else(|| SkillsServiceError::NotFound(format!("skill artifact {artifact_id}")))
}

pub async fn create_skill_package(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    record: SkillPackageRecord,
    mut initial_artifact: SkillArtifactRecord,
) -> SkillsResult<SkillPackageRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tags_json = string_list_to_json(&record.tags, "tags")?;
    let screenshot_refs_json = string_list_to_json(&record.screenshot_refs, "screenshot_refs")?;
    let package_id = next_id(id_generator)?;
    let skill_id = next_id(id_generator)?;
    sqlx::query(
        "INSERT INTO skills_package (
             id, uuid, tenant_id, organization_id, owner_user_id, package_key, code,
             display_name, summary, description, cover_ref, screenshot_refs, tags_json,
             role_restricted, status, visibility, featured, sort_weight, version
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::jsonb,$13,$14,$15,$16,$17,$18,1)",
    )
    .bind(package_id)
    .bind(new_uuid())
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .bind(uint64_to_int64(record.owner_user_id, "owner_user_id")?)
    .bind(&record.package_key)
    .bind(&record.code)
    .bind(&record.display_name)
    .bind(&record.summary)
    .bind(&record.description)
    .bind(&record.cover_ref)
    .bind(screenshot_refs_json)
    .bind(tags_json)
    .bind(!record.allowed_role_codes.is_empty())
    .bind(record.status.as_db_code())
    .bind(record.visibility.as_db_code())
    .bind(i16::from(record.featured))
    .bind(record.sort_weight)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    replace_visibility_grants(
        &mut tx,
        record.tenant_id,
        record.organization_id,
        int64_to_uint64(package_id, "package_id")?,
        &record.allowed_role_codes,
    )
    .await?;
    sqlx::query(
        "INSERT INTO skills_definition (
             id, uuid, tenant_id, organization_id, skill_key, package_id, market_status,
             review_status, enabled, featured, version
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,1)",
    )
    .bind(skill_id)
    .bind(new_uuid())
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .bind(&record.skill_key)
    .bind(package_id)
    .bind(package_market_status(record.status))
    .bind(package_review_status(record.status))
    .bind(i16::from(record.status == SkillLifecycleStatus::Active))
    .bind(i16::from(record.featured))
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    replace_category_bindings(
        &mut tx,
        id_generator,
        record.tenant_id,
        record.organization_id,
        skill_id,
        &record.categories,
    )
    .await?;
    initial_artifact.tenant_id = record.tenant_id;
    initial_artifact.package_id = int64_to_uint64(package_id, "package_id")?;
    insert_artifact(
        &mut tx,
        id_generator,
        record.organization_id,
        initial_artifact,
    )
    .await?;
    bump_catalog_read_revision(&mut tx, record.tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    get_skill_package(
        pool,
        record.tenant_id,
        record.organization_id,
        int64_to_uint64(package_id, "package_id")?,
    )
    .await
}

/// Clones one public package into the organization scope carried by
/// `record` (`marketplace.public.import`).
///
/// Everything lands in one transaction: the package, definition, visibility
/// grants and category bindings are written under the target
/// `(tenant_id, organization_id)` exactly like
/// [`create_skill_package`], while the artifacts are copied **verbatim**
/// from the source rows (`source_json` and schema texts are never parsed
/// into the typed source enum, so a mirrored `skillhub` source descriptor
/// clones intact) together with their capability bindings. Yanked artifacts
/// are withdrawn releases and never clone. The source stays bound to the
/// public tiers inside the transaction: the tenant-global tier of the
/// verified tenant (`record.tenant_id`) or the platform-global tier.
/// Uniqueness of `skill_key`/`package_key`/`code` inside the target
/// organization is checked before any write, so a repeat import conflicts
/// instead of overwriting the imported copy.
pub async fn import_public_skill_package(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    record: SkillPackageRecord,
    source_tenant_id: u64,
    source_package_id: u64,
) -> SkillsResult<SkillPackageRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = uint64_to_int64(record.tenant_id, "tenant_id")?;
    let organization = uint64_to_int64(record.organization_id, "organization_id")?;
    let source_tenant = uint64_to_int64(source_tenant_id, "source_tenant_id")?;
    let source_rows = sqlx::query(
        "SELECT a.id, a.version_label, a.source_json, a.artifact_ref,
                a.checksum_sha256, a.size_bytes, a.invocation_kind, a.entrypoint,
                a.input_schema_json, a.output_schema_json, a.config_schema_json,
                a.default_config_json, a.security_profile_id, a.status,
                a.published_at::text AS published_at_text, a.yanked_at::text AS yanked_at_text
         FROM skills_artifact a
         JOIN skills_package p
           ON p.id = a.package_id AND p.tenant_id = a.tenant_id AND p.deleted_at IS NULL
         WHERE a.package_id = $1 AND a.tenant_id = $2 AND a.status <> 'yanked'
           AND ((p.tenant_id = $3 AND p.organization_id = 0)
                OR (p.tenant_id = 0 AND p.organization_id = 0))
         ORDER BY a.created_at ASC, a.id ASC",
    )
    .bind(uint64_to_int64(source_package_id, "source_package_id")?)
    .bind(source_tenant)
    .bind(tenant)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if source_rows.is_empty() {
        return Err(SkillsServiceError::InvalidArgument(
            "public skill package has no importable artifact".to_string(),
        ));
    }
    let has_published = source_rows
        .iter()
        .any(|row| row.try_get::<String, _>("status").unwrap_or_default() == "published");
    if !has_published {
        return Err(SkillsServiceError::InvalidArgument(
            "an active package requires a published artifact".to_string(),
        ));
    }
    let skill_conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM skills_definition
             WHERE tenant_id = $1 AND organization_id = $2 AND skill_key = $3
               AND deleted_at IS NULL
         )",
    )
    .bind(tenant)
    .bind(organization)
    .bind(&record.skill_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if skill_conflict {
        return Err(SkillsServiceError::Conflict(format!(
            "skill package already exists in this organization: {}",
            record.skill_key
        )));
    }
    let package_conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM skills_package
             WHERE tenant_id = $1 AND organization_id = $2
               AND (package_key = $3 OR code = $4) AND deleted_at IS NULL
         )",
    )
    .bind(tenant)
    .bind(organization)
    .bind(&record.package_key)
    .bind(&record.code)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if package_conflict {
        return Err(SkillsServiceError::Conflict(format!(
            "skill package already exists in this organization: {}",
            record.package_key
        )));
    }
    let tags_json = string_list_to_json(&record.tags, "tags")?;
    let screenshot_refs_json = string_list_to_json(&record.screenshot_refs, "screenshot_refs")?;
    let package_id = next_id(id_generator)?;
    let skill_id = next_id(id_generator)?;
    sqlx::query(
        "INSERT INTO skills_package (
             id, uuid, tenant_id, organization_id, owner_user_id, package_key, code,
             display_name, summary, description, cover_ref, screenshot_refs, tags_json,
             role_restricted, status, visibility, featured, sort_weight, version
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::jsonb,$13,$14,$15,$16,$17,$18,1)",
    )
    .bind(package_id)
    .bind(new_uuid())
    .bind(tenant)
    .bind(organization)
    .bind(uint64_to_int64(record.owner_user_id, "owner_user_id")?)
    .bind(&record.package_key)
    .bind(&record.code)
    .bind(&record.display_name)
    .bind(&record.summary)
    .bind(&record.description)
    .bind(&record.cover_ref)
    .bind(screenshot_refs_json)
    .bind(tags_json)
    .bind(!record.allowed_role_codes.is_empty())
    .bind(record.status.as_db_code())
    .bind(record.visibility.as_db_code())
    .bind(i16::from(record.featured))
    .bind(record.sort_weight)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    replace_visibility_grants(
        &mut tx,
        record.tenant_id,
        record.organization_id,
        int64_to_uint64(package_id, "package_id")?,
        &record.allowed_role_codes,
    )
    .await?;
    sqlx::query(
        "INSERT INTO skills_definition (
             id, uuid, tenant_id, organization_id, skill_key, package_id, market_status,
             review_status, enabled, featured, version
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,1)",
    )
    .bind(skill_id)
    .bind(new_uuid())
    .bind(tenant)
    .bind(organization)
    .bind(&record.skill_key)
    .bind(package_id)
    .bind(package_market_status(record.status))
    .bind(package_review_status(record.status))
    .bind(i16::from(record.status == SkillLifecycleStatus::Active))
    .bind(i16::from(record.featured))
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    replace_category_bindings(
        &mut tx,
        id_generator,
        record.tenant_id,
        record.organization_id,
        skill_id,
        &record.categories,
    )
    .await?;
    for source in &source_rows {
        let source_artifact_id: i64 = source.try_get("id").map_err(map_sqlx)?;
        let artifact_id = next_id(id_generator)?;
        sqlx::query(
            "INSERT INTO skills_artifact (
                 id, uuid, tenant_id, package_id, version_label, source_json,
                 artifact_ref, checksum_sha256, size_bytes, invocation_kind, entrypoint,
                 input_schema_json, output_schema_json, config_schema_json,
                 default_config_json, security_profile_id, status, published_at, yanked_at
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,
                       CAST($18 AS timestamptz), CAST($19 AS timestamptz))",
        )
        .bind(artifact_id)
        .bind(new_uuid())
        .bind(tenant)
        .bind(package_id)
        .bind(
            source
                .try_get::<String, _>("version_label")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("source_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("artifact_ref")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("checksum_sha256")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<i64>, _>("size_bytes")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("invocation_kind")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("entrypoint")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("input_schema_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("output_schema_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("config_schema_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("default_config_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("security_profile_id")
                .map_err(map_sqlx)?,
        )
        .bind(source.try_get::<String, _>("status").map_err(map_sqlx)?)
        .bind(
            source
                .try_get::<Option<String>, _>("published_at_text")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("yanked_at_text")
                .map_err(map_sqlx)?,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        let bindings = sqlx::query(
            "SELECT capability_id, required FROM skills_artifact_capability
             WHERE artifact_id = $1 AND tenant_id = $2",
        )
        .bind(source_artifact_id)
        .bind(source_tenant)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        for binding in &bindings {
            sqlx::query(
                "INSERT INTO skills_artifact_capability
                 (id, tenant_id, artifact_id, capability_id, required)
                 VALUES ($1,$2,$3,$4,$5)",
            )
            .bind(next_id(id_generator)?)
            .bind(tenant)
            .bind(artifact_id)
            .bind(
                binding
                    .try_get::<i64, _>("capability_id")
                    .map_err(map_sqlx)?,
            )
            .bind(binding.try_get::<i16, _>("required").map_err(map_sqlx)?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
    }
    bump_catalog_read_revision(&mut tx, record.tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    get_skill_package(
        pool,
        record.tenant_id,
        record.organization_id,
        int64_to_uint64(package_id, "package_id")?,
    )
    .await
}

/// Publishes one organization-owned package into the verified tenant's shared
/// public-market bucket (`organization_id = 0`) as a new public clone
/// (`marketplace.public.publish`).
///
/// The source lookup binds the caller's exact `(tenant_id, organization_id)`
/// scope and locks the source row so a concurrent publish serializes. The
/// source must be active and own at least one published artifact (the same
/// rule an active package satisfies), and must not already have a public clone
/// marker; a tenant-global package/definition whose `package_key`, `code`, or
/// `skill_key` collides is a conflict instead of overwriting the existing
/// public row. One transaction writes the tenant-global clone (Active, Public,
/// unfeatured, sort weight 0, version 1, owned by the operator), copies all
/// non-yanked artifacts and their capability bindings verbatim, copies role
/// grants and sets `role_restricted`, and copies source category codes only
/// where the tenant-global public tier has an active matching category row
/// (organization-only categories are skipped). The definition publishes the
/// clone (`published`/`approved`/enabled) and the source row records the clone
/// id before the catalog revision bump commits.
pub async fn publish_public_skill_package(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    package_id: u64,
) -> SkillsResult<PublicMarketPublicationRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = uint64_to_int64(tenant_id, "tenant_id")?;
    let organization = uint64_to_int64(organization_id, "organization_id")?;
    let source_id = uint64_to_int64(package_id, "package_id")?;
    let source_row = sqlx::query(
        "SELECT p.package_key, p.code, p.status, p.public_market_public_id, s.skill_key
         FROM skills_package p
         JOIN skills_definition s
           ON s.package_id = p.id AND s.tenant_id = p.tenant_id
          AND s.organization_id = p.organization_id AND s.deleted_at IS NULL
         WHERE p.tenant_id = $1 AND p.organization_id = $2 AND p.id = $3
           AND p.deleted_at IS NULL
         LIMIT 1
         FOR UPDATE OF p",
    )
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?
    .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))?;
    let source_status = lifecycle(source_row.try_get("status").map_err(map_sqlx)?)?;
    if source_status != SkillLifecycleStatus::Active {
        return Err(SkillsServiceError::InvalidArgument(
            "only an active skill package can be published to the public market".to_string(),
        ));
    }
    let existing_public_id = int64_to_uint64(
        source_row
            .try_get("public_market_public_id")
            .map_err(map_sqlx)?,
        "public_market_public_id",
    )?;
    if existing_public_id != 0 {
        return Err(SkillsServiceError::Conflict(
            "skill package is already published to the public market".to_string(),
        ));
    }
    let package_key: String = source_row.try_get("package_key").map_err(map_sqlx)?;
    let code: String = source_row.try_get("code").map_err(map_sqlx)?;
    let skill_key: String = source_row.try_get("skill_key").map_err(map_sqlx)?;

    let source_rows = sqlx::query(
        "SELECT a.id, a.version_label, a.source_json, a.artifact_ref,
                a.checksum_sha256, a.size_bytes, a.invocation_kind, a.entrypoint,
                a.input_schema_json, a.output_schema_json, a.config_schema_json,
                a.default_config_json, a.security_profile_id, a.status,
                a.published_at::text AS published_at_text, a.yanked_at::text AS yanked_at_text
         FROM skills_artifact a
         JOIN skills_package p
           ON p.id = a.package_id AND p.tenant_id = a.tenant_id
         WHERE p.tenant_id = $1 AND p.organization_id = $2 AND p.id = $3
           AND p.deleted_at IS NULL
           AND a.status <> 'yanked'
         ORDER BY a.created_at ASC, a.id ASC",
    )
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let has_published = source_rows.iter().any(|row| {
        row.try_get::<String, _>("status")
            .map(|status| status == "published")
            .unwrap_or(false)
    });
    if source_rows.is_empty() || !has_published {
        return Err(SkillsServiceError::InvalidArgument(
            "an active package requires a published artifact".to_string(),
        ));
    }

    let skill_conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM skills_definition
             WHERE tenant_id = $1 AND organization_id = 0 AND skill_key = $2
               AND deleted_at IS NULL
         )",
    )
    .bind(tenant)
    .bind(&skill_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if skill_conflict {
        return Err(SkillsServiceError::Conflict(format!(
            "a public-market skill package already exists for this tenant: {skill_key}"
        )));
    }
    let package_conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM skills_package
             WHERE tenant_id = $1 AND organization_id = 0
               AND (package_key = $2 OR code = $3) AND deleted_at IS NULL
         )",
    )
    .bind(tenant)
    .bind(&package_key)
    .bind(&code)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if package_conflict {
        return Err(SkillsServiceError::Conflict(format!(
            "a public-market skill package already exists for this tenant: {package_key}"
        )));
    }

    let role_codes = sqlx::query_scalar::<_, String>(
        "SELECT role_code FROM skills_visibility_grant
         WHERE tenant_id = $1 AND resource_id = $2
         ORDER BY role_code ASC",
    )
    .bind(tenant)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let category_codes = sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT c.code
         FROM skills_category_binding b
         JOIN skills_definition s
           ON s.id = b.skill_id AND s.tenant_id = b.tenant_id
         JOIN skills_category c
           ON c.id = b.category_id AND c.tenant_id = b.tenant_id
         WHERE b.tenant_id = $1 AND s.organization_id = $2 AND s.package_id = $3
           AND s.deleted_at IS NULL AND c.deleted_at IS NULL
         ORDER BY c.code ASC",
    )
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    let public_package_id = next_id(id_generator)?;
    let skill_id = next_id(id_generator)?;
    let inserted = sqlx::query(
        "INSERT INTO skills_package (
             id, uuid, tenant_id, organization_id, owner_user_id, package_key, code,
             display_name, summary, description, cover_ref, screenshot_refs, tags_json,
             role_restricted, status, visibility, featured, sort_weight,
             icon_url, homepage_url, publisher_handle, publisher_name, publisher_verified,
             upstream_verified, serviceized, labels_json, upstream_created_at,
             upstream_updated_at, version,
             public_market_source_organization_id, public_market_source_package_id
         )
         SELECT $1, $2, p.tenant_id, 0, $3, p.package_key, p.code,
                p.display_name, p.summary, p.description, p.cover_ref, p.screenshot_refs,
                p.tags_json, $4, $5, $6, 0, 0,
                p.icon_url, p.homepage_url, p.publisher_handle, p.publisher_name,
                p.publisher_verified, p.upstream_verified, p.serviceized, p.labels_json,
                p.upstream_created_at, p.upstream_updated_at, 1, $7, $8
         FROM skills_package p
         WHERE p.tenant_id = $9 AND p.organization_id = $10 AND p.id = $11
           AND p.deleted_at IS NULL",
    )
    .bind(public_package_id)
    .bind(new_uuid())
    .bind(uint64_to_int64(operator_id, "operator_id")?)
    .bind(!role_codes.is_empty())
    .bind(SkillLifecycleStatus::Active.as_db_code())
    .bind(SkillVisibility::Public.as_db_code())
    .bind(organization)
    .bind(source_id)
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if inserted.rows_affected() != 1 {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {package_id}"
        )));
    }
    if !role_codes.is_empty() {
        sqlx::query(
            "INSERT INTO skills_visibility_grant (tenant_id, resource_id, role_code)
             SELECT g.tenant_id, $2, g.role_code
             FROM skills_visibility_grant g
             WHERE g.tenant_id = $1 AND g.resource_id = $3",
        )
        .bind(tenant)
        .bind(public_package_id)
        .bind(source_id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    sqlx::query(
        "INSERT INTO skills_definition (
             id, uuid, tenant_id, organization_id, skill_key, package_id,
             market_status, review_status, enabled, featured, version
         ) VALUES ($1, $2, $3, 0, $4, $5, 'published', 'approved', 1, 0, 1)",
    )
    .bind(skill_id)
    .bind(new_uuid())
    .bind(tenant)
    .bind(&skill_key)
    .bind(public_package_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for category_code in &category_codes {
        let public_category_id = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM skills_category
             WHERE code = $1 AND category_type = 'skill_market'
               AND tenant_id = $2 AND organization_id = 0
               AND status = 1 AND deleted_at IS NULL
             ORDER BY id ASC
             LIMIT 1",
        )
        .bind(category_code)
        .bind(tenant)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        if let Some(category_id) = public_category_id {
            sqlx::query(
                "INSERT INTO skills_category_binding (id, tenant_id, skill_id, category_id)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(next_id(id_generator)?)
            .bind(tenant)
            .bind(skill_id)
            .bind(category_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
    }
    for source in &source_rows {
        let source_artifact_id: i64 = source.try_get("id").map_err(map_sqlx)?;
        let artifact_id = next_id(id_generator)?;
        sqlx::query(
            "INSERT INTO skills_artifact (
                 id, uuid, tenant_id, package_id, version_label, source_json,
                 artifact_ref, checksum_sha256, size_bytes, invocation_kind, entrypoint,
                 input_schema_json, output_schema_json, config_schema_json,
                 default_config_json, security_profile_id, status, published_at, yanked_at
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                       $16, $17, CAST($18 AS timestamptz), CAST($19 AS timestamptz))",
        )
        .bind(artifact_id)
        .bind(new_uuid())
        .bind(tenant)
        .bind(public_package_id)
        .bind(
            source
                .try_get::<String, _>("version_label")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("source_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("artifact_ref")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("checksum_sha256")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<i64>, _>("size_bytes")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("invocation_kind")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("entrypoint")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("input_schema_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("output_schema_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("config_schema_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<String, _>("default_config_json")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("security_profile_id")
                .map_err(map_sqlx)?,
        )
        .bind(source.try_get::<String, _>("status").map_err(map_sqlx)?)
        .bind(
            source
                .try_get::<Option<String>, _>("published_at_text")
                .map_err(map_sqlx)?,
        )
        .bind(
            source
                .try_get::<Option<String>, _>("yanked_at_text")
                .map_err(map_sqlx)?,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        let bindings = sqlx::query(
            "SELECT capability_id, required FROM skills_artifact_capability
             WHERE artifact_id = $1 AND tenant_id = $2",
        )
        .bind(source_artifact_id)
        .bind(tenant)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        for binding in &bindings {
            sqlx::query(
                "INSERT INTO skills_artifact_capability
                 (id, tenant_id, artifact_id, capability_id, required)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(next_id(id_generator)?)
            .bind(tenant)
            .bind(artifact_id)
            .bind(
                binding
                    .try_get::<i64, _>("capability_id")
                    .map_err(map_sqlx)?,
            )
            .bind(binding.try_get::<i16, _>("required").map_err(map_sqlx)?)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
    }
    let updated = sqlx::query(
        "UPDATE skills_package
         SET public_market_public_id = $4, version = version + 1,
             updated_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $1 AND organization_id = $2 AND id = $3
           AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .bind(public_package_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if updated.rows_affected() != 1 {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {package_id}"
        )));
    }
    bump_catalog_read_revision(&mut tx, tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(PublicMarketPublicationRecord {
        source_id: package_id,
        source_key: package_key,
        public_id: int64_to_uint64(public_package_id, "package_id")?,
    })
}

/// Withdraws one organization package's public-market clone
/// (`marketplace.public.unpublish`).
///
/// The source lookup binds the caller's exact organization scope and locks the
/// source row. A source without a publication marker is `NotFound`. One
/// transaction hard-deletes the derived tenant-global clone's artifacts and
/// artifact capability bindings, category bindings, definition, visibility
/// grants and package row, every statement matching the exact tenant, the
/// public bucket (`organization_id = 0`), the recorded clone id and both
/// source markers; the source package itself is never deleted. It then clears
/// the source marker and bumps the catalog revision before committing.
pub async fn unpublish_public_skill_package(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
) -> SkillsResult<()> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = uint64_to_int64(tenant_id, "tenant_id")?;
    let organization = uint64_to_int64(organization_id, "organization_id")?;
    let source_id = uint64_to_int64(package_id, "package_id")?;
    let source_row = sqlx::query(
        "SELECT public_market_public_id
         FROM skills_package
         WHERE tenant_id = $1 AND organization_id = $2 AND id = $3
           AND deleted_at IS NULL
         FOR UPDATE",
    )
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?
    .ok_or_else(|| SkillsServiceError::NotFound(format!("skill package {package_id}")))?;
    let public_id: i64 = source_row
        .try_get("public_market_public_id")
        .map_err(map_sqlx)?;
    if public_id <= 0 {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {package_id} is not published to the public market"
        )));
    }
    sqlx::query(
        "DELETE FROM skills_artifact_capability ac
         USING skills_artifact a, skills_package p
         WHERE ac.tenant_id = $1 AND ac.artifact_id = a.id
           AND a.tenant_id = $1 AND a.package_id = p.id
           AND p.tenant_id = $1 AND p.organization_id = 0 AND p.id = $2
           AND p.public_market_source_organization_id = $3
           AND p.public_market_source_package_id = $4",
    )
    .bind(tenant)
    .bind(public_id)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM skills_artifact a
         USING skills_package p
         WHERE a.tenant_id = $1 AND a.package_id = p.id
           AND p.tenant_id = $1 AND p.organization_id = 0 AND p.id = $2
           AND p.public_market_source_organization_id = $3
           AND p.public_market_source_package_id = $4",
    )
    .bind(tenant)
    .bind(public_id)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM skills_category_binding b
         USING skills_definition s, skills_package p
         WHERE b.tenant_id = $1 AND b.skill_id = s.id
           AND s.tenant_id = $1 AND s.organization_id = 0 AND s.package_id = p.id
           AND p.tenant_id = $1 AND p.organization_id = 0 AND p.id = $2
           AND p.public_market_source_organization_id = $3
           AND p.public_market_source_package_id = $4",
    )
    .bind(tenant)
    .bind(public_id)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM skills_definition s
         USING skills_package p
         WHERE s.tenant_id = $1 AND s.organization_id = 0 AND s.package_id = p.id
           AND p.tenant_id = $1 AND p.organization_id = 0 AND p.id = $2
           AND p.public_market_source_organization_id = $3
           AND p.public_market_source_package_id = $4",
    )
    .bind(tenant)
    .bind(public_id)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM skills_visibility_grant g
         USING skills_package p
         WHERE g.tenant_id = $1 AND g.resource_id = p.id
           AND p.tenant_id = $1 AND p.organization_id = 0 AND p.id = $2
           AND p.public_market_source_organization_id = $3
           AND p.public_market_source_package_id = $4",
    )
    .bind(tenant)
    .bind(public_id)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let deleted = sqlx::query(
        "DELETE FROM skills_package p
         WHERE p.tenant_id = $1 AND p.organization_id = 0 AND p.id = $2
           AND p.public_market_source_organization_id = $3
           AND p.public_market_source_package_id = $4
           AND p.deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(public_id)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if deleted.rows_affected() != 1 {
        return Err(SkillsServiceError::Conflict(
            "public-market publication clone is missing or does not match its source".to_string(),
        ));
    }
    let cleared = sqlx::query(
        "UPDATE skills_package
         SET public_market_public_id = 0, version = version + 1,
             updated_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $1 AND organization_id = $2 AND id = $3
           AND deleted_at IS NULL",
    )
    .bind(tenant)
    .bind(organization)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if cleared.rows_affected() != 1 {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {package_id}"
        )));
    }
    bump_catalog_read_revision(&mut tx, tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)
}

/// Active public-market publications of one exact source organization scope
/// (`marketplace.public.publications`). Only live source rows carrying a
/// non-zero `public_market_public_id` are returned; the read never widens to
/// another organization or the tenant-global bucket.
pub async fn list_public_skill_publications(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> SkillsResult<Vec<PublicMarketPublicationRecord>> {
    let rows = sqlx::query(
        "SELECT p.id AS source_id, p.package_key AS source_key,
                p.public_market_public_id AS public_id
         FROM skills_package p
         WHERE p.tenant_id = $1 AND p.organization_id = $2
           AND p.deleted_at IS NULL AND p.public_market_public_id <> 0
         ORDER BY p.package_key ASC, p.id ASC",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;
    rows.iter()
        .map(|row| {
            Ok(PublicMarketPublicationRecord {
                source_id: int64_to_uint64(
                    row.try_get("source_id").map_err(map_sqlx)?,
                    "source_id",
                )?,
                source_key: row.try_get("source_key").map_err(map_sqlx)?,
                public_id: int64_to_uint64(
                    row.try_get("public_id").map_err(map_sqlx)?,
                    "public_id",
                )?,
            })
        })
        .collect()
}

pub async fn update_skill_package(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    record: SkillPackageRecord,
) -> SkillsResult<SkillPackageRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tags_json = string_list_to_json(&record.tags, "tags")?;
    let screenshot_refs_json = string_list_to_json(&record.screenshot_refs, "screenshot_refs")?;
    let updated = sqlx::query(
        "UPDATE skills_package SET display_name=$4, summary=$5, description=$6,
                cover_ref=$7, screenshot_refs=$8::jsonb, tags_json=$9, role_restricted=$10,
                status=$11, visibility=$12, featured=$13, sort_weight=$14,
                version=version+1, updated_at=CURRENT_TIMESTAMP
         WHERE id=$1 AND tenant_id=$2 AND version=$3 AND organization_id=$15
           AND deleted_at IS NULL",
    )
    .bind(uint64_to_int64(record.id, "id")?)
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(record.version, "version")?)
    .bind(&record.display_name)
    .bind(&record.summary)
    .bind(&record.description)
    .bind(&record.cover_ref)
    .bind(screenshot_refs_json)
    .bind(tags_json)
    .bind(!record.allowed_role_codes.is_empty())
    .bind(record.status.as_db_code())
    .bind(record.visibility.as_db_code())
    .bind(i16::from(record.featured))
    .bind(record.sort_weight)
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if updated.rows_affected() != 1 {
        return Err(SkillsServiceError::Conflict(
            "skill package version changed".to_string(),
        ));
    }
    replace_visibility_grants(
        &mut tx,
        record.tenant_id,
        record.organization_id,
        record.id,
        &record.allowed_role_codes,
    )
    .await?;
    let skill_id = sqlx::query_scalar::<_, i64>(
        "UPDATE skills_definition SET market_status=$3, review_status=$4, enabled=$5, featured=$6,
                version=version+1, updated_at=CURRENT_TIMESTAMP
         WHERE package_id=$1 AND tenant_id=$2 AND organization_id=$7
           AND deleted_at IS NULL RETURNING id",
    )
    .bind(uint64_to_int64(record.id, "id")?)
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(package_market_status(record.status))
    .bind(package_review_status(record.status))
    .bind(i16::from(record.status == SkillLifecycleStatus::Active))
    .bind(i16::from(record.featured))
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    replace_category_bindings(
        &mut tx,
        id_generator,
        record.tenant_id,
        record.organization_id,
        skill_id,
        &record.categories,
    )
    .await?;
    bump_catalog_read_revision(&mut tx, record.tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    get_skill_package(pool, record.tenant_id, record.organization_id, record.id).await
}

/// Tenant-wide bulk package status flip in one transaction: the package
/// rows at the source status move to the target, every moved definition
/// resyncs its market/review projection exactly like a single update, and
/// one catalog revision bump invalidates the card view for the tenant.
/// Enabling additionally requires every moved package to own a published
/// artifact; the check runs inside the transaction so a bulk enable can
/// never publish an uninstallable row.
pub async fn set_skill_packages_status(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    source_status: SkillLifecycleStatus,
    target_status: SkillLifecycleStatus,
) -> SkillsResult<u64> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    if target_status == SkillLifecycleStatus::Active {
        let blocked = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(
                 SELECT 1 FROM skills_package p
                 WHERE p.tenant_id = $1 AND p.deleted_at IS NULL AND p.status = $2
                   AND p.organization_id = $3
                   AND NOT EXISTS (
                       SELECT 1 FROM skills_artifact a
                       WHERE a.tenant_id = p.tenant_id AND a.package_id = p.id
                         AND a.status = 'published'
                   )
             )",
        )
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(source_status.as_db_code())
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        if blocked {
            return Err(SkillsServiceError::InvalidArgument(
                "bulk enable requires every disabled package to own a published artifact"
                    .to_string(),
            ));
        }
    }
    let updated = sqlx::query(
        "UPDATE skills_package
         SET status = $3, version = version + 1, updated_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $1 AND deleted_at IS NULL AND status = $2
           AND organization_id = $4",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(source_status.as_db_code())
    .bind(target_status.as_db_code())
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let moved = updated.rows_affected();
    sqlx::query(
        "UPDATE skills_definition
         SET market_status = $3, review_status = $4, enabled = $5,
             version = version + 1, updated_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $1 AND deleted_at IS NULL
           AND package_id IN (
               SELECT id FROM skills_package
               WHERE tenant_id = $1 AND organization_id = $6
                 AND status = $2 AND deleted_at IS NULL
           )",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(target_status.as_db_code())
    .bind(package_market_status(target_status))
    .bind(package_review_status(target_status))
    .bind(i16::from(target_status == SkillLifecycleStatus::Active))
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    bump_catalog_read_revision(&mut tx, tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(moved)
}

/// Tenant-wide bulk category status flip in one statement, scoped to the
/// caller's own tenant rows. The catalog revision bump shares the flip
/// because category visibility gates the card projection's category codes.
pub async fn set_skill_categories_status(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_type: Option<&str>,
    source_status: i16,
    target_status: i16,
) -> SkillsResult<u64> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let updated = sqlx::query(
        "UPDATE skills_category
         SET status = $4, version = version + 1, updated_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $1 AND deleted_at IS NULL AND status = $2
           AND organization_id = $5
           AND ($3::text IS NULL OR category_type = $3)",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(source_status)
    .bind(category_type)
    .bind(target_status)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    bump_catalog_read_revision(&mut tx, tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(updated.rows_affected())
}

/// True when the package owns at least one published artifact.
pub async fn has_published_artifact(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
) -> SkillsResult<bool> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM skills_artifact a
             JOIN skills_package p ON p.id = a.package_id AND p.tenant_id = a.tenant_id
             WHERE a.tenant_id = $1 AND a.package_id = $2
               AND p.organization_id = $3
               AND a.status = 'published'
         )",
    )
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(package_id, "package_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .fetch_one(pool)
    .await
    .map_err(map_sqlx)
}

async fn replace_category_bindings(
    tx: &mut Transaction<'_, Postgres>,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    skill_id: i64,
    category_codes: &[String],
) -> SkillsResult<()> {
    sqlx::query("DELETE FROM skills_category_binding WHERE skill_id=$1 AND tenant_id=$2")
        .bind(skill_id)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    for code in category_codes {
        let category_id = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM skills_category
             WHERE code=$1 AND category_type='skill_market'
               AND tenant_id=$2 AND organization_id=$3
               AND status=1 AND deleted_at IS NULL
             ORDER BY id ASC
             LIMIT 1",
        )
        .bind(code)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx)?
        .ok_or_else(|| SkillsServiceError::InvalidArgument(format!("unknown category: {code}")))?;
        sqlx::query(
            "INSERT INTO skills_category_binding (id, tenant_id, skill_id, category_id)
             VALUES ($1,$2,$3,$4)",
        )
        .bind(next_id(id_generator)?)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(skill_id)
        .bind(category_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    }
    Ok(())
}

async fn ensure_package(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: u64,
    package_id: u64,
) -> SkillsResult<()> {
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM skills_package
         WHERE id=$1 AND tenant_id=$2 AND deleted_at IS NULL)",
    )
    .bind(uint64_to_int64(package_id, "package_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx)?;
    if !exists {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {package_id}"
        )));
    }
    Ok(())
}

fn artifact_source_columns(
    source: &SkillArtifactSource,
) -> (Option<String>, Option<String>, Option<i64>) {
    // Legacy columns mirror the archive-backed source fields so operational
    // queries (and the 0013 integrity constraints) can see checksum/size
    // without parsing source_json. Directory and Git sources carry no
    // checksum, so their columns stay NULL exactly as seeded rows do.
    match source {
        SkillArtifactSource::Upload {
            storage_key,
            checksum_sha256,
            size_bytes,
        } => (
            Some(storage_key.clone()),
            Some(checksum_sha256.clone()),
            i64::try_from(*size_bytes).ok(),
        ),
        SkillArtifactSource::DriveFile {
            drive_uri: _,
            checksum_sha256,
            size_bytes,
        } => (
            None,
            Some(checksum_sha256.clone()),
            size_bytes.and_then(|size| i64::try_from(size).ok()),
        ),
        SkillArtifactSource::DriveDirectory { drive_uri: _ } | SkillArtifactSource::Git { .. } => {
            (None, None, None)
        }
    }
}

async fn insert_artifact(
    tx: &mut Transaction<'_, Postgres>,
    id_generator: &SnowflakeIdGenerator,
    organization_id: u64,
    artifact: SkillArtifactRecord,
) -> SkillsResult<i64> {
    let artifact_id = next_id(id_generator)?;
    let source_json = serde_json::to_string(&artifact.source).map_err(|error| {
        SkillsServiceError::Repository(format!("encode artifact source json failed: {error}"))
    })?;
    let input_schema_json = json_value_to_text(&artifact.input_schema, "input_schema")?;
    let output_schema_json = json_value_to_text(&artifact.output_schema, "output_schema")?;
    let config_schema_json = json_value_to_text(&artifact.config_schema, "config_schema")?;
    let default_config_json = json_value_to_text(&artifact.default_config, "default_config")?;
    let (artifact_ref, checksum_sha256, size_bytes) = artifact_source_columns(&artifact.source);
    sqlx::query(
        "INSERT INTO skills_artifact (
             id, uuid, tenant_id, package_id, version_label, source_json,
             invocation_kind, entrypoint, input_schema_json, output_schema_json,
             config_schema_json, default_config_json, security_profile_id, status, published_at,
             artifact_ref, checksum_sha256, size_bytes
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,
                   CASE WHEN $14='published' THEN CURRENT_TIMESTAMP ELSE NULL END,
                   $15,$16,$17)",
    )
    .bind(artifact_id)
    .bind(new_uuid())
    .bind(uint64_to_int64(artifact.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(artifact.package_id, "package_id")?)
    .bind(&artifact.version_label)
    .bind(source_json)
    .bind(artifact.invocation_kind.as_str())
    .bind(&artifact.entrypoint)
    .bind(input_schema_json)
    .bind(output_schema_json)
    .bind(config_schema_json)
    .bind(default_config_json)
    .bind(&artifact.security_profile_id)
    .bind(artifact.status.as_str())
    .bind(artifact_ref)
    .bind(checksum_sha256)
    .bind(size_bytes)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx)?;
    for key in artifact.capability_keys {
        let capability_id = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM skills_capability
             WHERE capability_key=$1 AND status=1 AND deleted_at IS NULL
               AND ((tenant_id=$2 AND organization_id=$3)
                    OR (tenant_id=$2 AND organization_id=0)
                    OR (tenant_id=0 AND organization_id=0))
             ORDER BY CASE
                 WHEN tenant_id=$2 AND organization_id=$3 THEN 0
                 WHEN tenant_id=$2 AND organization_id=0 THEN 1
                 ELSE 2
             END, id ASC
             LIMIT 1",
        )
        .bind(&key)
        .bind(uint64_to_int64(artifact.tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx)?
        .ok_or_else(|| SkillsServiceError::InvalidArgument(format!("unknown capability: {key}")))?;
        sqlx::query(
            "INSERT INTO skills_artifact_capability
             (id, tenant_id, artifact_id, capability_id, required) VALUES ($1,$2,$3,$4,1)",
        )
        .bind(next_id(id_generator)?)
        .bind(uint64_to_int64(artifact.tenant_id, "tenant_id")?)
        .bind(artifact_id)
        .bind(capability_id)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    }
    Ok(artifact_id)
}

pub async fn delete_skill_package(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    package_id: u64,
) -> SkillsResult<()> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let result = sqlx::query(
        "UPDATE skills_package SET status=4, version=version+1,
                deleted_at=CURRENT_TIMESTAMP, updated_at=CURRENT_TIMESTAMP
         WHERE id=$1 AND tenant_id=$2 AND organization_id=$3 AND deleted_at IS NULL",
    )
    .bind(uint64_to_int64(package_id, "package_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if result.rows_affected() != 1 {
        return Err(SkillsServiceError::NotFound(format!(
            "skill package {package_id}"
        )));
    }
    sqlx::query(
        "UPDATE skills_definition SET market_status='removed', enabled=0, version=version+1,
                deleted_at=CURRENT_TIMESTAMP, updated_at=CURRENT_TIMESTAMP
         WHERE package_id=$1 AND tenant_id=$2 AND organization_id=$3
           AND deleted_at IS NULL",
    )
    .bind(uint64_to_int64(package_id, "package_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(organization_id, "organization_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "UPDATE skills_installation SET install_status='removed', enabled=0,
                version=version+1, deleted_at=CURRENT_TIMESTAMP, updated_at=CURRENT_TIMESTAMP
         WHERE package_id=$1 AND tenant_id=$2 AND deleted_at IS NULL",
    )
    .bind(uint64_to_int64(package_id, "package_id")?)
    .bind(uint64_to_int64(tenant_id, "tenant_id")?)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    bump_catalog_read_revision(&mut tx, tenant_id, true).await?;
    tx.commit().await.map_err(map_sqlx)
}

pub async fn install_skill(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    record: SkillInstallationRecord,
) -> SkillsResult<SkillInstallationRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let config_json = json_value_to_text(&record.config, "config")?;
    let skill_id = sqlx::query_scalar::<_, i64>(
        "SELECT s.id FROM skills_definition s
         JOIN skills_package p ON p.id=s.package_id AND p.deleted_at IS NULL
         JOIN skills_artifact a ON a.package_id=p.id AND a.tenant_id=p.tenant_id
         WHERE p.id=$1 AND p.tenant_id=$2 AND p.status=1
           AND a.id=$3 AND a.status='published'
           AND s.enabled=1 AND s.market_status='published' AND s.review_status='approved'
           AND p.organization_id=$4
           AND (p.visibility IN (1, 2, 3)
                OR (p.visibility=0 AND p.owner_user_id=$5))
           AND s.organization_id=$4 AND s.deleted_at IS NULL LIMIT 1 FOR SHARE OF p, a",
    )
    .bind(uint64_to_int64(record.package_id, "package_id")?)
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(record.artifact_id, "artifact_id")?)
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .bind(uint64_to_int64(
        record.installed_by_user_id,
        "installed_by_user_id",
    )?)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?
    .ok_or_else(|| {
        SkillsServiceError::InvalidArgument("artifact is not installable".to_string())
    })?;
    let candidate_id = next_id(id_generator)?;
    let insert_result = sqlx::query(
        "INSERT INTO skills_installation (
             id, uuid, tenant_id, organization_id, subject_kind, subject_id,
             package_id, artifact_id, installed_by_user_id, install_status, enabled,
             config_json, version
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'installed',1,$10,1)
         ON CONFLICT (tenant_id, organization_id, subject_kind, subject_id, package_id)
         WHERE deleted_at IS NULL DO NOTHING",
    )
    .bind(candidate_id)
    .bind(new_uuid())
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .bind(record.subject_kind.as_str())
    .bind(uint64_to_int64(record.subject_id, "subject_id")?)
    .bind(uint64_to_int64(record.package_id, "package_id")?)
    .bind(uint64_to_int64(record.artifact_id, "artifact_id")?)
    .bind(uint64_to_int64(
        record.installed_by_user_id,
        "installed_by_user_id",
    )?)
    .bind(&config_json)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let installation_id = if insert_result.rows_affected() == 1 {
        let count_result = sqlx::query(
            "UPDATE skills_definition SET install_count=install_count+1
             WHERE id=$1 AND enabled=1 AND market_status='published'
               AND review_status='approved' AND deleted_at IS NULL",
        )
        .bind(skill_id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        if count_result.rows_affected() != 1 {
            return Err(SkillsServiceError::Repository(
                "installed skill aggregate disappeared during the transaction".to_string(),
            ));
        }
        bump_catalog_read_revision(&mut tx, record.tenant_id, false).await?;
        candidate_id
    } else {
        sqlx::query_scalar::<_, i64>(
            "UPDATE skills_installation SET artifact_id=$6, installed_by_user_id=$7,
                    install_status='installed', enabled=1, config_json=$8, version=version+1,
                    updated_at=CURRENT_TIMESTAMP
             WHERE tenant_id=$1 AND organization_id=$2 AND subject_kind=$3 AND subject_id=$4
               AND package_id=$5 AND deleted_at IS NULL
               AND EXISTS (
                   SELECT 1 FROM skills_definition s
                   WHERE s.id=$9 AND s.enabled=1 AND s.market_status='published'
                     AND s.review_status='approved' AND s.deleted_at IS NULL
               )
             RETURNING id",
        )
        .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(record.organization_id, "organization_id")?)
        .bind(record.subject_kind.as_str())
        .bind(uint64_to_int64(record.subject_id, "subject_id")?)
        .bind(uint64_to_int64(record.package_id, "package_id")?)
        .bind(uint64_to_int64(record.artifact_id, "artifact_id")?)
        .bind(uint64_to_int64(
            record.installed_by_user_id,
            "installed_by_user_id",
        )?)
        .bind(&config_json)
        .bind(skill_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_sqlx)?
        .ok_or_else(|| {
            SkillsServiceError::Conflict(
                "skill installation changed during concurrent installation".to_string(),
            )
        })?
    };
    tx.commit().await.map_err(map_sqlx)?;
    get_installation(pool, int64_to_uint64(installation_id, "installation_id")?).await
}

async fn get_installation(
    pool: &PgPool,
    installation_id: u64,
) -> SkillsResult<SkillInstallationRecord> {
    let sql = format!("{INSTALLATION_SELECT} WHERE i.id=$1 AND i.deleted_at IS NULL LIMIT 1");
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(installation_id, "installation_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_installation)
        .transpose()?
        .ok_or_else(|| {
            SkillsServiceError::NotFound(format!("skill installation {installation_id}"))
        })
}

pub async fn get_scoped_installation(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    subject_kind: &str,
    subject_id: u64,
    installation_id: u64,
) -> SkillsResult<SkillInstallationRecord> {
    let sql = format!(
        "{INSTALLATION_SELECT}
         WHERE i.id=$1 AND i.tenant_id=$2 AND i.organization_id=$3
           AND i.subject_kind=$4 AND i.subject_id=$5 AND i.deleted_at IS NULL LIMIT 1"
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(installation_id, "installation_id")?)
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(subject_kind)
        .bind(uint64_to_int64(subject_id, "subject_id")?)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_installation)
        .transpose()?
        .ok_or_else(|| {
            SkillsServiceError::NotFound(format!("skill installation {installation_id}"))
        })
}

pub async fn update_installation(
    pool: &PgPool,
    record: SkillInstallationRecord,
) -> SkillsResult<SkillInstallationRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let config_json = json_value_to_text(&record.config, "config")?;
    let updated = sqlx::query_scalar::<_, i64>(
        "UPDATE skills_installation i
         SET artifact_id=$7, install_status=$8, enabled=$9, config_json=$10,
             version=version+1, updated_at=CURRENT_TIMESTAMP,
             deleted_at=CASE WHEN $8='removed' THEN CURRENT_TIMESTAMP ELSE NULL END
         WHERE i.id=$1 AND i.tenant_id=$2 AND i.organization_id=$3
           AND i.subject_kind=$4 AND i.subject_id=$5 AND i.package_id=$6
           AND i.version=$11 AND i.deleted_at IS NULL
           AND ($8='removed' OR EXISTS (
               SELECT 1 FROM skills_definition s
               JOIN skills_package p ON p.id=s.package_id AND p.tenant_id=s.tenant_id
               JOIN skills_artifact a ON a.id=$7 AND a.package_id=p.id AND a.tenant_id=p.tenant_id
               WHERE s.package_id=i.package_id AND s.tenant_id=i.tenant_id
                 AND p.status=1 AND a.status='published'
                 AND s.enabled=1 AND s.market_status='published' AND s.review_status='approved'
           ))
         RETURNING i.id",
    )
    .bind(uint64_to_int64(record.id, "installation_id")?)
    .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
    .bind(uint64_to_int64(record.organization_id, "organization_id")?)
    .bind(record.subject_kind.as_str())
    .bind(uint64_to_int64(record.subject_id, "subject_id")?)
    .bind(uint64_to_int64(record.package_id, "package_id")?)
    .bind(uint64_to_int64(record.artifact_id, "artifact_id")?)
    .bind(record.install_status.as_str())
    .bind(i16::from(record.enabled))
    .bind(config_json)
    .bind(uint64_to_int64(record.version, "version")?)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let installation_id = match updated {
        Some(id) => int64_to_uint64(id, "installation_id")?,
        None => {
            let current_sql = format!(
                "{INSTALLATION_SELECT}
                 WHERE i.id=$1 AND i.tenant_id=$2 AND i.organization_id=$3
                   AND i.subject_kind=$4 AND i.subject_id=$5 AND i.deleted_at IS NULL
                 LIMIT 1 FOR UPDATE OF i"
            );
            let current_row = sqlx::query(sqlx::AssertSqlSafe(current_sql.as_str()))
                .bind(uint64_to_int64(record.id, "installation_id")?)
                .bind(uint64_to_int64(record.tenant_id, "tenant_id")?)
                .bind(uint64_to_int64(record.organization_id, "organization_id")?)
                .bind(record.subject_kind.as_str())
                .bind(uint64_to_int64(record.subject_id, "subject_id")?)
                .fetch_optional(&mut *tx)
                .await
                .map_err(map_sqlx)?;
            let current = current_row
                .as_ref()
                .map(row_to_installation)
                .transpose()?
                .ok_or_else(|| {
                    SkillsServiceError::NotFound(format!("skill installation {}", record.id))
                })?;
            if current.version != record.version {
                return Err(SkillsServiceError::Conflict(
                    "skill installation version changed".to_string(),
                ));
            }
            return Err(SkillsServiceError::InvalidArgument(
                "artifact is not installable".to_string(),
            ));
        }
    };
    let response_sql = format!("{INSTALLATION_SELECT} WHERE i.id=$1 LIMIT 1");
    let response_row = sqlx::query(sqlx::AssertSqlSafe(response_sql.as_str()))
        .bind(uint64_to_int64(installation_id, "installation_id")?)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    let response = row_to_installation(&response_row)?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(response)
}

/// Paged installation listing for one subject over `INSTALLATION_SELECT`.
fn installations_page_sql() -> String {
    format!(
        "SELECT installation_rows.*, COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}
         FROM ({INSTALLATION_SELECT}
               WHERE i.tenant_id=$1 AND i.organization_id=$2
                 AND i.subject_kind=$3 AND i.subject_id=$4 AND i.deleted_at IS NULL
         ) installation_rows
         ORDER BY updated_at DESC, id DESC LIMIT $5 OFFSET $6"
    )
}

pub async fn list_installations_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    subject_kind_value: &str,
    subject_id: u64,
    params: OffsetListPageParams,
) -> SkillsResult<(Vec<SkillInstallationRecord>, i64)> {
    let sql = installations_page_sql();
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(uint64_to_int64(tenant_id, "tenant_id")?)
        .bind(uint64_to_int64(organization_id, "organization_id")?)
        .bind(subject_kind_value)
        .bind(uint64_to_int64(subject_id, "subject_id")?)
        .bind(params.page_size)
        .bind(params.offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_installation)?;
    if needs_first_page_refetch(items.len(), params.offset) {
        let first_page_row = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(uint64_to_int64(tenant_id, "tenant_id")?)
            .bind(uint64_to_int64(organization_id, "organization_id")?)
            .bind(subject_kind_value)
            .bind(uint64_to_int64(subject_id, "subject_id")?)
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?;
        total = first_page_row.as_ref().map(row_total).unwrap_or(0);
    }
    Ok((items, total))
}

fn package_market_status(status: SkillLifecycleStatus) -> &'static str {
    match status {
        SkillLifecycleStatus::Draft => "draft",
        SkillLifecycleStatus::Active => "published",
        SkillLifecycleStatus::Disabled => "disabled",
        SkillLifecycleStatus::Archived => "archived",
        SkillLifecycleStatus::Deleted => "removed",
    }
}

fn package_review_status(status: SkillLifecycleStatus) -> &'static str {
    if status == SkillLifecycleStatus::Active {
        "approved"
    } else {
        "pending"
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;

    /// Every paged listing has to select the window total that the in-range path
    /// reads and the past-the-end fallback re-reads, and has to keep its page
    /// window as the statement's last two placeholders so the fallback can swap
    /// in `LIMIT 1 OFFSET 0` without touching any other bind.
    #[test]
    fn paged_listings_select_the_window_total() {
        let statements = [
            skill_packages_page_sql(),
            owned_skill_packages_page_sql(),
            marketplace_skill_packages_page_sql(false),
            marketplace_skill_packages_page_sql(true),
            categories_page_sql(),
            capabilities_page_sql(),
            artifacts_page_sql(),
            installable_artifacts_page_sql(),
            installations_page_sql(),
        ];
        let total_column = format!("COUNT(*) OVER() AS {LIST_TOTAL_SQL_COLUMN}");
        for sql in statements {
            assert_eq!(
                sql.matches(total_column.as_str()).count(),
                1,
                "paged listing must select exactly one window total: {sql}"
            );
            assert!(
                sql.contains("LIMIT $"),
                "paged listing must keep a parameterized page size: {sql}"
            );
            let offset_placeholder = sql.trim_end().rsplit("OFFSET $").next().unwrap_or_default();
            assert!(
                offset_placeholder.parse::<i64>().is_ok(),
                "paged listing must end with its offset placeholder: {sql}"
            );
        }
    }

    /// The package summary is one aggregate over the complete filtered row
    /// set: it reuses the listing's joins and predicates, binds the resolved
    /// tenant and organization exactly, and never carries a pagination window.
    #[test]
    fn package_summary_aggregates_the_listing_row_set_without_pagination() {
        let sql = skill_packages_summary_sql();
        assert!(sql.starts_with("SELECT COUNT(*) AS total"), "{sql}");
        assert!(
            sql.contains("COUNT(*) FILTER (WHERE p.status = 1) AS active"),
            "{sql}"
        );
        assert!(
            sql.contains("COUNT(*) FILTER (WHERE p.status = 2) AS disabled"),
            "{sql}"
        );
        assert!(
            sql.contains("COUNT(*) FILTER (WHERE p.featured = 1) AS featured"),
            "{sql}"
        );
        assert!(
            sql.contains("FROM skills_package p\n         JOIN skills_definition s ON s.package_id = p.id\n           AND s.organization_id = p.organization_id AND s.deleted_at IS NULL"),
            "{sql}"
        );
        assert!(sql.contains("p.tenant_id = $1"), "{sql}");
        assert!(sql.contains("p.organization_id = $6"), "{sql}");
        assert!(
            !sql.contains("p.organization_id IN") && !sql.contains("p.organization_id = 0"),
            "summary must use the exact resolved organization, never a widened fallback: {sql}"
        );
        assert!(sql.contains("p.deleted_at IS NULL"), "{sql}");
        assert!(sql.contains("p.status <> 4"), "{sql}");
        assert!(sql.contains("$2::text = '%'"), "{sql}");
        assert!(sql.contains("filter_category"), "{sql}");
        assert!(sql.contains("filter_binding.skill_id = s.id"), "{sql}");
        assert!(
            sql.contains("preview_grant.role_code = ANY($4::text[])"),
            "{sql}"
        );
        assert!(
            sql.contains("$5::smallint IS NULL OR p.status = $5"),
            "{sql}"
        );
        assert!(!sql.contains("LIMIT"), "summary has no page window: {sql}");
        assert!(!sql.contains("OFFSET"), "summary has no page window: {sql}");

        let list = skill_packages_page_sql();
        for shared_predicate in [
            "JOIN skills_definition s ON s.package_id = p.id",
            "AND s.organization_id = p.organization_id AND s.deleted_at IS NULL",
            "p.deleted_at IS NULL AND p.status <> 4",
            "filter_category",
            "preview_grant.role_code = ANY",
        ] {
            assert!(
                list.contains(shared_predicate) && sql.contains(shared_predicate),
                "summary and list must share the predicate `{shared_predicate}`"
            );
        }
    }

    /// Unconfigured admin listings default to the newest rows first. The
    /// marketplace package listing keeps its curator flags ahead of the
    /// newest-created fallback, and the curated category/shelf surfaces keep
    /// their configured order ahead of the same deterministic tie-break.
    #[test]
    fn default_listings_order_newest_first() {
        let packages = skill_packages_page_sql();
        assert!(
            packages.ends_with("ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4"),
            "admin package inventory must default to newest-created: {packages}"
        );
        assert!(
            !packages.contains("ORDER BY featured"),
            "admin package inventory must not use marketplace curation order: {packages}"
        );

        for marketplace in [
            marketplace_skill_packages_page_sql(false),
            marketplace_skill_packages_page_sql(true),
        ] {
            assert!(
                marketplace.ends_with(
                    "ORDER BY featured DESC, sort_weight DESC, created_at DESC, id DESC LIMIT $5 OFFSET $6"
                ),
                "marketplace package listing must keep curation before newest-created: {marketplace}"
            );
        }

        for skills in [skills_page_sql(false), skills_page_sql(true)] {
            assert!(
                skills.contains(
                    "ORDER BY s.featured DESC, s.created_at DESC, s.id DESC LIMIT $5 OFFSET $6"
                ),
                "marketplace skill directory must keep featured before newest-created: {skills}"
            );
        }

        let categories = categories_page_sql();
        assert!(
            categories
                .ends_with("ORDER BY sort_weight ASC, created_at DESC, id DESC LIMIT $4 OFFSET $5"),
            "category listing must keep sort_weight before newest-created: {categories}"
        );

        let capabilities = capabilities_page_sql();
        assert!(
            capabilities.ends_with("ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4"),
            "capability listing must default to newest-created: {capabilities}"
        );

        let artifacts = artifacts_page_sql();
        assert!(
            artifacts.ends_with("ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4"),
            "package artifact listing must keep newest-created order: {artifacts}"
        );
    }

    /// The hub listing is the one paged statement that must not select a window
    /// total: `COUNT(*) OVER()` above `LIMIT` makes the package join run for
    /// every catalog row, so the total moved to the tenant read-model state and
    /// this statement has to page the seek index directly.
    #[test]
    fn skills_page_pages_the_catalog_without_a_window_total() {
        for role_restriction_enabled in [false, true] {
            let sql = skills_page_sql(role_restriction_enabled);
            assert!(
                !sql.contains("COUNT(*)"),
                "hub listing must not count rows in the page statement: {sql}"
            );
            assert!(
                !sql.contains("FROM ("),
                "hub listing must not wrap the catalog in a derived table: {sql}"
            );
            assert!(
                sql.contains(
                    "ORDER BY s.featured DESC, s.created_at DESC, s.id DESC LIMIT $5 OFFSET $6"
                ),
                "hub listing must order by the seek index and page directly: {sql}"
            );
            assert!(sql.contains("s.tenant_id = $1"), "{sql}");
            assert!(sql.contains("$4::text = '%'"), "{sql}");
            assert!(sql.contains("filter_category"), "{sql}");
            assert_eq!(
                sql.contains("visibility_grant.role_code = ANY($8::text[])"),
                role_restriction_enabled,
                "role predicate follows the policy switch: {sql}"
            );
        }
    }

    /// The fallback total has to count the exact same rows the page statement
    /// selects, or an absent state row would silently change page info.
    #[test]
    fn skills_total_reuses_the_page_predicate() {
        for role_restriction_enabled in [false, true] {
            let total = skills_total_sql(role_restriction_enabled);
            assert!(total.starts_with("SELECT COUNT(*)"), "{total}");
            assert!(total.contains("s.tenant_id = $1"), "{total}");
            assert!(total.contains("s.market_status = 'published'"), "{total}");
            assert!(total.contains("$4::text = '%'"), "{total}");
            assert!(total.contains("filter_category"), "{total}");
            assert_eq!(
                total.contains("visibility_grant.role_code = ANY($6::text[])"),
                role_restriction_enabled,
                "role predicate follows the policy switch: {total}"
            );
        }
    }

    /// `item_count` is the unfiltered tenant catalog size, so a request that
    /// narrows the result set must not read it: doing so would publish a total
    /// for a different set than the returned page. Blank keywords fold to `'%'`
    /// and therefore remain unfiltered.
    #[test]
    fn catalog_state_count_applies_only_to_unfiltered_requests() {
        use sdkwork_utils_rust::data_visibility::{VisibilityPolicy, VisibilityViewer};

        let all_data = CatalogViewFilter::all_data();
        let all_roles =
            VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
        let role_restricted = VisibilityFilter::new(
            &VisibilityPolicy::role_restricted(),
            VisibilityViewer::default(),
        );

        assert!(catalog_state_count_applies(None, &all_data, &all_roles));
        assert!(catalog_state_count_applies(
            Some("   "),
            &all_data,
            &all_roles
        ));

        assert!(!catalog_state_count_applies(
            Some("rust"),
            &all_data,
            &all_roles
        ));
        let category = CatalogViewFilter::from_query(Some("coding"), None);
        assert!(!catalog_state_count_applies(None, &category, &all_roles));
        assert!(!catalog_state_count_applies(
            Some("rust"),
            &category,
            &all_roles
        ));
        assert!(!catalog_state_count_applies(
            None,
            &all_data,
            &role_restricted
        ));
    }

    /// Deep pages must use the materialized rank window; filtered requests,
    /// role-restricted viewers, and an unpopulated view stay on the live
    /// statement.
    #[test]
    fn catalog_card_serves_only_unfiltered_pages_with_a_populated_view() {
        use sdkwork_utils_rust::data_visibility::{VisibilityPolicy, VisibilityViewer};

        let all_data = CatalogViewFilter::all_data();
        let all_roles =
            VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default());
        let role_restricted = VisibilityFilter::new(
            &VisibilityPolicy::role_restricted(),
            VisibilityViewer::default(),
        );
        let deep_page = OffsetListPageParams {
            page: 101,
            page_size: 48,
            offset: 4800,
        };

        assert_eq!(catalog_rank_bounds(&deep_page), (4800, 4848));
        assert_eq!(
            skills_page_source(None, &all_data, &all_roles, true),
            SkillsPageSource::CatalogCard
        );
        assert_eq!(
            skills_page_source(None, &all_data, &all_roles, false),
            SkillsPageSource::Live
        );
        assert_eq!(
            skills_page_source(Some("rust"), &all_data, &all_roles, true),
            SkillsPageSource::Live
        );
        let category = CatalogViewFilter::from_query(Some("coding"), None);
        assert_eq!(
            skills_page_source(None, &category, &all_roles, true),
            SkillsPageSource::Live
        );
        assert_eq!(
            skills_page_source(None, &all_data, &role_restricted, true),
            SkillsPageSource::Live
        );

        assert!(CATALOG_CARD_PAGE_SQL.contains("FROM skill_catalog_card c"));
        assert!(CATALOG_CARD_PAGE_SQL.contains("JOIN skills_package p ON p.id = c.package_id"));
        assert!(CATALOG_CARD_PAGE_SQL.contains("p.package_key AS package_key"));
        assert!(CATALOG_CARD_PAGE_SQL.contains("c.catalog_rank > $2 AND c.catalog_rank <= $3"));
        assert!(CATALOG_CARD_PAGE_SQL.contains("ORDER BY c.catalog_rank"));
        assert!(skills_page_sql(false).contains("FROM skills_definition s"));
    }

    #[test]
    fn refetch_runs_only_for_an_empty_page_past_the_first() {
        assert!(needs_first_page_refetch(0, 20));
        assert!(!needs_first_page_refetch(0, 0));
        assert!(!needs_first_page_refetch(1, 20));
    }

    /// A delegated keyword predicate has to keep the blank-keyword fold and
    /// stay bound to the keyword placeholder the reader binds.
    #[test]
    fn skill_keyword_predicate_folds_a_blank_keyword() {
        let predicate = skill_keyword_predicate("$4");
        assert!(predicate.contains("$4::text = '%'"));
        assert!(predicate.contains("p.display_name ILIKE $4"));
        assert!(predicate.contains("s.skill_key ILIKE $4"));
        assert!(predicate.contains("COALESCE(p.summary, '') ILIKE $4"));
        assert_eq!(predicate.matches("$4").count(), 4);
    }

    /// The role predicate is a policy decision: with the switch off the
    /// statement must not touch the grant table at all, so a deployment that
    /// never opted in cannot pay for the subquery or hide a row.
    #[test]
    fn marketplace_role_predicate_follows_the_policy_switch() {
        let off = marketplace_skill_packages_page_sql(false);
        let on = marketplace_skill_packages_page_sql(true);

        assert!(!off.contains("role_restricted = FALSE"));
        assert!(on.contains("role_restricted = FALSE"));
        assert!(on.contains("p.role_restricted = FALSE"));
        assert!(on.contains("visibility_grant.role_code = ANY($8::text[])"));
    }
}

/// Organization-login isolation for the catalog taxonomy tables.
#[cfg(test)]
mod tenant_isolation_fallback_tests {
    use super::{public_skills_page_sql, public_skills_total_sql};

    /// Category reads, writes and binding resolution bind the resolved tenant
    /// AND organization exactly; only the read-only capability catalog keeps a
    /// declared fallback.
    #[test]
    fn category_and_capability_writes_bind_the_resolved_scope_exactly() {
        let source = include_str!("postgres.rs");

        // Each needle is assembled from pieces so this assertion itself never
        // reintroduces the widened text it guards against.
        let widened_category_update = concat!("tenant_id IN (0,", "$2) AND version=$3");
        let widened_delete = concat!(
            "tenant_id IN (0,",
            "$2) AND organization_id IN (0,$3)\n           AND deleted_at IS NULL\n         RETURNING"
        );
        let widened_order = concat!("category.tenant_id IN (0, ", "$1)");
        assert!(
            !source.contains(widened_category_update),
            "category/capability update must not fall back to the tenant-global tier"
        );
        assert!(
            !source.contains(widened_delete),
            "category delete must not fall back to the tenant-global tier"
        );
        assert!(
            !source.contains(widened_order),
            "category order update must not fall back to the tenant-global tier"
        );

        assert!(source
            .contains("WHERE id=$1 AND tenant_id = $2 AND organization_id = $14 AND version=$3"));
        assert!(source
            .contains("WHERE id=$1 AND tenant_id = $2 AND organization_id = $8 AND version=$3"));
        assert!(source.contains("WHERE category.tenant_id = $1"));
        assert!(source.contains("AND category.organization_id = $4"));

        let category_page = super::categories_page_sql();
        assert!(category_page.contains("tenant_id = $2"));
        assert!(category_page.contains("organization_id = $8"));
        assert!(
            !category_page.contains("organization_id IN (0"),
            "category paging must not merge tenant-global or platform rows"
        );
        let category_lookup_source = source
            .split("pub async fn get_category")
            .nth(1)
            .expect("category lookup exists");
        let category_lookup_source = category_lookup_source
            .split("/// Paged skill category listing.")
            .next()
            .expect("category lookup has an end marker");
        assert!(
            !category_lookup_source.contains("tenant_id IN (0,")
                && !category_lookup_source.contains("organization_id IN (0,"),
            "category lookup must bind the resolved tenant and organization exactly"
        );
        let category_binding_source = source
            .split("async fn replace_category_bindings")
            .nth(1)
            .expect("category binding resolver exists");
        let category_binding_source = category_binding_source
            .split("async fn ensure_package")
            .next()
            .expect("category binding resolver has an end marker");
        assert!(
            !category_binding_source.contains("organization_id=0"),
            "category-code resolution must not fall back to the tenant-global tier"
        );
        assert!(source.contains(
            "AND tenant_id=$2 AND organization_id=$3\n               AND status=1 AND deleted_at IS NULL"
        ));
    }

    /// Marketplace and curated-shelf reads bind the resolved login scope
    /// exactly. An organization login sees its own organization's skills,
    /// packages and shelves; it never inherits the tenant-global (`0`) or
    /// another organization's catalog rows (API_SPEC §10.4, §10.4.1.1).
    #[test]
    fn marketplace_and_featured_reads_bind_the_resolved_scope_exactly() {
        let source = include_str!("postgres.rs").replace("\r\n", "\n");
        let widened_visibility = concat!("p.visibility IN (1, ", "3)");
        assert!(
            !source.contains(widened_visibility),
            "catalog reads must not widen visibility across organizations"
        );
        let widened_marketplace = concat!("p.visibility = 2 AND p.organization_id = ", "$2");
        assert!(
            !source.contains(widened_marketplace),
            "organization visibility must not replace the exact organization predicate"
        );

        for sql in [
            super::skills_page_sql(false),
            super::skills_page_sql(true),
            super::skills_total_sql(false),
            super::skills_total_sql(true),
            super::marketplace_skill_packages_page_sql(false),
            super::marketplace_skill_packages_page_sql(true),
        ] {
            assert!(sql.contains("p.organization_id = $2"), "{sql}");
            assert!(
                sql.contains("p.visibility IN (1, 2, 3)"),
                "the visibility matrix applies only inside the exact organization lane: {sql}"
            );
        }

        let get_marketplace_source = source
            .split("pub async fn get_marketplace_skill_package")
            .nth(1)
            .expect("marketplace detail exists");
        let get_marketplace_source = get_marketplace_source
            .split("/// Whether one `package_key` is a catalogue-visible package")
            .next()
            .expect("marketplace detail has an end marker");
        assert!(get_marketplace_source.contains("AND p.organization_id = $3"));
        assert!(get_marketplace_source.contains("p.visibility IN (1, 2, 3)"));

        let catalog_visible_source = source
            .split("pub async fn catalog_skill_package_visible")
            .nth(1)
            .expect("catalog visibility check exists");
        let catalog_visible_source = catalog_visible_source
            .split("/// Matching rows of the marketplace skill catalog.")
            .next()
            .expect("catalog visibility check has an end marker");
        assert!(catalog_visible_source.contains("AND p.organization_id = $3"));

        let featured_source = source
            .split("async fn list_featured_shelves_inner")
            .nth(1)
            .expect("featured shelf reader exists");
        let featured_source = featured_source
            .split("pub async fn upsert_featured_shelf")
            .next()
            .expect("featured shelf reader has an end marker");
        assert!(featured_source.contains("AND p.organization_id = shelf.organization_id"));
        assert!(!featured_source.contains("organization_id IN (0"));

        let upsert_source = source
            .split("pub async fn upsert_featured_shelf")
            .nth(1)
            .expect("featured shelf writer exists");
        let upsert_source = upsert_source
            .split("/// Replace the full member set of one shelf")
            .next()
            .unwrap_or(upsert_source);
        assert!(
            upsert_source.contains(
                "WHERE tenant_id = $1 AND organization_id = $2\n               AND package_key = ANY($3::text[]) AND deleted_at IS NULL"
            ),
            "featured shelf writes must validate every member inside the resolved organization"
        );
    }

    /// The read-only catalog fallbacks are machine declarations in the
    /// allowlisted base-data domain; categories are exact-scope resources
    /// and must not be declared as fallback data.
    #[test]
    fn tenant_global_catalog_fallback_declaration_is_allowlisted() {
        let declaration = include_str!("../../../specs/organization-global-fallback.json");
        assert!(declaration.contains("\"kind\": \"sdkwork.organization-global-fallback\""));
        assert_eq!(declaration.matches("\"domain\": \"base-data\"").count(), 2);
        assert_eq!(declaration.matches("\"readOnly\": true").count(), 2);
        assert!(declaration.contains("infrastructure.sql.skills.list_public_skills_page"));
        assert!(declaration.contains("infrastructure.sql.skills.get_public_skill_package"));
        assert!(declaration.contains("infrastructure.sql.skills.list_public_categories_page"));
        assert!(declaration.contains("infrastructure.sql.skills.get_public_category"));
        assert!(declaration.contains("infrastructure.sql.skills.list_public_featured_shelves"));
        assert!(declaration.contains("infrastructure.sql.skills.get_public_featured_shelf"));
        assert!(!declaration.contains("\"readOnly\": false"));
        assert!(
            !declaration.contains("upsert_category"),
            "category writes bind the resolved organization exactly"
        );
        assert!(
            !declaration.contains("upsert_featured_shelf"),
            "featured shelf writes bind the resolved organization exactly"
        );
        assert!(declaration
            .contains("crates/sdkwork-intelligence-skills-repository-sqlx/src/postgres.rs"));
    }

    /// The public-market statements read only the two shared tiers: the
    /// verified tenant's `organization_id = 0` bucket and the platform-global
    /// tier. The caller's organization is never a bind of the read, and the
    /// import's source scan keeps the same tier predicate while excluding
    /// yanked artifacts.
    #[test]
    fn public_market_statements_read_only_the_shared_tiers() {
        for role_restriction_enabled in [false, true] {
            let page = public_skills_page_sql(role_restriction_enabled);
            assert!(
                page.contains(
                    "((s.tenant_id = $1 AND s.organization_id = 0)\n           OR (s.tenant_id = 0 AND s.organization_id = 0))"
                ),
                "public page must bind the verified tenant and both shared tiers"
            );
            assert!(
                page.contains(
                    "p.tenant_id = s.tenant_id AND p.organization_id = s.organization_id"
                ),
                "the package join must stay inside the definition tier"
            );
            assert!(
                !page.contains("s.organization_id = $2"),
                "the caller organization must never widen the public read"
            );
            let total = public_skills_total_sql(role_restriction_enabled);
            assert!(
                total.contains("((s.tenant_id = $1 AND s.organization_id = 0)"),
                "the public count must share the page predicate"
            );
        }
        let source = include_str!("postgres.rs");
        let import_source = source
            .split("pub async fn import_public_skill_package")
            .nth(1)
            .expect("public import exists");
        let import_source = import_source
            .split("pub async fn update_skill_package")
            .next()
            .expect("public import has an end marker");
        assert!(
            import_source.contains("AND ((p.tenant_id = $3 AND p.organization_id = 0)"),
            "the import source scan must stay inside the public tiers"
        );
        assert!(
            import_source.contains("a.status <> 'yanked'"),
            "yanked artifacts must never clone"
        );
        assert!(
            import_source.contains("INSERT INTO skills_package"),
            "the clone is written as a new package in the target organization"
        );
    }

    /// Explicit public-market publication statements bind the source
    /// organization exactly and write or delete the tenant-global public clone
    /// only through its marker predicate.
    #[test]
    fn public_market_publication_statements_bind_scope_and_markers_exactly() {
        let source = include_str!("postgres.rs");
        let publish_source = source
            .split("pub async fn publish_public_skill_package")
            .nth(1)
            .expect("public publish exists");
        let publish_source = publish_source
            .split("pub async fn unpublish_public_skill_package")
            .next()
            .expect("public publish has an end marker");
        assert!(publish_source
            .contains("WHERE p.tenant_id = $1 AND p.organization_id = $2 AND p.id = $3"));
        assert!(publish_source.contains("p.deleted_at IS NULL"));
        assert!(publish_source.contains("FOR UPDATE OF p"));
        assert!(publish_source.contains(
            "WHERE p.tenant_id = $1 AND p.organization_id = $2 AND p.id = $3\n           AND p.deleted_at IS NULL"
        ));
        assert!(publish_source.contains("a.status <> 'yanked'"));
        assert!(publish_source.contains("organization_id = 0"));
        assert!(publish_source
            .contains("public_market_source_organization_id, public_market_source_package_id"));
        assert!(publish_source.contains("public_market_public_id = $4"));
        assert!(publish_source.contains("status = 1 AND deleted_at IS NULL"));

        let unpublish_source = source
            .split("pub async fn unpublish_public_skill_package")
            .nth(1)
            .expect("public unpublish exists");
        let unpublish_source = unpublish_source
            .split("pub async fn list_public_skill_publications")
            .next()
            .expect("public unpublish has an end marker");
        assert!(unpublish_source.contains(
            "WHERE tenant_id = $1 AND organization_id = $2 AND id = $3\n           AND deleted_at IS NULL"
        ));
        assert!(unpublish_source.contains("FOR UPDATE"));
        assert_eq!(
            unpublish_source
                .matches("p.public_market_source_organization_id = $3")
                .count(),
            6,
            "every clone delete must bind the source organization marker"
        );
        assert_eq!(
            unpublish_source
                .matches("p.public_market_source_package_id = $4")
                .count(),
            6,
            "every clone delete must bind the source package marker"
        );
        assert!(unpublish_source.contains("public_market_public_id = 0"));

        let list_source = source
            .split("pub async fn list_public_skill_publications")
            .nth(1)
            .expect("public publication list exists");
        let list_source = list_source
            .split("pub async fn update_skill_package")
            .next()
            .expect("public publication list has an end marker");
        assert!(list_source.contains("WHERE p.tenant_id = $1 AND p.organization_id = $2"));
        assert!(list_source.contains("p.deleted_at IS NULL AND p.public_market_public_id <> 0"));
        assert!(!list_source.contains("organization_id = 0"));
    }
}
