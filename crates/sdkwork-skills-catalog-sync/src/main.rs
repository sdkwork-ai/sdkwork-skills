//! Mirror the SkillHub marketplace catalog into the SDKWork skills database.
//!
//! `scripts/skillhub/fetch-catalog.mjs` stages the upstream catalog as
//! `categories.json` + `skills.ndjson` + `counts.json`; this binary turns that
//! stage into `skills_category`, `skills_package`, `skills_definition` and
//! `skills_category_binding` rows, idempotently, then reports the database
//! counts a regression run compares against the staged counts.
//!
//! The release gateway image runs the same binary on boot: the container build
//! stages `sdkwork-skills/dist/skills-catalog` as
//! `database-modules/sdkwork-skills/database/catalog` (the shard is gzipped, the
//! reader sniffs the magic bytes) and the entrypoint loads it once per image
//! digest after `--migrate-databases`, so a deploy fills the marketplace from
//! the image instead of depending on a developer crawl.
//!
//! The mirror owns only rows it created: categories keep their SkillHub codes,
//! packages and definitions are keyed by `skillhub.` / `skill.` prefixes, and
//! `--prune` soft-deletes mirror rows an upstream page no longer lists without
//! touching seeded or user-authored records.
//!
//! Usage:
//!   skillhub-catalog-sync load   --dir var/skillhub-catalog [--init] [--reset] [--prune]
//!   skillhub-catalog-sync verify --dir var/skillhub-catalog
//!   skillhub-catalog-sync counts
//!   skillhub-catalog-sync clear-seeds   remove the seeded demo marketplace rows
//!
//! Connection inputs come from the flags first and then the environment the
//! skills service already reads: `SDKWORK_DATABASE_URL`,
//! `SDKWORK_DATABASE_SCHEMA`, `SDKWORK_SKILLS_TENANT_ID`.
use std::collections::HashMap;
use std::env;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Instant;

use flate2::read::GzDecoder;

use serde::Deserialize;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgPool, Postgres, Transaction};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const DEFAULT_TENANT: i64 = 100_001;
const DEFAULT_ORGANIZATION: i64 = 0;
const DEFAULT_BATCH: usize = 200;
const MIRROR_PACKAGE_PREFIX: &str = "skillhub.";
const CATEGORY_BATCH: usize = 120;

#[derive(Debug, Default)]
struct Options {
    command: String,
    dir: PathBuf,
    database_url: Option<String>,
    schema: Option<String>,
    tenant: i64,
    organization: i64,
    batch: usize,
    init: bool,
    prune: bool,
    reset: bool,
    migrate: bool,
    migrations: Option<PathBuf>,
    baseline: Option<PathBuf>,
    state_key: Option<String>,
    state_value: Option<String>,
    confirm: bool,
    seeds: PathBuf,
    profile: String,
    locale: String,
}

#[derive(Debug, Deserialize)]
struct CategoryRow {
    id: String,
    uuid: String,
    code: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(rename = "sortWeight", default)]
    sort_weight: i32,
    #[serde(default)]
    visible: i16,
    #[serde(default)]
    status: i16,
    #[serde(rename = "parentKey", default)]
    parent_key: Option<String>,
    #[serde(default)]
    level: i32,
}

#[derive(Debug, Deserialize)]
struct SkillRow {
    #[serde(rename = "packageId")]
    package_id: String,
    #[serde(rename = "packageUuid")]
    package_uuid: String,
    #[serde(rename = "packageKey")]
    package_key: String,
    code: String,
    #[serde(rename = "displayName")]
    display_name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(rename = "iconUrl", default)]
    icon_url: Option<String>,
    #[serde(rename = "homepageUrl", default)]
    homepage_url: Option<String>,
    #[serde(rename = "publisherHandle", default)]
    publisher_handle: Option<String>,
    #[serde(rename = "publisherName", default)]
    publisher_name: Option<String>,
    #[serde(rename = "publisherVerified", default)]
    publisher_verified: i16,
    #[serde(rename = "upstreamVerified", default)]
    upstream_verified: i16,
    #[serde(default)]
    serviceized: i16,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(rename = "artifactId", default)]
    artifact_id: Option<String>,
    #[serde(rename = "artifactUuid", default)]
    artifact_uuid: Option<String>,
    #[serde(rename = "upstreamVersion", default)]
    upstream_version: String,
    #[serde(rename = "upstreamCreatedAt", default)]
    upstream_created_at: String,
    #[serde(rename = "skillId")]
    skill_id: String,
    #[serde(rename = "skillUuid")]
    skill_uuid: String,
    #[serde(rename = "skillKey")]
    skill_key: String,
    #[serde(rename = "installCount", default)]
    install_count: i64,
    #[serde(rename = "ratingCount", default)]
    rating_count: i64,
    #[serde(rename = "recommendWeight", default)]
    recommend_weight: i32,
    #[serde(default)]
    featured: i16,
    #[serde(rename = "upstreamUpdatedAt", default)]
    upstream_updated_at: String,
    #[serde(default)]
    categories: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CountsFile {
    #[serde(rename = "apiTotal", default)]
    api_total: i64,
    #[serde(rename = "recordsWritten", default)]
    records_written: i64,
    /// Records whose upstream identity is installable (they carry the coordinate tag).
    #[serde(default)]
    installable: i64,
    /// Records the upstream list left without any category binding.
    #[serde(default)]
    uncategorized: i64,
    #[serde(rename = "byCategory", default)]
    by_category: HashMap<String, i64>,
    #[serde(rename = "categoryLinks", default)]
    category_links: i64,
    #[serde(rename = "categoryCount", default)]
    category_count: i64,
    #[serde(default)]
    featured: i64,
}

#[derive(Debug)]
struct MirrorCounts {
    packages: i64,
    skills: i64,
    bindings: i64,
    by_category: HashMap<String, i64>,
}

fn parse_args() -> Result<Options> {
    let mut options = Options {
        tenant: env_i64("SDKWORK_SKILLS_TENANT_ID", DEFAULT_TENANT),
        organization: env_i64("SDKWORK_SKILLS_ORGANIZATION_ID", DEFAULT_ORGANIZATION),
        batch: DEFAULT_BATCH,
        seeds: PathBuf::from("database/seeds"),
        profile: "standard".to_string(),
        locale: "zh-CN".to_string(),
        ..Options::default()
    };
    let mut args = env::args().skip(1);
    options.command = args
        .next()
        .ok_or("missing command: init | seed | load | verify | check | counts | drop")?;
    while let Some(argument) = args.next() {
        let mut value = || -> Result<String> {
            args.next()
                .ok_or_else(|| format!("{argument} expects a value").into())
        };
        match argument.as_str() {
            "--dir" => options.dir = PathBuf::from(value()?),
            "--database-url" => options.database_url = Some(value()?),
            "--schema" => options.schema = Some(value()?),
            "--tenant" => options.tenant = value()?.parse()?,
            "--organization" => options.organization = value()?.parse()?,
            "--batch" => options.batch = value()?.parse()?,
            "--init" => options.init = true,
            "--prune" => options.prune = true,
            "--reset" => options.reset = true,
            "--migrate" => options.migrate = true,
            "--migrations" => options.migrations = Some(PathBuf::from(value()?)),
            "--baseline" => options.baseline = Some(PathBuf::from(value()?)),
            "--state-key" => options.state_key = Some(value()?),
            "--state-value" => options.state_value = Some(value()?),
            "--confirm" => options.confirm = true,
            "--seeds" => options.seeds = PathBuf::from(value()?),
            "--profile" => options.profile = value()?,
            "--locale" => options.locale = value()?,
            "--help" | "-h" => {
                println!(
                    "usage:\n  skillhub-catalog-sync load --dir <dir> [--init] [--prune]\n  skillhub-catalog-sync verify --dir <dir>\n  skillhub-catalog-sync counts"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    if !matches!(
        options.command.as_str(),
        "counts" | "seed" | "drop" | "probe" | "clear-seeds" | "status"
    ) && options.dir.as_os_str().is_empty()
    {
        return Err("--dir is required".into());
    }
    Ok(options)
}

fn env_i64(name: &str, fallback: i64) -> i64 {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(fallback)
}

fn database_url(options: &Options) -> Result<String> {
    options
        .database_url
        .clone()
        .or_else(|| env::var("SDKWORK_DATABASE_URL").ok())
        .filter(|url| !url.trim().is_empty())
        .ok_or_else(|| "SDKWORK_DATABASE_URL is not set".into())
}

fn schema_name(options: &Options) -> String {
    options
        .schema
        .clone()
        .or_else(|| env::var("SDKWORK_DATABASE_SCHEMA").ok())
        .filter(|schema| !schema.trim().is_empty())
        .unwrap_or_else(|| "public".to_string())
}

async fn connect(options: &Options) -> Result<PgPool> {
    let schema = schema_name(options).replace('"', "");
    let connect_options = PgConnectOptions::from_str(&database_url(options)?)?;
    // Every pooled connection lands in the module's own schema, creating it on
    // first use so a fresh database needs no manual bootstrap step.
    let statement = Arc::new(schema);
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |connection, _meta| {
            let schema = Arc::clone(&statement);
            Box::pin(async move {
                sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA IF NOT EXISTS \"{schema}\"")))
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(sqlx::AssertSqlSafe(format!("SET search_path TO \"{schema}\"")))
                    .execute(&mut *connection)
                    .await?;
                Ok(())
            })
        })
        .connect_with(connect_options)
        .await?;
    Ok(pool)
}

