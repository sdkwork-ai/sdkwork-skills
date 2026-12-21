# Skills Database

Owner: skills-platform

The Skills module is the single write authority for Skill packages, marketplace
entries, immutable artifacts, capabilities, installations, assets, and actions.
The pre-launch authoritative-server baseline targets PostgreSQL and contains
exactly the ten tables below. Skills does not own a client-local database.

## Tables

| Table | Purpose |
| --- | --- |
| `skills_category` | Tenant or organization taxonomy with IAM permission binding |
| `skills_package` | Package identity, ownership, lifecycle, and visibility |
| `skills_definition` | Marketplace publication and review state for one package |
| `skills_category_binding` | Normalized Skill-to-category relationship |
| `skills_capability` | Governed capability dictionary and risk level |
| `skills_artifact` | Immutable versioned release metadata and structured artifact source (Drive archive, Drive directory, Git repository, or archive uploaded to this service) |
| `skills_artifact_capability` | Normalized artifact-to-capability relationship |
| `skills_installation` | Exact artifact installed for an IAM user/organization or Agents project/agent |
| `skills_asset` | Skill, package, or artifact media references |
| `skills_action` | User download, favorite, rating, and view events |

Packages never store a latest-artifact projection. Installation commands select
an explicit published `artifact_id`. Each installation stores the stable
`package_id` slot and selected immutable artifact; `skill_id` is derived through
the package's one-to-one marketplace entry and is not duplicated in the table.
The database enforces that the artifact belongs to the package. Categories and
capabilities use binding tables; there are no JSON authority lists, shadow
tables, synchronized copies, or latest-version projections.

`skills_package.allowed_role_codes` is the only role-assignment list: a JSON
array of IAM role codes allowed to see and install the package. An empty array
is the default and means every role. It is authored through the backend package
management API and never through the self-service package path.

## Market snapshot

A mirrored marketplace package also carries the upstream facts the catalog
shows. They are package identity and presentation state, not a release
projection:

| Column | Meaning |
| --- | --- |
| `icon_url`, `homepage_url` | upstream artwork and landing page |
| `publisher_handle`, `publisher_name`, `publisher_verified` | publishing organization and its verification mark |
| `upstream_verified`, `serviceized` | upstream's own package verification and hosted-service flags |
| `labels_json` | upstream display labels (`["requires_api_key=false"]`); a JSON array, never an authority list |
| `upstream_created_at`, `upstream_updated_at` | upstream publication and last-update instants |

A mirrored release is an immutable `skills_artifact` row whose
`source_json.kind` is `skillhub` (`namespace`, `slug`, `version`), with
`version_label` holding the upstream version, `status = 'published'`, and
`published_at` the upstream update instant. Packages still store no latest
version: readers select the artifact row they mean. These columns and the
`skillhub` source kind are introduced by
`database/migrations/postgres/0006_skills_market_snapshot.up.sql` and are part
of the baseline for fresh installations.

## Role assignment

| Column | Default | Meaning |
| --- | --- | --- |
| `skills_package.allowed_role_codes` | `[]` | IAM role codes allowed to see the package; `[]` = every role |

Role codes follow `^[a-z][a-z0-9_.-]{0,127}$` and are stored normalized
(trimmed, de-duplicated, sorted) by the application. A GIN index serves future
role-membership filtering without a table scan.

## Artifact Sources

`skills_artifact.source_json` is the artifact source authority and stores one
discriminated descriptor:

| `kind` | Fields | Meaning |
| --- | --- | --- |
| `drive_file` | `driveUri`, `checksumSha256`, optional `sizeBytes` | Archive uploaded to sdkwork-drive |
| `drive_directory` | `driveUri` | Existing sdkwork-drive folder; no archive checksum |
| `git` | `repositoryUrl`, `repositoryPath`, optional `gitRef` | Path inside an https Git repository |
| `upload` | `storageKey`, `checksumSha256`, `sizeBytes` | ZIP uploaded through the Skills App API or the Backend API and stored by this service |

