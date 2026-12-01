#!/usr/bin/env bash
# Replace the nine seeded marketplace rows with the mirrored SkillHub catalog in
# the production skills schema.
#
# WHY THIS EXISTS: the deploy pipelines the seed profile and the migrations, but
# never the market data. The gateway image has no catalog, `MIGRATE_ON_START` was
# off on the deploys that carried the seed change, and nothing in the release
# runs `skillhub-catalog-sync`, so `/admin/skill` can only ever list nine seeded
# packages. The mirrored rows live in var/skillhub-catalog (catalog sync) and are
# cleared here, then the catalog is loaded by the loader (deploy/scripts).
#
# Usage (against any schema with the skills tables):
#   SDKWORK_DATABASE_URL=… SDKWORK_DATABASE_SCHEMA=… bash scripts/skillhub/clear-seed-marketplace.sh
set -euo pipefail

DB_URL="${SDKWORK_DATABASE_URL:?SDKWORK_DATABASE_URL is required}"
SCHEMA="${SDKWORK_DATABASE_SCHEMA:-sdkwork_ai_prod}"

command -v psql >/dev/null || { echo "psql is required" >&2; exit 1; }

psql "$DB_URL" -v ON_ERROR_STOP=1 -v schema="$SCHEMA" <<'SQL'
-- Children first: bindings, artifacts, then the packages and their definitions.
DELETE FROM skills_category_binding WHERE skill_id IN (
    SELECT id FROM skills_definition WHERE package_id IN (
        SELECT id FROM skills_package WHERE package_key NOT LIKE 'skillhub.%'
    )
);
DELETE FROM skills_artifact WHERE package_id IN (
    SELECT id FROM skills_package WHERE package_key NOT LIKE 'skillhub.%'
);
DELETE FROM skills_definition WHERE package_id IN (
    SELECT id FROM skills_package WHERE package_key NOT LIKE 'skillhub.%'
);
DELETE FROM skills_package WHERE package_key NOT LIKE 'skillhub.%';
SQL
echo "[skills-catalog] seeded marketplace rows cleared; run the catalog loader next"
