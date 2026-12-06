-- sdkwork:migration
-- id: 0008_skills_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Give the marketplace listing plan the access paths its statement
--   asks for. The skill list pages by the definition order key, joins the
--   package for visibility, and filters a keyword across `display_name`,
--   `summary`, and `skill_key`; without these indexes every page walked the
--   tenant's whole definition set and evaluated three unindexed ILIKEs per row.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Order key of the skill list (`ORDER BY featured DESC, updated_at DESC,
-- skill_key`) with the equality scope and the market/review filters in front.
-- The existing `idx_skills_definition_market` cannot serve it because
-- `recommend_weight` sits between `featured` and `updated_at`.
CREATE INDEX IF NOT EXISTS idx_skills_definition_catalog_order
    ON skills_definition (tenant_id, enabled, market_status, review_status, featured DESC, updated_at DESC, skill_key)
    WHERE deleted_at IS NULL;

-- Keyword search over the skill catalog matches the package copy and the skill
-- key. Trigram GIN makes `ILIKE '%term%'` an index lookup instead of a per-row
-- scan of the joined package heap.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_available_extensions WHERE name = 'pg_trgm')
       AND NOT EXISTS (
           SELECT 1 FROM pg_extension e
             JOIN pg_namespace n ON n.oid = e.extnamespace
            WHERE e.extname = 'pg_trgm' AND n.nspname = current_schema()
       )
    THEN
        EXECUTE format('CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA %I', current_schema());
    END IF;
EXCEPTION
    WHEN insufficient_privilege THEN
        RAISE WARNING 'pg_trgm unavailable to the migration role; keyword trigger indexes are skipped';
END $$;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm') THEN
        EXECUTE 'CREATE INDEX IF NOT EXISTS idx_skills_package_name_trgm '
                'ON skills_package USING GIN (display_name gin_trgm_ops)';
        EXECUTE 'CREATE INDEX IF NOT EXISTS idx_skills_package_summary_trgm '
                'ON skills_package USING GIN (summary gin_trgm_ops)';
        EXECUTE 'CREATE INDEX IF NOT EXISTS idx_skills_definition_key_trgm '
                'ON skills_definition USING GIN (skill_key gin_trgm_ops)';
    ELSE
        RAISE WARNING 'pg_trgm is not installed; skip the keyword trigger indexes and rerun this migration after CREATE EXTENSION pg_trgm';
    END IF;
END $$;

-- Visibility branches of the list predicate address `owner_user_id`, which had
-- no access path, so the planner paid a full package scan per tenant.
CREATE INDEX IF NOT EXISTS idx_skills_package_owner_visibility
    ON skills_package (tenant_id, owner_user_id, visibility)
    WHERE deleted_at IS NULL;

-- Covering index for the per-row category code projection (`b.skill_id`), so a
-- page of 48 rows is 48 index-only probes instead of heap fetches.
CREATE INDEX IF NOT EXISTS idx_skills_category_binding_skill
    ON skills_category_binding (skill_id) INCLUDE (category_id);

COMMIT;