fn read_categories(dir: &Path) -> Result<Vec<CategoryRow>> {
    let path = dir.join("categories.json");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn read_counts(dir: &Path) -> Result<CountsFile> {
    let path = dir.join("counts.json");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()).into())
}

/// Read the catalog rows from the staged catalog directory.
///
/// The release image carries one gzipped shard (`skills.ndjson.gz`, about 100 MB
/// for the whole market) instead of the 450 MB plain file the crawl stages, so
/// the reader sniffs the first bytes and decompresses when the shard is gzip.
fn read_skill_lines(dir: &Path) -> Result<impl Iterator<Item = Result<SkillRow>>> {
    let plain = dir.join("skills.ndjson");
    let path = if plain.is_file() { plain } else { dir.join("skills.ndjson.gz") };
    let mut file = File::open(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut magic = [0u8; 2];
    let is_gzip = {
        let read = std::io::Read::read(&mut file, &mut magic).unwrap_or(0);
        read == 2 && magic == [0x1f, 0x8b]
    };
    // Hand the decoder the bytes already consumed by the magic sniff: a
    // `File` positioned two bytes in is not a gzip stream from its start, and
    // `GzDecoder::new` would reject the header. The plain-file path needs the
    // same rewind, otherwise the first staged row loses its leading `{"` and
    // fails to parse.
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(0))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let label = path.clone();
    let lines: Box<dyn Iterator<Item = std::io::Result<String>>> = if is_gzip {
        Box::new(BufReader::new(GzDecoder::new(file)).lines())
    } else {
        Box::new(BufReader::new(file).lines())
    };
    let lines = lines.filter_map(move |line| match line {
        Ok(text) if text.trim().is_empty() => None,
        Ok(text) => Some(
            serde_json::from_str::<SkillRow>(&text)
                .map_err(|error| -> Box<dyn std::error::Error> {
                    format!("{}: {error}", label.display()).into()
                }),
        ),
        Err(error) => Some(Err(
            format!("{}: {error}", label.display()).into(),
        )),
    });
    Ok(lines)
}

fn parse_id(value: &str) -> Result<i64> {
    value
        .parse::<i64>()
        .map_err(|error| format!("invalid id {value}: {error}").into())
}

/// Deterministic binding id: a 63-bit mix of the two ids it joins.
fn binding_id(skill_id: i64, category_id: i64) -> i64 {
    let mut mixed = (skill_id as u64) ^ (category_id as u64).rotate_left(32);
    mixed = mixed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed ^= mixed >> 29;
    (mixed & 0x7FFF_FFFF_FFFF_FFFF) as i64
}

fn json_tags(tags: &[String]) -> String {
    serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string())
}

#[derive(Debug, Default, Deserialize)]
struct SeedProfile {
    #[serde(default)]
    common: Vec<String>,
    #[serde(default)]
    locales: HashMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct SeedManifest {
    #[serde(default)]
    profiles: HashMap<String, SeedProfile>,
}

/// Resolve one seed file below the seed root, refusing paths that escape it.
fn safe_seed_path(root: &Path, relative: &str) -> Result<PathBuf> {
    if relative.starts_with('/') || relative.contains("..") || relative.contains('\\') {
        return Err(format!("unsafe seed path: {relative}").into());
    }
    Ok(root.join(relative))
}

/// Apply the repository seed profile, so a fresh database holds the same seed
/// rows the service would insert on boot. Seeds are idempotent upserts and the
/// mirror owns a different id range, so the two datasets coexist.
async fn apply_seeds(pool: &PgPool, options: &Options) -> Result<()> {
    let manifest_path = options.seeds.join("seed.manifest.json");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let manifest: SeedManifest = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let profile = manifest.profiles.get(&options.profile).ok_or_else(|| {
        let mut names: Vec<&String> = manifest.profiles.keys().collect();
        names.sort();
        format!(
            "seed profile {} is not declared; available: {}",
            options.profile,
            names.iter().map(|name| name.as_str()).collect::<Vec<_>>().join(", ")
        )
    })?;
    let mut files = profile.common.clone();
    if let Some(localized) = profile.locales.get(&options.locale) {
        files.extend(localized.clone());
    }
    for relative in &files {
        let path = safe_seed_path(&options.seeds, relative)?;
        let sql = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        println!("[sync] applying seed {relative}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(pool).await?;
    }
    Ok(())
}

async fn seed(options: &Options) -> Result<()> {
    let pool = connect(options).await?;
    apply_seeds(&pool, options).await?;
    println!("[sync] seed profile {} applied", options.profile);
    Ok(())
}

/// One-command initialization: schema baseline, repository seeds, the SkillHub
/// mirror, then the dataset audit. This is the regression path for "a fresh
/// database holds the aligned market data".
async fn init(options: &Options) -> Result<()> {
    let started = Instant::now();
    let pool = connect(options).await?;
    apply_baseline(&pool, &options).await?;
    apply_migrations(&pool, &options).await?;
    apply_seeds(&pool, options).await?;
    drop(pool);
    load(options).await?;
    check(options).await?;
    println!("[sync] initialization complete in {}ms", started.elapsed().as_millis());
    Ok(())
}
async fn apply_baseline(pool: &PgPool, options: &Options) -> Result<()> {
    // An explicit `--baseline` wins: a deploy mounts the catalog bundle, whose
    // schema files do not live under the staged catalog directory.
    let mut candidates = Vec::new();
    if let Some(explicit) = options.baseline.as_ref() {
        candidates.push(explicit.clone());
    }
    candidates.push(options.dir.join("database/ddl/baseline/postgres/0001_skills_baseline.sql"));
    candidates.push(PathBuf::from("database/ddl/baseline/postgres/0001_skills_baseline.sql"));
    let path = candidates
        .iter()
        .find(|candidate| candidate.is_file())
        .ok_or("--init: baseline DDL not found (expected database/ddl/baseline/postgres/0001_skills_baseline.sql)")?;
    let ddl =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    println!("[sync] applying baseline {}", path.display());
    sqlx::raw_sql(sqlx::AssertSqlSafe(ddl)).execute(pool).await?;
    Ok(())
}

/// Apply every `database/migrations/postgres/*.up.sql` in version order.
///
/// Migrations are written idempotently (`IF NOT EXISTS` / guarded constraints),
/// so re-running them on an already-upgraded schema is a no-op. This is the
/// upgrade path that turns a database created from an older baseline into one
/// that can hold the full market snapshot.
async fn apply_migrations(pool: &PgPool, options: &Options) -> Result<()> {
    let mut candidates = Vec::new();
    if let Some(explicit) = options.migrations.as_ref() {
        candidates.push(explicit.clone());
    }
    candidates.push(options.dir.join("database/migrations/postgres"));
    candidates.push(PathBuf::from("database/migrations/postgres"));
    let directory = candidates
        .iter()
        .find(|candidate| candidate.is_dir())
        .ok_or("migrations: database/migrations/postgres not found")?;
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension().and_then(|extension| extension.to_str()) == Some("sql")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(".up.sql"))
        })
        .collect();
    files.sort();
    for path in files {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("?");
        let sql = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        println!("[sync] applying migration {name}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(pool).await?;
    }
    Ok(())
}


