-- sdkwork:migration
-- id: 0010_skills_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Give the marketplace listing a seekable order path and a tenant
--   state row for the page total. Without the index the listing walked the
--   tenant's whole published definition set before applying LIMIT; without the
--   state row the only exact total was a window count above LIMIT, which forced
--   the package join to run once per catalog row.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Order key of the skill list (`ORDER BY s.featured DESC, s.updated_at DESC,
-- s.skill_key ASC`) with every equality scope and the market/review filters in
-- front, so the planner can stop after the requested page instead of sorting
-- the whole catalog.
CREATE INDEX IF NOT EXISTS idx_skills_definition_catalog_seek
    ON skills_definition (tenant_id, featured DESC, updated_at DESC, skill_key)
    INCLUDE (install_count)
    WHERE deleted_at IS NULL AND enabled = 1
      AND market_status = 'published' AND review_status = 'approved';

-- The tenant's catalog count. The name is deliberately not
-- `skills_catalog_state`: that table already belongs to the catalog-sync
-- run-state key/value store (crates/sdkwork-skills-catalog-sync/src/main.rs).
CREATE TABLE IF NOT EXISTS skills_catalog_read_state (
    tenant_id    BIGINT PRIMARY KEY,
    revision     BIGINT NOT NULL DEFAULT 1,
    item_count   BIGINT NOT NULL DEFAULT 0,
    refreshed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

COMMIT;
