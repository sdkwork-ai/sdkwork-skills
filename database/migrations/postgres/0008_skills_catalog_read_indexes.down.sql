-- sdkwork:migration
-- id: 0008_skills_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Drop the listing access paths added by the up migration. The pg_trgm
--   extension itself is left installed because another composed surface may
--   depend on it.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_skills_definition_catalog_order;
DROP INDEX IF EXISTS idx_skills_package_name_trgm;
DROP INDEX IF EXISTS idx_skills_package_summary_trgm;
DROP INDEX IF EXISTS idx_skills_definition_key_trgm;
DROP INDEX IF EXISTS idx_skills_package_owner_visibility;
DROP INDEX IF EXISTS idx_skills_category_binding_skill;

COMMIT;