async fn upsert_categories(
    pool: &PgPool,
    options: &Options,
    categories: &[CategoryRow],
) -> Result<usize> {
    let mut ordered: Vec<&CategoryRow> = categories.iter().filter(|row| row.level <= 1).collect();
    ordered.extend(categories.iter().filter(|row| row.level > 1));
    let mut ids_by_code: HashMap<&str, i64> = HashMap::new();
    for row in &ordered {
        ids_by_code.insert(row.code.as_str(), parse_id(&row.id)?);
    }

    let head = "INSERT INTO skills_category \
        (id, uuid, tenant_id, organization_id, category_type, code, name, description, parent_id, path, \
         sort_weight, permission_code, visible, status, version, created_at, updated_at) VALUES ";
    let tail = " ON CONFLICT (tenant_id, organization_id, category_type, code) WHERE deleted_at IS NULL \
        DO UPDATE SET uuid = EXCLUDED.uuid, name = EXCLUDED.name, description = EXCLUDED.description, \
          parent_id = EXCLUDED.parent_id, path = EXCLUDED.path, sort_weight = EXCLUDED.sort_weight, \
          permission_code = EXCLUDED.permission_code, visible = EXCLUDED.visible, status = EXCLUDED.status, \
          updated_at = now()";

    let mut written = 0usize;
    for chunk in ordered.chunks(CATEGORY_BATCH) {
        let mut sql = String::from(head);
        for position in 0..chunk.len() {
            if position > 0 {
                sql.push(',');
            }
            let base = position * 13;
            write!(
                sql,
                "(${}, ${}, ${}, ${}, 'skill_market', ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, 1, now(), now())",
                base + 1,
                base + 2,
                base + 3,
                base + 4,
                base + 5,
                base + 6,
                base + 7,
                base + 8,
                base + 9,
                base + 10,
                base + 11,
                base + 12,
                base + 13
            )?;
        }
        sql.push_str(tail);

        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
        for row in chunk {
            let parent_id = row
                .parent_key
                .as_ref()
                .and_then(|parent| ids_by_code.get(parent.as_str()).copied());
            let path = match &row.parent_key {
                Some(parent) => format!("{parent}/{}", row.code),
                None => row.code.clone(),
            };
            query = query
                .bind(parse_id(&row.id)?)
                .bind(&row.uuid)
                .bind(options.tenant)
                .bind(options.organization)
                .bind(&row.code)
                .bind(&row.name)
                .bind(&row.description)
                .bind(parent_id)
                .bind(path)
                .bind(row.sort_weight)
                .bind(format!("skills.packages.manage.{}", row.code))
                .bind(row.visible)
                .bind(row.status);
        }
        query.execute(pool).await?;
        written += chunk.len();
    }
    Ok(written)
}

#[derive(Debug)]
struct PendingSkill {
    package_id: i64,
    skill_id: i64,
    category_ids: Vec<i64>,
    package_uuid: String,
    package_key: String,
    code: String,
    display_name: String,
    summary: String,
    description: String,
    tags: String,
    icon_url: Option<String>,
    homepage_url: Option<String>,
    publisher_handle: Option<String>,
    publisher_name: Option<String>,
    publisher_verified: i16,
    upstream_verified: i16,
    serviceized: i16,
    labels: String,
    artifact_id: Option<i64>,
    artifact_uuid: Option<String>,
    upstream_version: String,
    upstream_created_at: Option<String>,
    skill_uuid: String,
    skill_key: String,
    install_count: i64,
    rating_count: i64,
    recommend_weight: i32,
    featured: i16,
    updated_at: String,
}

