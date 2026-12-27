-- sdkwork:migration
-- id: 0017_skills_keyword_trgm_coverage
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Add missing pg_trgm GIN indexes for keyword/identifier search paths
--   (package_key/code/tags_json, category name/code, capability key/name) so
--   their ILIKE '%term%' predicates and catalog-sync tag matching use indexes
--   instead of scanning the tenant's package/category/capability heaps.
-- reversible: true
-- rollback: down-migration
-- transactional: false
-- lock: share-update-exclusive (concurrent builds; does not block reads/writes)
-- lock_timeout: 5s
-- statement_timeout: 30min
--
-- Run each statement outside a transaction (CREATE INDEX CONCURRENTLY is
-- rejected inside one). An interrupted build may leave an invalid index; drop
-- that exact invalid index and rerun.

SET lock_timeout = '5s';
SET statement_timeout = '30min';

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
        RAISE WARNING 'pg_trgm unavailable; keyword indexes require an operator extension install';
END $$;

CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_package_key_trgm
    ON skills_package USING GIN (package_key gin_trgm_ops);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_package_code_trgm
    ON skills_package USING GIN (code gin_trgm_ops);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_package_tags_trgm
    ON skills_package USING GIN (tags_json gin_trgm_ops);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_category_name_trgm
    ON skills_category USING GIN (name gin_trgm_ops);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_category_code_trgm
    ON skills_category USING GIN (code gin_trgm_ops);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_capability_key_trgm
    ON skills_capability USING GIN (capability_key gin_trgm_ops);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_capability_name_trgm
    ON skills_capability USING GIN (display_name gin_trgm_ops);
