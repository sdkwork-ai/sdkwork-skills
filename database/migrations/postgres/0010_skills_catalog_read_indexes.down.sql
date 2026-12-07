-- sdkwork:migration
-- id: 0010_skills_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Drop the seek index and tenant count row added by the up migration.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_skills_definition_catalog_seek;
-- Only the read-model table is dropped; `skills_catalog_state` belongs to the
-- catalog-sync run-state and is out of this migration's scope.
DROP TABLE IF EXISTS skills_catalog_read_state;

COMMIT;