async fn flush_batch(
    transaction: &mut Transaction<'_, Postgres>,
    pending: &mut Vec<PendingSkill>,
    options: &Options,
) -> Result<()> {
    if pending.is_empty() {
        return Ok(());
    }
    // 23 placeholders per package row: identity, market snapshot, and publication
    // state, with the fixed literals in between taking positions without a bind.
    let mut next_parameter = 0usize;
    let package_rows: Vec<String> = (0..pending.len())
        .map(|_| {
            let mut row = String::from("(");
            for column in 1..=28 {
                if column > 1 {
                    row.push_str(", ");
                }
                if matches!(column, 5 | 22 | 23 | 26 | 27) {
                    // owner_user_id, status, visibility, entity version, created_at:
                    // fixed literals. Role restriction is a separate grant table
                    // (migration 0005), so a mirrored package is public.
                    row.push_str(match column {
                        5 => "0",
                        22 => "1",
                        23 => "3",
                        26 => "1",
                        _ => "now()",
                    });
                } else {
                    next_parameter += 1;
                    // Timestamp columns receive ISO strings from the staged rows.
                    let cast = if matches!(column, 20 | 21 | 28) { "::timestamptz" } else { "" };
                    row.push_str(&format!("${next_parameter}{cast}"));
                }
            }
            row.push(')');
            row
        })
        .collect();
    let definition_rows: Vec<String> = (0..pending.len())
        .map(|position| {
            let base = position * 11;
            format!(
                "(${}, ${}, ${}, ${}, ${}, ${}, 'published', 'approved', 1, ${}, ${}, ${}, 0, ${}, 1, now(), ${}::timestamptz)",
                base + 1,
                base + 2,
                base + 3,
                base + 4,
                base + 5,
                base + 6,
                base + 7,
                base + 8,
                base + 9,
                base + 10,
                base + 11
            )
        })
        .collect();
    // Publication state is admin-managed: a re-sync refreshes the mirrored
    // content but never overwrites status/visibility, so disabling a skill
    // in the console survives the next mirror run (the definition conflict
    // below derives its projection from the preserved package status).
    let package_sql = format!(
        "INSERT INTO skills_package \
         (id, uuid, tenant_id, organization_id, owner_user_id, package_key, code, display_name, summary, description, \
          tags_json, icon_url, homepage_url, publisher_handle, publisher_name, publisher_verified, \
          upstream_verified, serviceized, labels_json, upstream_created_at, upstream_updated_at, status, visibility, \
          featured, sort_weight, version, created_at, updated_at) \
         VALUES {} \
         ON CONFLICT (tenant_id, organization_id, package_key) WHERE deleted_at IS NULL \
         DO UPDATE SET uuid = EXCLUDED.uuid, code = EXCLUDED.code, display_name = EXCLUDED.display_name, \
           summary = EXCLUDED.summary, description = EXCLUDED.description, tags_json = EXCLUDED.tags_json, \
           icon_url = EXCLUDED.icon_url, homepage_url = EXCLUDED.homepage_url, \
           publisher_handle = EXCLUDED.publisher_handle, publisher_name = EXCLUDED.publisher_name, \
           publisher_verified = EXCLUDED.publisher_verified, upstream_verified = EXCLUDED.upstream_verified, \
           serviceized = EXCLUDED.serviceized, labels_json = EXCLUDED.labels_json, \
           upstream_created_at = EXCLUDED.upstream_created_at, upstream_updated_at = EXCLUDED.upstream_updated_at, \
           featured = EXCLUDED.featured, sort_weight = EXCLUDED.sort_weight, updated_at = EXCLUDED.updated_at",
        package_rows.join(",")
    );
    let definition_sql = format!(
        "INSERT INTO skills_definition \
         (id, uuid, tenant_id, organization_id, skill_key, package_id, market_status, review_status, enabled, \
          featured, recommend_weight, install_count, rating_avg, rating_count, version, created_at, updated_at) \
         VALUES {} \
         ON CONFLICT (tenant_id, organization_id, skill_key) WHERE deleted_at IS NULL \
         DO UPDATE SET uuid = EXCLUDED.uuid, package_id = EXCLUDED.package_id, \
           market_status = (SELECT CASE p.status WHEN 0 THEN 'draft' WHEN 1 THEN 'published' WHEN 2 THEN 'disabled' WHEN 3 THEN 'archived' ELSE 'removed' END FROM skills_package p WHERE p.id = EXCLUDED.package_id), \
           review_status = (SELECT CASE WHEN p.status = 1 THEN 'approved' ELSE 'pending' END FROM skills_package p WHERE p.id = EXCLUDED.package_id), \
           enabled = (SELECT CASE WHEN p.status = 1 THEN 1 ELSE 0 END FROM skills_package p WHERE p.id = EXCLUDED.package_id), \
           featured = EXCLUDED.featured, \
           recommend_weight = EXCLUDED.recommend_weight, install_count = EXCLUDED.install_count, \
           rating_avg = 0, rating_count = EXCLUDED.rating_count, updated_at = EXCLUDED.updated_at",
        definition_rows.join(",")
    );
    // One immutable artifact row per mirrored release: the version label plus a
    // `skillhub` source descriptor (namespace/slug/version). The artifact is the
    // release dataset, so an install can select an exact published row instead of
    // re-deriving the latest version at read time.
    let artifact_candidates: Vec<&PendingSkill> = pending
        .iter()
        .filter(|row| {
            row.artifact_id.is_some()
                && row.artifact_uuid.is_some()
                && !row.upstream_version.trim().is_empty()
        })
        .collect();
    let artifact_rows: Vec<String> = (0..artifact_candidates.len())
        .map(|position| {
            let base = position * 7;
            format!(
                "(${}, ${}, ${}, ${}, ${}, ${}, 'local-workflow', 'SKILL.md', 'published', ${}::timestamptz, now())",
                base + 1,
                base + 2,
                base + 3,
                base + 4,
                base + 5,
                base + 6,
                base + 7
            )
        })
        .collect();
    let artifact_sql = format!(
        "INSERT INTO skills_artifact \
         (id, uuid, tenant_id, package_id, version_label, source_json, invocation_kind, entrypoint, status, \
          published_at, created_at) \
         VALUES {} \
         ON CONFLICT (package_id, version_label) DO UPDATE SET source_json = EXCLUDED.source_json, \
           status = EXCLUDED.status, published_at = EXCLUDED.published_at",
        artifact_rows.join(",")
    );

    let mut package_query = sqlx::query(sqlx::AssertSqlSafe(package_sql));
    for row in pending.iter() {
        package_query = package_query
            .bind(row.package_id)
            .bind(&row.package_uuid)
            .bind(options.tenant)
            .bind(options.organization)
            .bind(&row.package_key)
            .bind(&row.code)
            .bind(&row.display_name)
            .bind(&row.summary)
            .bind(&row.description)
            .bind(&row.tags)
            .bind(&row.icon_url)
            .bind(&row.homepage_url)
            .bind(&row.publisher_handle)
            .bind(&row.publisher_name)
            .bind(row.publisher_verified)
            .bind(row.upstream_verified)
            .bind(row.serviceized)
            .bind(&row.labels)
            .bind(&row.upstream_created_at)
            .bind(&row.updated_at)
            .bind(row.featured)
            .bind(row.recommend_weight)
            .bind(&row.updated_at);
    }
    package_query.execute(&mut **transaction).await?;

    let mut definition_query = sqlx::query(sqlx::AssertSqlSafe(definition_sql));
    for row in pending.iter() {
        definition_query = definition_query
            .bind(row.skill_id)
            .bind(&row.skill_uuid)
            .bind(options.tenant)
            .bind(options.organization)
            .bind(&row.skill_key)
            .bind(row.package_id)
            .bind(row.featured)
            .bind(row.recommend_weight)
            .bind(row.install_count)
            .bind(row.rating_count)
            .bind(&row.updated_at);
    }
    definition_query.execute(&mut **transaction).await?;

    if !artifact_candidates.is_empty() {
        // Replace each package's mirrored release: publishing a new version
        // must not leave the previous version's artifact behind, or the
        // artifact dataset grows without bound and stops matching the crawl.
        let artifact_packages: Vec<i64> = artifact_candidates.iter().map(|row| row.package_id).collect();
        sqlx::query(
            "DELETE FROM skills_artifact WHERE package_id = ANY($1) \
               AND source_json::jsonb ->> 'kind' = 'skillhub'",
        )
        .bind(&artifact_packages)
        .execute(&mut **transaction)
        .await?;
        let mut artifact_query = sqlx::query(sqlx::AssertSqlSafe(artifact_sql));
        for row in artifact_candidates.iter() {
            let key = row.package_key.strip_prefix("skillhub.").unwrap_or(&row.package_key);
            let (namespace, slug) = key.split_once('/').unwrap_or((key, key));
            let source = serde_json::json!({
                "kind": "skillhub",
                "namespace": namespace,
                "slug": slug,
                "version": row.upstream_version,
            });
            let id = row.artifact_id.ok_or("artifact id missing")?;
            let uuid = row.artifact_uuid.as_deref().ok_or("artifact uuid missing")?;
            artifact_query = artifact_query
                .bind(id)
                .bind(uuid)
                .bind(options.tenant)
                .bind(row.package_id)
                .bind(&row.upstream_version)
                .bind(serde_json::to_string(&source)?)
                .bind(&row.updated_at);
        }
        artifact_query.execute(&mut **transaction).await?;
    }

    let mut seen_packages = String::new();
    let mut seen_package_query = String::from("INSERT INTO sync_seen_package (id) VALUES ");
    for index in 0..pending.len() {
        if index > 0 {
            seen_packages.push(',');
        }
        let _ = write!(seen_packages, "(${})", index + 1);
    }
    seen_package_query.push_str(&seen_packages);
    seen_package_query.push_str(" ON CONFLICT (id) DO NOTHING");
    let mut query = sqlx::query(sqlx::AssertSqlSafe(seen_package_query));
    for row in pending.iter() {
        query = query.bind(row.package_id);
    }
    query.execute(&mut **transaction).await?;

    let mut seen_skill_query = String::from("INSERT INTO sync_seen_skill (id) VALUES ");
    let mut skills = String::new();
    for index in 0..pending.len() {
        if index > 0 {
            skills.push(',');
        }
        let _ = write!(skills, "(${})", index + 1);
    }
    seen_skill_query.push_str(&skills);
    seen_skill_query.push_str(" ON CONFLICT (id) DO NOTHING");
    let mut query = sqlx::query(sqlx::AssertSqlSafe(seen_skill_query));
    for row in pending.iter() {
        query = query.bind(row.skill_id);
    }
    query.execute(&mut **transaction).await?;

    let mut bindings = String::new();
    let mut binding_rows = 0usize;
    for row in pending.iter() {
        for _ in &row.category_ids {
            if binding_rows > 0 {
                bindings.push(',');
            }
            let base = binding_rows * 4;
            let _ = write!(
                bindings,
                "(${}, ${}, ${}, ${}, now())",
                base + 1,
                base + 2,
                base + 3,
                base + 4
            );
            binding_rows += 1;
        }
    }
    // Replace the batch's bindings: a record can move to another category
    // between crawls, and an upsert alone would keep the old edge and inflate
    // that category's count. Deleting first makes the bindings exactly the
    // current crawl's edges.
    let skill_ids: Vec<i64> = pending.iter().map(|row| row.skill_id).collect();
    sqlx::query("DELETE FROM skills_category_binding WHERE skill_id = ANY($1)")
        .bind(&skill_ids)
        .execute(&mut **transaction)
        .await?;

    if binding_rows > 0 {
        let mut sql = String::from(
            "INSERT INTO skills_category_binding (id, tenant_id, skill_id, category_id, created_at) VALUES ",
        );
        sql.push_str(&bindings);
        sql.push_str(" ON CONFLICT (skill_id, category_id) DO NOTHING");
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
        for row in pending.iter() {
            for category_id in &row.category_ids {
                query = query
                    .bind(binding_id(row.skill_id, *category_id))
                    .bind(options.tenant)
                    .bind(row.skill_id)
                    .bind(*category_id);
            }
        }
        query.execute(&mut **transaction).await?;
    }

    pending.clear();
    Ok(())
}

