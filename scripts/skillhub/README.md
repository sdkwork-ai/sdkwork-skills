# SkillHub catalog mirror

The SDKWork skills catalog is seeded from SkillHub, the upstream marketplace the
DSH `skill-market` plugin browses. Two pieces build that mirror and prove it is
complete:

| Piece | Role |
| --- | --- |
| `fetch-catalog.mjs` | Fetches the whole upstream catalog (categories, every skill) into staged NDJSON. |
| `crates/sdkwork-skills-catalog-sync` | Loads the stage into `skills_category`, `skills_package`, `skills_definition`, `skills_category_binding` and verifies the row counts. |

## Why a mirror instead of a live proxy

SkillHub has no CORS headers, so no browser can query it directly, and the
SDKWork Skills API is the single source its clients read. Mirroring the catalog
gives the SDKWork store the same shelf as SkillHub without depending on a
per-request proxy, and it lets the catalog be copied to staging or an offline
environment. Install still downloads the skill's real files from SkillHub; the
mirror carries metadata only.

## Database initialization

A fresh SDKWork Skills database is initialized in two layers, and the mirror is
the second one:

```sh
# 1 + 2 + 3 in one command: schema baseline, repository seeds, the SkillHub
# mirror, then the dataset audit. Reuses staged pages, so only the missing
# pages are fetched.
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:init
```

That is the regression path for "a fresh database holds the aligned market
data": `init` applies `database/ddl/baseline/postgres/0001_skills_baseline.sql`,
then every `database/migrations/postgres/*.up.sql` (the market-snapshot upgrade
is `0006_skills_market_snapshot`), then the `standard` seed profile
(`database/seeds/seed.manifest.json`), then loads the staged catalog, then runs
`check`. A database that the service initializes itself (migrations + seeds on
boot) only needs the mirror layer:

```sh
# Rebuild the mirror after a reset, keeping the existing schema and seeds
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:sync -- --skip-fetch

# Audit every mirrored dataset and the integrity rules
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:check
```

`skills:catalog:sync` runs fetch → migrate → load → check and is idempotent; `--reset`
replaces the mirror rows (needed when keys or ids change), and `--init` runs the
full initialization above. Seeds never truncate (the seed security gate forbids
it) and the mirror owns its own id range, so the two layers coexist in either
order.

### Deployment and installation

A deployed gateway holds **only** the seed profile unless the mirror is loaded:
migrations create the schema and seeds write nine marketplace packages, so
`/admin/skill` shows nine records even though `SDKWORK_SKILLS_APP_ROOT` and the
skills migrations are in the image. Initialization and the market data are two
separate steps, and the second one needs a launcher.

#### The catalog ships inside the gateway image

The release image carries the catalog, so a deploy fills the marketplace without
a workstation: `scripts/build-api-cloud-gateway-container.mjs` stages the built
bundle into `database-modules/sdkwork-skills/database/catalog`, copies the
compiled loader (`sdkwork-skills-catalog-sync`) into `bin/`, and the container
entrypoint loads it right after `--migrate-databases`.

```sh
pnpm skills:catalog:bundle            # in sdkwork-skills: baseline + seeds + shard + digest
pnpm build:container           # in sdkwork-api-cloud-gateway: catalog lands in the image
```

A container start loads the catalog only when the database does not already
hold it. The loader commits the shard digest to `skills_catalog_state` in the
same transaction as the rows, and the entrypoint asks
`sdkwork-skills-catalog-sync status --state-key skills_catalog_state
--state-value <image digest>` (exit `0` = committed, `2` = load). Restarting an
unchanged image costs one small query; an image built from a newer catalog, or a
catalog rebuilt with new data, syncs on its first boot.

`load` is an upsert keyed by the upstream identity and `--prune` retires rows
the catalog no longer lists, so every load converges on the shipped catalog no
matter how often it runs. To refresh the market deliberately:

```sh
node scripts/skillhub/check-upstream.mjs --record   # did upstream move? (exit 2)
SDKWORK_SKILLS_CATALOG_SYNC=true bin/docker-image.sh build   # sync, stage, ship
pnpm skills:catalog:update -- --pages 50                 # quick partial refresh
pnpm skills:catalog:update                              # full refresh
```