An `upload` source fixes the package release to the stored archive bytes:
`storageKey` is the archive's lowercase SHA-256 followed by `.zip`, a bare
file name under the service's configured archive root. The kind is widened
onto `skills_artifact.source_json` by
`database/migrations/postgres/0009_skills_upload_artifact_source.up.sql` and is
part of the baseline for fresh installations. The App API stores the archive
and creates the package in one call (`skillPackages.upload`); the Backend API
stores it first (`skillPackages.uploadArchive`, content-addressed and
idempotent) and the admin form then attaches the returned descriptor to the
package it creates. Both surfaces share the same store, and artifact
creation on either surface rejects an `upload` source whose bytes were never
stored.

The legacy `artifact_ref`, `checksum_sha256`, and `size_bytes` columns remain
nullable for pre-`source_json` compatibility (directory and Git sources leave
them NULL). For archive-backed sources a new write populates them from the
descriptor — `artifact_ref` carries the upload `storageKey` — and migration
`0013_skills_artifact_source_integrity` backfills existing rows and pins the
agreement in `ck_skills_artifact_upload_source` /
`ck_skills_artifact_drive_file_source` (key format, checksum equality, and
the 10 MiB upload bound). Every read path still uses the structured source.

Artifact lifecycle timestamps form a database-checked state machine: drafts
have no publication timestamps, published artifacts have `published_at`, and
yanked artifacts have ordered `published_at` and `yanked_at` values. Every
asset belongs to exactly one Skill, package, or artifact.

## Isolation And Concurrency

- Every repository query is tenant-scoped; organization and user visibility are
  applied before pagination.
- Identifiers come from the process-shared Snowflake allocator.
- Mutable aggregates use optimistic `version` checks and soft deletion.
- The active installation uniqueness boundary is tenant, organization,
  subject, and package. Atomic conflict handling serializes concurrent install
  requests and increments marketplace `install_count` only for the first row.
- Filtering, ordering, total counting, and pagination execute in SQL.
- PostgreSQL is the only authoritative Skills engine; server startup fails
  closed for any other configured engine.

## Category Permissions

Each `skills_category.permission_code` defines the IAM permission required to
manage packages in that category. Global permissions are declared in
`specs/iam.module.manifest.json`:

- `skills.categories.manage`: manage category taxonomy.
- `skills.packages.manage`: manage packages and artifacts.
- `skills.marketplace.read`: read the marketplace and installable artifacts.
- `skills.packages.install`: install an exact published artifact for an
  authorized subject.

## Verification

```bash
pnpm db:materialize:contract
pnpm db:validate
pnpm db:plan
```

## Initialization State

This module is in initialization state for greenfield deployments:

1. `database/ddl/baseline/postgres/0001_skills_baseline.sql` is the full
   system-of-record DDL.
2. `database/migrations/postgres/` is reserved for post-GA incremental schema
   changes only.
3. No legacy Skills schema is bootstrapped or copied into this module.
4. Run `pnpm db:drift:check` before release.

The SkillHub marketplace catalog is not seed data: after migrations and seeds,
load it with the catalog sync tool described in `scripts/skillhub/README.md`.
`pnpm skills:catalog:init` builds it into a fresh database, `pnpm skills:catalog:update`
refreshes an existing one in a new crawl pass, and `pnpm skills:catalog:status` reports
whether the mirror still matches the live market (exit `2` when it drifted).

## Initialization state

This module is in **initialization state** for greenfield deployments:

1. **Baseline** — `database/ddl/baseline/{engine}/0001_skills_baseline.sql` contains the full DDL snapshot.
2. **Migrations** — `database/migrations/{engine}/` is reserved for post-GA incremental schema changes only. It is intentionally empty at initialization.
3. **Drift** — run `pnpm db:drift:check` before release.

## Commands

```bash
pnpm run db:validate
pnpm run db:materialize:contract
pnpm run db:plan
pnpm run db:init
pnpm run db:migrate
pnpm run db:seed
pnpm run db:status
pnpm run db:drift:check
```