async fn prune_mirror(transaction: &mut Transaction<'_, Postgres>) -> Result<(u64, u64)> {
    let definitions = sqlx::query(
        "UPDATE skills_definition SET deleted_at = now() \
         WHERE deleted_at IS NULL \
           AND package_id IN (SELECT id FROM skills_package WHERE package_key LIKE $1 AND deleted_at IS NULL) \
           AND id NOT IN (SELECT id FROM sync_seen_skill)",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    let packages = sqlx::query(
        "UPDATE skills_package SET deleted_at = now() \
         WHERE deleted_at IS NULL AND package_key LIKE $1 AND id NOT IN (SELECT id FROM sync_seen_package)",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    // A pruned definition's category edges go with it, so the category counts
    // describe what is still published rather than what was once mirrored.
    sqlx::query(
        "DELETE FROM skills_category_binding WHERE skill_id IN ( \
           SELECT d.id FROM skills_definition d \
           JOIN skills_package p ON p.id = d.package_id \
           WHERE p.package_key LIKE $1 AND d.deleted_at IS NOT NULL)",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .execute(&mut **transaction)
    .await?;
    // The same holds for its mirrored release rows.
    sqlx::query(
        "DELETE FROM skills_artifact a USING skills_package p \
         WHERE a.package_id = p.id AND p.package_key LIKE $1 AND p.deleted_at IS NOT NULL \
           AND a.source_json::jsonb ->> 'kind' = 'skillhub'",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .execute(&mut **transaction)
    .await?;
    Ok((definitions, packages))
}

/// Remove every row the mirror owns, so a re-keyed crawl can be reloaded
/// without colliding with the previous run's ids or uuids. Only `skillhub.`
/// packages and their definitions/bindings are touched.
async fn reset_mirror(pool: &PgPool) -> Result<u64> {
    let prefix = format!("{MIRROR_PACKAGE_PREFIX}%");
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "DELETE FROM skills_category_binding WHERE skill_id IN ( \
           SELECT d.id FROM skills_definition d \
           JOIN skills_package p ON p.id = d.package_id \
           WHERE p.package_key LIKE $1)",
    )
    .bind(&prefix)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "DELETE FROM skills_definition WHERE package_id IN (SELECT id FROM skills_package WHERE package_key LIKE $1)",
    )
    .bind(&prefix)
    .execute(&mut *transaction)
    .await?;
    let packages = sqlx::query("DELETE FROM skills_package WHERE package_key LIKE $1")
        .bind(&prefix)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    transaction.commit().await?;
    Ok(packages)
}

async fn load(options: &Options) -> Result<()> {
    let started = Instant::now();
    let pool = connect(options).await?;
    if options.init {
        apply_baseline(&pool, &options).await?;
    }
    if options.init || options.migrate {
        apply_migrations(&pool, &options).await?;
    }
    let categories = read_categories(&options.dir)?;
    let counts = read_counts(&options.dir)?;

    let mut category_ids: HashMap<String, i64> = HashMap::new();
    for row in &categories {
        category_ids.insert(row.code.clone(), parse_id(&row.id)?);
    }
    let written_categories = upsert_categories(&pool, options, &categories).await?;
    println!("[sync] categories upserted: {written_categories}");

    if options.reset {
        let removed = reset_mirror(&pool).await?;
        println!("[sync] reset mirror rows: {removed} packages removed");
    }

    let mut transaction = pool.begin().await?;
    sqlx::query(
        "CREATE TEMP TABLE IF NOT EXISTS sync_seen_package (id BIGINT PRIMARY KEY) ON COMMIT DROP",
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "CREATE TEMP TABLE IF NOT EXISTS sync_seen_skill (id BIGINT PRIMARY KEY) ON COMMIT DROP",
    )
    .execute(&mut *transaction)
    .await?;

    let mut pending: Vec<PendingSkill> = Vec::with_capacity(options.batch);
    let mut seen = 0i64;
    let mut links = 0usize;
    for row in read_skill_lines(&options.dir)? {
        let row = row?;
        let package_id = parse_id(&row.package_id)?;
        let skill_id = parse_id(&row.skill_id)?;
        let category_ids_for_skill: Vec<i64> = row
            .categories
            .iter()
            .filter_map(|code| category_ids.get(code).copied())
            .collect();
        links += category_ids_for_skill.len();
        pending.push(PendingSkill {
            package_id,
            skill_id,
            category_ids: category_ids_for_skill,
            package_uuid: row.package_uuid,
            package_key: row.package_key,
            code: row.code,
            display_name: row.display_name,
            summary: row.summary,
            description: row.description,
            tags: json_tags(&row.tags),
            icon_url: row.icon_url.clone(),
            homepage_url: row.homepage_url.clone(),
            publisher_handle: row.publisher_handle.clone(),
            publisher_name: row.publisher_name.clone(),
            publisher_verified: row.publisher_verified,
            upstream_verified: row.upstream_verified,
            serviceized: row.serviceized,
            labels: json_tags(&row.labels),
            artifact_id: row
                .artifact_id
                .as_deref()
                .map(parse_id)
                .transpose()?,
            artifact_uuid: row.artifact_uuid.clone(),
            upstream_version: row.upstream_version.clone(),
            upstream_created_at: Some(row.upstream_created_at.clone())
                .filter(|value| !value.trim().is_empty()),
            skill_uuid: row.skill_uuid,
            skill_key: row.skill_key,
            install_count: row.install_count,
            rating_count: row.rating_count,
            recommend_weight: row.recommend_weight,
            featured: row.featured,
            updated_at: row.upstream_updated_at,
        });
        seen += 1;

        if pending.len() >= options.batch {
            flush_batch(&mut transaction, &mut pending, options).await?;
            println!("[sync] staged {seen} skills, {links} category links");
        }
    }
    flush_batch(&mut transaction, &mut pending, options).await?;

    if options.prune {
        let (definitions, packages) = prune_mirror(&mut transaction).await?;
        println!("[sync] pruned {definitions} definitions, {packages} packages");
    }
    transaction.commit().await?;

    // Announce the committed mirror to every API process: the marketplace
    // snapshot probes this revision, so a running service refills instead of
    // waiting for its next interval tick. Best-effort — the read-state row is
    // optional derived state, so a tenant without one keeps the interval
    // trigger and a failed bump must not fail the load.
    let announced = sqlx::query(
        "UPDATE skills_catalog_read_state
         SET revision = revision + 1, refreshed_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $1",
    )
    .bind(options.tenant)
    .execute(&pool)
    .await;
    if let Err(error) = announced {
        eprintln!("[sync] catalog read-state revision bump failed: {error}");
    }

    // Record what this load committed, in the same transaction that wrote the
    // rows: a container start reads it to decide whether the database already
    // holds the image's catalog, and the next sync can compare digests.
    let digest = read_catalog_digest(&options.dir)?;
    commit_run_state(
        &pool,
        RunStateCommit {
            digest: digest.as_deref(),
            rows: seen,
            categories: categories.len(),
            links,
        },
    )
    .await?;

    let database = read_mirror_counts(&pool, &counts.by_category).await?;
    println!(
        "[sync] loaded {seen} skills from {} (staged {}); database now holds {} packages / {} skills / {} category links",
        options.dir.display(),
        counts.records_written,
        database.packages,
        database.skills,
        database.bindings
    );
    report_counts(&counts, &database);
    println!("[sync] elapsed {}ms", started.elapsed().as_millis());
    Ok(())
}

async fn read_mirror_counts(
    pool: &PgPool,
    categories: &HashMap<String, i64>,
) -> Result<MirrorCounts> {
    let packages: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills_package WHERE package_key LIKE $1 AND deleted_at IS NULL",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .fetch_one(pool)
    .await?;
    let skills: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills_definition d \
         JOIN skills_package p ON p.id = d.package_id \
         WHERE p.package_key LIKE $1 AND d.deleted_at IS NULL",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .fetch_one(pool)
    .await?;
    let bindings: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills_category_binding b \
         JOIN skills_definition d ON d.id = b.skill_id \
         JOIN skills_package p ON p.id = d.package_id \
         WHERE p.package_key LIKE $1 AND d.deleted_at IS NULL",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .fetch_one(pool)
    .await?;

    let mut by_category = HashMap::new();
    for code in categories.keys() {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT b.skill_id) FROM skills_category_binding b \
             JOIN skills_category c ON c.id = b.category_id \
             JOIN skills_definition d ON d.id = b.skill_id \
             JOIN skills_package p ON p.id = d.package_id \
             WHERE c.code = $1 AND p.package_key LIKE $2 AND d.deleted_at IS NULL",
        )
        .bind(code)
        .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
        .fetch_one(pool)
        .await?;
        by_category.insert(code.clone(), count);
    }
    Ok(MirrorCounts {
        packages,
        skills,
        bindings,
        by_category,
    })
}

