# PostgreSQL migrations

Add versioned SQL files using `{version}_{name}.up.sql` and optional `{version}_{name}.down.sql`.

- `0001_organization_id_not_null` enforces the `organization_id NOT NULL DEFAULT 0` standard.
- `0002_skill_package_allowed_role_codes` adds `skills_package.allowed_role_codes`, the
  IAM role-code assignment list (`[]` = every role, the default).
- `0003_skill_artifact_sources` adds `skills_artifact.source_json` (Drive file, Drive
  directory, or Git repository descriptor) and backfills legacy Drive archive rows.
- `0019_skills_catalog_card_aggregate_join` replaces the per-skill lateral
  scans in `skill_catalog_card` with grouped aggregate joins so the hourly
  concurrent refresh completes on a six-figure catalog.
- `0016_skills_public_market_publication` adds `skills_package.public_market_public_id`
  (the active tenant-global public clone of an organization package),
  `public_market_source_organization_id` and `public_market_source_package_id`
  (the source organization package of a tenant-global public clone), plus a partial
  source-lookup index over live rows.