Controls: `SDKWORK_SKILLS_CATALOG_LOAD_ON_BOOT=false` skips the boot load,
`SDKWORK_SKILLS_CATALOG_FORCE_RELOAD=true` loads even when the digest matches,
and `SDKWORK_SKILLS_CATALOG_REQUIRE=true` fails the boot when the image has no
catalog.


#### Why production showed nine packages

The production schema is complete — `ops_schema_migration_history` lists
`skills` 0001…0006, including `0006_skills_market_snapshot` — and the catalog is
mirrored, yet `skills_package` held only the nine seeded `agents-*` rows and
`skills_artifact` was empty. Three separate facts caused that:

1. **The image carries no market data.** It ships the schema module
   (`database-modules/sdkwork-skills`) and the seed SQL, never the mirrored
   catalog, so nothing at deploy time can write 247k packages.
2. **The deploy never loads the catalog.** `deploy.sh` starts the containers and
   waits for health; the entrypoint migration only applies the seed profile.
   `skillhub-catalog-sync` is a developer tool, not part of the release, and no
   step invokes it.
3. **`MIGRATE_ON_START` was false**, so even that seed step was skipped on the
   deploy that carried it; the entrypoint bootstrap phase does not touch skills.

The data was therefore **never shipped**, not filtered by the API: the
`/admin/skill` list renders exactly what the database holds.

#### Bring production to the full market

```sh
# 1. Build the portable bundle (baseline + seeds + one gzipped catalog shard)
pnpm skills:catalog:bundle

# 2. Ship it to the gateway host
pnpm skills:catalog:publish          # tarball -> /opt/deploy/.../bundle/skills-catalog

# 3. Load it into the deployed schema and verify (on the host)
SDKWORK_DATABASE_URL=postgres://… SDKWORK_DATABASE_SCHEMA=sdkwork_ai_prod \
  bash scripts/skillhub/prod-load-catalog.sh
```

`prod-load-catalog.sh` applies the baseline only when the tables are missing,
applies the module migrations (`--migrations` from the image), loads the catalog
shard, seeds, prunes rows the catalog no longer lists, then runs the dataset
audit and prints the counts. It is idempotent, so it is safe on every deploy.

Drop the seeded demo packages once the mirror is loaded, so the market is the
only marketplace the API serves:

```sh
SDKWORK_DATABASE_URL=postgres://… SDKWORK_DATABASE_SCHEMA=sdkwork_ai_prod pnpm skills:catalog:clear-seeds
```

#### Verify the deployed view
`status` compares the staged catalog, the database, the live upstream total, and
the gateway's own list route; a database that matches but a route that returns a
different total points at the API layer, not the data.

Installation is not complete until the market data is written: a database that
has only run migrations and seeds holds nine seeded packages and no catalog.
The deploy step is the same job the initialization path runs, exposed on its
own:

```sh
# Installation / upgrade step: schema upgrade, mirror upsert, audit, and the
# admin-visibility report. Idempotent; safe to run on every deploy.
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:deploy
```

`skills:catalog:deploy` (an `update` that reuses the staged pages) applies pending
migrations, upserts packages/categories/bindings, writes one `skills_artifact`
row per installable release, refreshes the market snapshot columns, then fails
the deploy when any dataset or integrity rule does not match. Because the audit
is part of the job, a deploy cannot silently ship an empty skills:catalog: `check`
compares the database against `counts.json` and exits non-zero on any shortfall.
Gate the deploy on `pnpm skills:catalog:status` to fail when the staged pages are older
than the live list beyond the drift window; run `pnpm skills:catalog:update` (full) to
refresh them before deploying.

The mirror owns `skillhub.` package keys and the deterministic id range
`4e15…`; every run is an upsert keyed by `(tenant_id, organization_id,
package_key)`, so re-running on a deployed database updates rows in place. Set
`SDKWORK_SKILLS_TENANT_ID` / `SDKWORK_SKILLS_ORGANIZATION_ID` to the tenant the
admin app authenticates as (defaults `100001` / `0`, the seeded scope).

### Dataset coverage

`skills:catalog:check` prints the dataset matrix it audits:

| Dataset | Upstream | Storage | Check |
| --- | --- | --- | --- |
| categories (level 1 / level 2) | `/api/v1/categories`, `subCategories[]` | mirrored | exact count, every staged code present |
| skills (list records) | `/api/skills` (all pages) | mirrored | exact count vs staged rows |
| skill packages | list records | mirrored | 1:1 with skills |
| category bindings | `category` + `subCategories[].key` | mirrored | exact link count |
| install coordinates | `namespace.handle` + `slug` | mirrored tag `skillhub:<handle>/<slug>` | exact count of installable records |
| featured shelf | top downloads | mirrored | exact count |
| uncategorized records | list `category` field | faithful | DB rows without a binding equal staged records |
| orphan bindings | — | integrity | must be 0 |
| versions / files / security / file content | per-skill endpoints | on demand (Host routes) | not bulk-copied: 244k skills × N requests |
| installed ledger | local machine | Host ledger | runtime |
| favorites / panel state | local machine | not mirrored | client-local feature |

Per-skill datasets are intentionally not bulk-copied: fetching versions, files
and security reports for ~244k records would take hundreds of thousands of
requests. The Host half
(`@deepseek-ai/dsh-sdkwork-skillhub`) reads them on demand for the detail drawer
and verifies every installed file against the upstream manifest.

## Run

```sh
# Is the mirror aligned? One upstream request, exit 2 when it drifted.
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:status

# Pull the current upstream catalog into a new crawl pass, migrate, load, audit.
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:update

# Fast top-of-list refresh (partial; skips the coverage gate, run a full update later)
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:update -- --pages 50

# Initialization (schema baseline + seeds + mirror) and its audit
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:init

# Re-run the audit against the staged counts
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:check

# Layer by layer
pnpm skills:catalog:fetch -- --out var/skillhub-catalog --pass p1 --rps 3
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:load
SDKWORK_DATABASE_URL=postgresql://… pnpm skills:catalog:verify
```

`SDKWORK_DATABASE_SCHEMA` (default `public`) selects the schema; `SDKWORK_SKILLS_TENANT_ID`
(default `100001`) sets the tenant every mirrored row belongs to. The loader's
`init` command applies the baseline, every migration, the `standard` seed
profile, the mirror and the audit in that order; `load --migrate` upgrades an
existing schema; `seed` applies only the profile; `drop --confirm` removes a
disposable schema used for initialization regression tests.

### Keeping the mirror current

`scripts/skillhub/sync.mjs` is the tool to call whenever the upstream market
changes. It has three commands and never depends on a previous run's state:

```
node scripts/skillhub/sync.mjs status      # staged vs database vs live upstream
node scripts/skillhub/sync.mjs update      # new pass → migrate → load → audit
node scripts/skillhub/sync.mjs init        # build a database from scratch
node scripts/skillhub/sync.mjs bootstrap   # make any database complete (idempotent)
```

- **`status`** reads `counts.json`, the database (`counts` command) and one
  upstream request (`pageSize=1`), then prints the three counts and a verdict.
  It exits `0` when aligned, `2` when the mirror drifted, and `1` on an error, so
  a deploy script or a scheduler can gate on it: `pnpm skills:catalog:status`.
- **`update`** crawls into a **new pass** (`p3`, `p4`, … — passes are never
  overwritten), applies pending migrations, upserts the mirror, and runs the
  dataset audit. A full update also prunes packages the upstream no longer
  lists (their category edges and release artifacts go with them); a partial
  refresh never prunes. It records the run in
  `var/skillhub-catalog/state.json`
  (`updatedAt`, pass, mode, counts) and keeps the newest two passes by default
  (`--keep-passes`), so repeated updates stay bounded on disk.
- **`bootstrap`** is the completeness gate to call after `db:init` or any
  deploy: it initializes an empty database, loads the staged catalog into a
  migrated one, and is a no-op (exit `0`) when the mirror already matches. It
  never crawls unless there is no staged catalog at all.
- **Partial refresh** (`--pages N`) re-reads only the first N pages of the
  list — cheap enough to run often — and skips the coverage gate because a
  partial stage is expected to trail the upstream total. Run a full `update`
  afterwards to close the gap.
- Every write is an idempotent upsert keyed by the upstream identity, so
  calling `update` at any time (after a market release, from a cron, or by hand)
  is safe; a failed run leaves the previous rows untouched and can be re-run.