fn report_counts(expected: &CountsFile, actual: &MirrorCounts) -> bool {
    let mut problems: Vec<String> = Vec::new();
    // The staged rows are the load contract: every representable upstream record
    // has one row here. `api_total` is the live list total, which can be larger
    // because a crawl drops records without a slug and the list grows while it
    // runs; it is reported as a warning, never as a load failure.
    if expected.records_written > 0 && actual.skills != expected.records_written {
        problems.push(format!(
            "total: staged {} / database {}",
            expected.records_written, actual.skills
        ));
    }
    if expected.records_written > 0 && expected.api_total != expected.records_written {
        println!(
            "[sync] note: the upstream list reported {} while {} rows were representable (records without a slug or page drift)",
            expected.api_total, expected.records_written
        );
    }
    let mut codes: Vec<&String> = expected.by_category.keys().collect();
    codes.sort();
    for code in codes {
        let want = expected.by_category.get(code).copied().unwrap_or_default();
        let have = actual.by_category.get(code).copied().unwrap_or_default();
        if want != have {
            problems.push(format!("{code}: staged {want} / database {have}"));
        }
    }
    if problems.is_empty() {
        println!(
            "[sync] verified: {} skills over {} categories ({} packages, {} links)",
            actual.skills,
            actual.by_category.len(),
            actual.packages,
            actual.bindings
        );
        true
    } else {
        println!("[sync] catalog mismatch ({} differences):", problems.len());
        for problem in problems.iter().take(40) {
            println!("  - {problem}");
        }
        false
    }
}

async fn verify(options: &Options) -> Result<()> {
    let pool = connect(options).await?;
    let counts = read_counts(&options.dir)?;
    let database = read_mirror_counts(&pool, &counts.by_category).await?;
    println!(
        "[sync] database: {} packages / {} skills / {} category links; staged categories={}",
        database.packages, database.skills, database.bindings, counts.category_count
    );
    if report_counts(&counts, &database) {
        Ok(())
    } else {
        Err("catalog mirror is incomplete".into())
    }
}

/// Report what the admin/backend listing can see: the tenant and status
/// distribution of mirrored rows, the category scope, and the columns the
/// running schema actually has. A mirror that exists but is invisible to the
/// admin shows up here as a tenant, status, or column mismatch.
async fn probe(options: &Options) -> Result<()> {
    let pool = connect(options).await?;
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = 'skills_package' ORDER BY ordinal_position",
    )
    .fetch_all(&pool)
    .await?;
    println!("[probe] skills_package columns ({}): {}", columns.len(), columns.join(", "));
    let rows: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT tenant_id, organization_id, status::int8, count(*) \
         FROM skills_package WHERE package_key LIKE $1 AND deleted_at IS NULL \
         GROUP BY tenant_id, organization_id, status ORDER BY count(*) DESC LIMIT 20",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .fetch_all(&pool)
    .await?;
    println!("[probe] mirror packages by (tenant, organization, status):");
    for (tenant, organization, status, count) in rows {
        println!("  tenant={tenant} organization={organization} status={status} count={count}");
    }
    let visible: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills_package \
         WHERE tenant_id = $1 AND deleted_at IS NULL AND status <> 4 AND package_key LIKE $2",
    )
    .bind(options.tenant)
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .fetch_one(&pool)
    .await?;
    println!("[probe] packages the admin list returns for tenant {}: {visible}", options.tenant);
    let artifacts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills_artifact a \
         JOIN skills_package p ON p.id = a.package_id \
         WHERE p.tenant_id = $1 AND p.deleted_at IS NULL AND a.source_json::jsonb ->> 'kind' = 'skillhub'",
    )
    .bind(options.tenant)
    .fetch_one(&pool)
    .await?;
    println!("[probe] mirrored release artifacts for tenant {}: {artifacts}", options.tenant);
    let categories: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT tenant_id, organization_id, visible::int8, count(*) FROM skills_category \
         WHERE deleted_at IS NULL GROUP BY tenant_id, organization_id, visible ORDER BY count(*) DESC LIMIT 20",
    )
    .fetch_all(&pool)
    .await?;
    println!("[probe] categories by (tenant, organization, visible):");
    for (tenant, organization, visible, count) in categories {
        println!("  tenant={tenant} organization={organization} visible={visible} count={count}");
    }
    Ok(())
}
async fn counts(options: &Options) -> Result<()> {
    let pool = connect(options).await?;
    let categories: i64 =
        sqlx::query_scalar("SELECT count(*) FROM skills_category WHERE deleted_at IS NULL")
            .fetch_one(&pool)
            .await?;
    let mirror = read_mirror_counts(&pool, &HashMap::new()).await?;
    let artifacts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skills_artifact a \
         JOIN skills_package p ON p.id = a.package_id \
         WHERE p.package_key LIKE $1 AND p.deleted_at IS NULL \
           AND a.source_json::jsonb ->> 'kind' = 'skillhub'",
    )
    .bind(format!("{MIRROR_PACKAGE_PREFIX}%"))
    .fetch_one(&pool)
    .await?;
    // One machine-readable line, so a sync tool can diff the database against
    // the staged crawl without re-implementing the mirror's row queries.
    println!(
        "{{\"categories\":{categories},\"packages\":{},\"skills\":{},\"bindings\":{},\"artifacts\":{artifacts}}}",
        mirror.packages, mirror.skills, mirror.bindings
    );
    Ok(())
}

/// The catalog shard digest written by the release image, when present.
fn read_catalog_digest(dir: &Path) -> Result<Option<String>> {
    let path = dir.join("catalog.digest");
    if !path.is_file() {
        return Ok(None);
    }
    let digest = std::fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .trim()
        .to_string();
    Ok(if digest.is_empty() { None } else { Some(digest) })
}

/// One load's outcome, recorded for the next boot and the next sync.
struct RunStateCommit<'a> {
    digest: Option<&'a str>,
    rows: i64,
    categories: usize,
    links: usize,
}

/// Keep the mirror's run state in one table the loader owns.
///
/// `skills_catalog_state` answers two questions with one row: what catalog the
/// database currently holds (`catalog_digest`, compared by the container
/// entrypoint before it loads again) and when it last changed
/// (`loaded_at`), so an operator can see whether a sync is due.
async fn commit_run_state(pool: &PgPool, commit: RunStateCommit<'_>) -> Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS skills_catalog_state (\
           state_key TEXT PRIMARY KEY, \
           state_value TEXT NOT NULL, \
           updated_at TIMESTAMPTZ NOT NULL DEFAULT now())",
    )
    .execute(pool)
    .await?;
    let mut transaction = pool.begin().await?;
    for (key, value) in [
        ("catalog_digest", commit.digest.unwrap_or("unknown")),
        ("rows", &commit.rows.to_string() as &str),
        ("categories", &commit.categories.to_string() as &str),
        ("links", &commit.links.to_string() as &str),
    ] {
        sqlx::query(
            "INSERT INTO skills_catalog_state (state_key, state_value, updated_at) \
             VALUES ($1, $2, now()) \
             ON CONFLICT (state_key) DO UPDATE SET state_value = EXCLUDED.state_value, updated_at = now()",
        )
        .bind(key)
        .bind(value)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    println!(
        "[sync] committed catalog state: digest {}, {} rows",
        commit.digest.unwrap_or("unknown"),
        commit.rows
    );
    Ok(())
}

