#!/usr/bin/env bash
# Copy the built catalog bundle to the gateway host so a deploy can initialize
# the marketplace from it. The tarball keeps the bundle layout the host expects
# (files/ + catalog.manifest.json).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BUNDLE="${1:-${ROOT}/dist/skills-catalog}"
HOST="${SDKWORK_SKILLS_BUNDLE_HOST:-ubuntu@api.birdcoder.com}"
REMOTE_DIR="${SDKWORK_SKILLS_BUNDLE_DIR:-/opt/deploy/sdkwork-api-cloud-gateway/bundle}"

[ -f "${BUNDLE}/catalog.manifest.json" ] || { echo "no bundle at ${BUNDLE}; run pnpm skills:catalog:bundle first" >&2; exit 1; }

echo "[skills-catalog] packing ${BUNDLE}"
tar -C "${BUNDLE}" -czf "${ROOT}/dist/skills-catalog.tar.gz" .
echo "[skills-catalog] uploading to ${HOST}:${REMOTE_DIR}/skills-catalog.tar.gz"
scp "${ROOT}/dist/skills-catalog.tar.gz" "${HOST}:${REMOTE_DIR}/skills-catalog.tar.gz"
ssh "${HOST}" "mkdir -p '${REMOTE_DIR}/skills-catalog' && tar -C '${REMOTE_DIR}/skills-catalog' -xzf '${REMOTE_DIR}/skills-catalog.tar.gz' && rm -f '${REMOTE_DIR}/skills-catalog.tar.gz' && ls -l '${REMOTE_DIR}/skills-catalog'"
echo "[skills-catalog] bundle installed on the host"