The transform reads passes **newest first**, so a refreshed pass overrides an
older record instead of leaving a stale copy, and `counts.json` records the
totals the audit needs. `--json` prints the status verdict as JSON.

### Fetching the whole catalog

SkillHub reports ~244k published skills and rate-limits bursts with `429` plus
`Retry-After`. The crawler therefore paces requests (default 3/s) and stages
**one file per page** under `raw-pages/<pass>/page-NNNNNN.ndjson`:

- A re-run skips pages it already has, so an interrupted crawl continues where
  it stopped; `--refresh` clears the pass directory first.
- A later pass (`--pass p3`) merges with earlier ones when the transform reads
  `raw-pages/**`, newest first. Passes exist because the list is sorted by a
  live score: a long crawl sees records drift between pages, so one pass can
  miss a record at a page edge. The transform dedupes by `namespace/slug`, so
  repeated records collapse and a record seen in a newer pass wins over an older
  copy.
- A page is written atomically (tmp file + rename), so a crash never leaves a
  partial page the resume would trust.

The staged counts and the upstream totals are printed at every stage.
`--verify-live` compares the staged snapshot with the current upstream totals
and reports how much the live catalog moved.

### Completeness

`counts.json` records what the crawl promised (`apiTotal`), what it staged
(`recordsWritten`), and the totals the audit needs (`installable`,
`categoryLinks`, `uncategorized`, per-category counts). Two gates use them:

- `load` compares the database with the staged rows and fails when they differ,
  so a broken or partial load cannot pass for a complete mirror.
- `check` prints the dataset matrix above and fails when any mirrored dataset
  or integrity rule does not match.

```
[sync] dataset audit passed: 109 categories, 244563 skills, 672156 bindings, 243981 installable coordinates, 24 featured
```

The upstream total moves while a crawl is running (a few rows per minute) and
records without an owner or slug cannot be represented, so the fetch stage
reports the unique-row count against the start/end totals instead of demanding
an exact match; the drift window is `--tolerance` (default 400). Run another
pass when the unique count falls short of it. `skipped` counts records the
upstream list returned without a slug; `uncategorized` counts records whose
`category` is empty or unknown — both are reported, not hidden.

## What is mirrored

| Upstream | Row |
| --- | --- |
| `/api/v1/categories` level 1 | `skills_category` (`category_type = 'skill_market'`, `sort_weight = sortOrder`, `visible/status` from `active`) |
| `subCategories[]` seen in skill records | `skills_category` level 2 (`parent_id` = its level-1 category) |
| skill record | `skills_package` (display copy, tags, status 1, visibility 3) + `skills_definition` (`install_count = downloads`, `rating_count = stars`, `recommend_weight = downloads`, top 24 by downloads `featured = 1`) |
| market snapshot | `skills_package` columns `icon_url`, `homepage_url`, `publisher_handle/name/verified`, `upstream_verified`, `serviceized`, `labels_json`, `upstream_created_at`, `upstream_updated_at` |
| published release (`version`) | one `skills_artifact` row per installable record: `version_label = version`, `source_json = {kind:'skillhub', namespace, slug, version}`, `status = 'published'`, `published_at = updated_at` |
| upstream install coordinate | one internal tag `skillhub:<handle>/<slug>` on installable records; the Skills page reads it back to install the record locally |
| `category` + `subCategories[].key` | `skills_category_binding` |

Ids are deterministic hashes of the upstream identity, so re-running the load
updates rows instead of duplicating them. Mirrored packages carry the
`skillhub.` key prefix, definitions the `skill.` key prefix, and release
artifacts the `art.sh.` uuid prefix; `--prune` soft-deletes mirror rows a later
crawl no longer lists and never touches seeded or user-authored records.

The staged `/api/skills` page size is capped by upstream at 100; the crawler
requests 100 per page.

## Notes

- `var/` is ignored by git: raw pages, transformed rows and counts are build
  artefacts, not source.
- The transform sanitises every upstream identity into the module's `skill_key`
  grammar (`^skill\.[a-z0-9_-]+(\.[a-z0-9_-]+)*$`); case-folding collisions get
  a stable hash suffix, decided for the whole group so it cannot depend on page
  order.
- `upstreamVersion` is stored on the `skills_artifact` row and repeated in the
  installed-skill ledger, so the admin artifacts view and a local install agree
  on the release they mean.