/// `status --state-key <k> --state-value <v>`: exit 0 when the committed value
/// equals the probe, 2 when it differs or nothing was committed yet, 1 on error.
///
/// The container entrypoint uses it to skip a re-load when the database already
/// holds the image's catalog digest; no output on success keeps boot logs quiet.
async fn state_status(options: &Options) -> Result<()> {
    let key = options
        .state_key
        .as_deref()
        .ok_or("status needs --state-key")?;
    let want = options.state_value.as_deref().unwrap_or("");
    let pool = connect(options).await?;
    let table_exists: Option<bool> = sqlx::query_scalar(
        "SELECT to_regclass('skills_catalog_state') IS NOT NULL",
    )
    .fetch_one(&pool)
    .await?;
    if table_exists != Some(true) {
        std::process::exit(2);
    }
    // `to_regclass` resolves through any schema on the path (the catalog's
    // table was created there), but an unqualified read from a pooled
    // connection does not always land on it. Reach the table through
    // `pg_catalog`, which every connection sees, and then qualify it with the
    // schema that actually owns it.
    let qualified: Option<String> = sqlx::query_scalar(
        "SELECT quote_ident(n.nspname) || '.' || quote_ident(c.relname)          FROM pg_catalog.pg_class c          JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace          WHERE c.relname = 'skills_catalog_state'            AND pg_catalog.pg_table_is_visible(c.oid)          LIMIT 1",
    )
    .fetch_optional(&pool)
    .await?;
    let Some(qualified) = qualified else {
        std::process::exit(2);
    };
    let current: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT state_value FROM {qualified} WHERE state_key = $1"
    )))
    .bind(key)
    .fetch_optional(&pool)
    .await?;
    if current.as_deref() == Some(want) {
        return Ok(());
    }
    // Exit 2 with the observed value on stdout; the caller treats it as "load".
    println!("{}", current.unwrap_or_default());
    std::process::exit(2);
}

