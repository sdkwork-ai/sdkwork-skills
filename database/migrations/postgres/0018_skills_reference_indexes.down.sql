-- sdkwork:migration
-- id: 0018_skills_reference_indexes
-- engine: postgres
-- module: skills
-- purpose: Revert the reference/tenant supporting indexes.
-- reversible: true
-- rollback: down-migration
-- transactional: false
-- lock: share-update-exclusive (DROP INDEX CONCURRENTLY does not block reads/writes)
-- lock_timeout: 5s
-- statement_timeout: 60min

SET lock_timeout = '5s';
SET statement_timeout = '60min';

DROP INDEX CONCURRENTLY IF EXISTS idx_skills_category_parent_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_definition_tenant_id_package_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_category_binding_category_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_artifact_capability_capability_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_installation_tenant_id_package_id_artifact_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_asset_skill_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_asset_package_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_asset_artifact_id;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_action_skill_id;
