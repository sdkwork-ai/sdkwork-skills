#!/usr/bin/env bash
# sdkwork-skills catalog deploy script.
#
# Production holds the full schema but only the seeded packages: the gateway
# image ships no market data and the deploy's entrypoint migration only runs the
# seed profile. This script writes the catalog bundle into the schema and
# verifies the result, so `/admin/skill` lists the whole market.
#
# Usage (on the gateway host, after the bundle is installed at
# $SDKWORK_SKILLS_CATALOG_DIR):
#
#   SDKWORK_DATABASE_URL=postgres://… SDKWORK_DATABASE_SCHEMA=sdkwork_ai_prod \
#     bash scripts/skillhub/prod-load-catalog.sh
#
# The loader is `skillhub-catalog-sync` (from the skills image or built with
# `cargo build --release -p sdkwork-skills-catalog-sync`).
set -euo pipefail

CATALOG_DIR="${SDKWORK_SKILLS_CATALOG_DIR:-/opt/sdkwork/skills-catalog}"
DB_URL="${SDKWORK_DATABASE_URL:?SDKWORK_DATABASE_URL is required}"
SCHEMA="${SDKWORK_DATABASE_SCHEMA:-sdkwork_ai_prod}"
MODULE_DIR="${SDKWORK_SKILLS_MODULE_DIR:-/opt/sdkwork/api-gateway/database-modules/sdkwork-skills}"
LOADER="${SDKWORK_SKILLS_LOADER:-skillhub-catalog-sync}"

[ -f "${CATALOG_DIR}/catalog.manifest.json" ] || { echo "no catalog bundle at ${CATALOG_DIR}" >&2; exit 1; }
echo "[skills-catalog] bundle: $(grep -o '"rows": [0-9]*' "${CATALOG_DIR}/catalog.manifest.json" | head -1)"
echo "[skills-catalog] target schema: ${SCHEMA}"

# Baseline only applies to an empty schema; migrations upgrade an old one; the
# bundle's seed profile keeps the curated packages that the UI links to.
"${LOADER}" load \
  --dir "${CATALOG_DIR}" \
  --database-url "${DB_URL}" \
  --schema "${SCHEMA}" \
  --migrate \
  --migrations "${MODULE_DIR}/database/migrations/postgres" \
  --baseline "${CATALOG_DIR}/files/0001_skills_baseline.sql" \
  --seeds "${CATALOG_DIR}/files/seeds" \
  --prune

echo "[skills-catalog] verifying against the staged dataset"
"${LOADER}" check --dir "${CATALOG_DIR}"
"${LOADER}" counts