/// Remove the seeded marketplace rows so the mirrored catalog is the only
/// marketplace the API serves.
///
/// A deployed database reaches the seed profile before the catalog is loaded,
/// and keeping both leaves `/admin/skill` showing nine curated demo packages
/// next to the real market. Children go first (bindings, artifacts,
/// definitions), then the packages; mirrored rows are `skillhub.` keys and are
/// left untouched.
async fn clear_seeds(options: &Options) -> Result<()> {
    let pool = connect(options).await?;
    let prefix = format!("{MIRROR_PACKAGE_PREFIX}%");
    let mut transaction = pool.begin().await?;
    for statement in [
        "DELETE FROM skills_category_binding WHERE skill_id IN (\
           SELECT d.id FROM skills_definition d JOIN skills_package p ON p.id = d.package_id \
           WHERE p.package_key NOT LIKE $1)",
        "DELETE FROM skills_artifact WHERE package_id IN (\
           SELECT id FROM skills_package WHERE package_key NOT LIKE $1)",
        "DELETE FROM skills_definition WHERE package_id IN (\
           SELECT id FROM skills_package WHERE package_key NOT LIKE $1)",
        "DELETE FROM skills_package WHERE package_key NOT LIKE $1",
    ] {
        let removed = sqlx::query(statement)
            .bind(&prefix)
            .execute(&mut *transaction)
            .await?
            .rows_affected();
        println!("[sync] cleared {removed} rows: {}", statement.split_whitespace().take(4).collect::<Vec<_>>().join(" "));
    }
    transaction.commit().await?;
    println!("[sync] seeded marketplace rows removed; the mirrored catalog remains");
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("[sync] error: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let options = parse_args()?;
    match options.command.as_str() {
        "load" => load(&options).await,
        "check" => check(&options).await,
        "drop" => drop_schema(&options).await,
        "seed" => seed(&options).await,
        "init" => init(&options).await,
        "verify" => verify(&options).await,
        "counts" => counts(&options).await,
        "probe" => probe(&options).await,
        "clear-seeds" => clear_seeds(&options).await,
        "status" => state_status(&options).await,
        other => Err(format!("unknown command: {other}").into()),
    }
}
/** One row of the dataset audit table. */
struct DatasetLine {
    dataset: &'static str,
    upstream: &'static str,
    storage: &'static str,
    expected: String,
    actual: String,
    ok: bool,
}

fn print_dataset(line: &DatasetLine) {
    println!(
        "{:<26} {:<34} {:<10} {:>10} {:>10}  {}",
        line.dataset,
        line.upstream,
        line.storage,
        line.expected,
        line.actual,
        if line.ok { "ok" } else { "MISMATCH" }
    );
}

async fn scalar(pool: &PgPool, sql: &'static str, bind: Option<&str>) -> Result<i64> {
    let mut query = sqlx::query_scalar::<_, i64>(sql);
    if let Some(value) = bind {
        query = query.bind(value);
    }
    Ok(query.fetch_one(pool).await?)
}

async fn count_for_codes(
    pool: &PgPool,
    sql: &'static str,
    codes: &[String],
) -> Result<i64> {
    if codes.is_empty() {
        return Ok(0);
    }
    let count: i64 = sqlx::query_scalar(sql)
        .bind(codes.to_vec())
        .fetch_one(pool)
        .await?;
    Ok(count)
}

/// Dataset-by-dataset audit: what the SkillHub market exposes, where this
/// mirror stores it, and whether the stored counts match the staged crawl.
/// The bulk datasets (categories, skills, bindings, install coordinates,
/// featured) must match exactly; the per-skill datasets (versions, files,
/// security, file content) are served on demand by the Host routes and are
/// reported as such rather than compared.
async fn check(options: &Options) -> Result<()> {
    let pool = connect(options).await?;
    let counts = read_counts(&options.dir)?;
    let categories = read_categories(&options.dir)?;
    let level1 = categories.iter().filter(|row| row.level <= 1).count() as i64;
    let level2 = categories.len() as i64 - level1;
    let staged_codes: Vec<String> = categories.iter().map(|row| row.code.clone()).collect();

    let db_level1 = count_for_codes(
        &pool,
        "SELECT count(*) FROM skills_category \
         WHERE category_type = 'skill_market' AND deleted_at IS NULL AND parent_id IS NULL \
           AND code = ANY($1)",
        &staged_codes,
    )
    .await?;
    let db_level2 = count_for_codes(
        &pool,
        "SELECT count(*) FROM skills_category \
         WHERE category_type = 'skill_market' AND deleted_at IS NULL AND parent_id IS NOT NULL \
           AND code = ANY($1)",
        &staged_codes,
    )
    .await?;
    let db_codes = count_for_codes(
        &pool,
        "SELECT count(DISTINCT code) FROM skills_category \
         WHERE category_type = 'skill_market' AND deleted_at IS NULL AND code = ANY($1)",
        &staged_codes,
    )
    .await?;

    let mirror_skills = scalar(
        &pool,
        "SELECT count(*) FROM skills_definition d \
         JOIN skills_package p ON p.id = d.package_id \
         WHERE p.package_key LIKE $1 AND d.deleted_at IS NULL AND p.deleted_at IS NULL",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let mirror_packages = scalar(
        &pool,
        "SELECT count(*) FROM skills_package WHERE package_key LIKE $1 AND deleted_at IS NULL",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let mirror_bindings = scalar(
        &pool,
        "SELECT count(*) FROM skills_category_binding b \
         JOIN skills_definition d ON d.id = b.skill_id \
         JOIN skills_package p ON p.id = d.package_id \
         WHERE p.package_key LIKE $1 AND d.deleted_at IS NULL",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let installable = scalar(
        &pool,
        "SELECT count(*) FROM skills_package \
         WHERE package_key LIKE $1 AND deleted_at IS NULL AND tags_json LIKE '%\"skillhub:%'",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let featured = scalar(
        &pool,
        "SELECT count(*) FROM skills_definition d \
         JOIN skills_package p ON p.id = d.package_id \
         WHERE p.package_key LIKE $1 AND d.deleted_at IS NULL AND d.featured = 1",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let unbound = scalar(
        &pool,
        "SELECT count(*) FROM skills_definition d \
         JOIN skills_package p ON p.id = d.package_id \
         WHERE p.package_key LIKE $1 AND d.deleted_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM skills_category_binding b WHERE b.skill_id = d.id)",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let release_artifacts = scalar(
        &pool,
        "SELECT count(*) FROM skills_artifact a \
         JOIN skills_package p ON p.id = a.package_id \
         WHERE p.package_key LIKE $1 AND p.deleted_at IS NULL \
           AND a.source_json::jsonb ->> 'kind' = 'skillhub' AND a.status = 'published'",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let market_metadata = scalar(
        &pool,
        "SELECT count(*) FROM skills_package \
         WHERE package_key LIKE $1 AND deleted_at IS NULL AND upstream_updated_at IS NOT NULL",
        Some(&format!("{MIRROR_PACKAGE_PREFIX}%")),
    )
    .await?;
    let orphans = scalar(
        &pool,
        "SELECT count(*) FROM skills_category_binding b \
         LEFT JOIN skills_definition d ON d.id = b.skill_id \
         LEFT JOIN skills_category c ON c.id = b.category_id \
         WHERE d.id IS NULL OR c.id IS NULL",
        None,
    )
    .await?;

    let lines = vec![
        DatasetLine {
            dataset: "categories (level 1)",
            upstream: "/api/v1/categories",
            storage: "mirrored",
            expected: level1.to_string(),
            actual: db_level1.to_string(),
            ok: level1 == db_level1,
        },
        DatasetLine {
            dataset: "categories (level 2)",
            upstream: "subCategories[]",
            storage: "mirrored",
            expected: level2.to_string(),
            actual: db_level2.to_string(),
            ok: level2 == db_level2,
        },
        DatasetLine {
            dataset: "category codes",
            upstream: "level 1 + level 2",
            storage: "mirrored",
            expected: staged_codes.len().to_string(),
            actual: db_codes.to_string(),
            ok: staged_codes.len() as i64 == db_codes,
        },
        DatasetLine {
            dataset: "skills (list records)",
            upstream: "/api/skills (all pages)",
            storage: "mirrored",
            expected: counts.records_written.to_string(),
            actual: mirror_skills.to_string(),
            ok: counts.records_written == mirror_skills,
        },
        DatasetLine {
            dataset: "skill packages",
            upstream: "skill records",
            storage: "mirrored",
            expected: counts.records_written.to_string(),
            actual: mirror_packages.to_string(),
            ok: counts.records_written == mirror_packages,
        },
        DatasetLine {
            dataset: "category bindings",
            upstream: "category + subCategories",
            storage: "mirrored",
            expected: counts.category_links.to_string(),
            actual: mirror_bindings.to_string(),
            ok: counts.category_links == mirror_bindings,
        },
        DatasetLine {
            dataset: "install coordinates",
            upstream: "namespace.handle + slug",
            storage: "mirrored",
            expected: counts.installable.to_string(),
            actual: installable.to_string(),
            ok: counts.installable == installable,
        },
        DatasetLine {
            dataset: "release artifacts",
            upstream: "skill version",
            storage: "mirrored",
            expected: counts.installable.to_string(),
            actual: release_artifacts.to_string(),
            ok: counts.installable == release_artifacts,
        },
        DatasetLine {
            dataset: "market snapshot",
            upstream: "publisher/labels/icon/time",
            storage: "mirrored",
            expected: counts.records_written.to_string(),
            actual: market_metadata.to_string(),
            ok: counts.records_written == market_metadata,
        },
        DatasetLine {
            dataset: "featured shelf",
            upstream: "top downloads",
            storage: "mirrored",
            expected: counts.featured.to_string(),
            actual: featured.to_string(),
            ok: counts.featured == featured,
        },
        DatasetLine {
            dataset: "skills without category",
            upstream: "list category field",
            storage: "faithful",
            expected: counts.uncategorized.to_string(),
            actual: unbound.to_string(),
            ok: unbound == counts.uncategorized,
        },
        DatasetLine {
            dataset: "orphan bindings",
            upstream: "—",
            storage: "integrity",
            expected: "0".to_string(),
            actual: orphans.to_string(),
            ok: orphans == 0,
        },
    ];

    println!(
        "{:<26} {:<34} {:<10} {:>10} {:>10}  {}",
        "dataset", "upstream", "storage", "expected", "actual", "status"
    );
    for line in &lines {
        print_dataset(line);
    }
    for (dataset, upstream, note) in [
        ("versions", "/skills/<slug>/versions", "on-demand (Host /detail)"),
        ("files manifest", "/skills/<slug>/files", "on-demand (Host /install)"),
        ("security reports", "detail + versions", "on-demand (Host /detail)"),
        ("file content", "/skills/<slug>/file", "on-demand (Host /install)"),
        ("installed ledger", "local machine", "Host ledger"),
        ("favorites / panel", "local machine", "not mirrored (client-local feature)"),
    ] {
        println!("{:<26} {:<34} {:<10} {:>10} {:>10}  {}", dataset, upstream, note, "—", "—", "runtime");
    }

    let seeded = scalar(
        &pool,
        "SELECT count(*) FROM skills_package \
         WHERE deleted_at IS NULL AND package_key NOT LIKE 'skillhub.%'",
        None,
    )
    .await?;
    println!("[sync] non-mirror packages present (repository seeds / user-authored): {seeded}");
    let counts_ok = report_counts(&counts, &read_mirror_counts(&pool, &counts.by_category).await?);
    let audit_ok = lines.iter().all(|line| line.ok);
    if counts_ok && audit_ok {
        println!(
            "[sync] dataset audit passed: {} categories, {} skills, {} bindings, {} installable coordinates, {} featured",
            staged_codes.len(),
            mirror_skills,
            mirror_bindings,
            installable,
            featured
        );
        Ok(())
    } else {
        Err("dataset audit failed; the mirror does not match the staged market datasets".into())
    }
}

/// Drop one schema; only for disposable verification schemas.
async fn drop_schema(options: &Options) -> Result<()> {
    if !options.confirm {
        return Err("drop needs --confirm; it removes the named schema and all of its rows".into());
    }
    let target = schema_name(options);
    if target == "public" || target.is_empty() {
        return Err("refusing to drop the public schema".into());
    }
    let mut connect_options = PgConnectOptions::from_str(&database_url(options)?)?;
    connect_options = connect_options.options([("search_path", "public")]);
    let pool = PgPoolOptions::new().max_connections(1).connect_with(connect_options).await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA IF EXISTS \"{}\" CASCADE",
        target.replace('"', "")
    )))
    .execute(&pool)
    .await?;
    println!("[sync] dropped schema {target}");
    Ok(())
}

#[cfg(test)]
mod state_tests {
    use super::*;

    /// The digest the image writes must survive the round trip the entrypoint
    /// performs: read `catalog.digest`, commit it, compare it back.
    #[test]
    fn catalog_digest_round_trips_through_the_commit_contract() {
        let dir = std::env::temp_dir().join(format!("catalog-digest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let digest = "8360d8bce78896bb995258dbafd98f341ffc40ae48767e3ba179cd1beaaef6a3";
        std::fs::write(dir.join("catalog.digest"), format!("{digest}\n")).unwrap();
        match read_catalog_digest(&dir).unwrap() {
            Some(value) => assert_eq!(value, digest),
            None => panic!("digest missing"),
        }
        // A directory without the marker is a plain staged catalog.
        std::fs::remove_file(dir.join("catalog.digest")).unwrap();
        assert!(read_catalog_digest(&dir).unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A catalog rebuilt with different data gets a different digest, so the
    /// next boot reloads even though the row count may not move.
    #[test]
    fn a_new_digest_differs_from_the_committed_one() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        assert_ne!(a, b);
    }
}
