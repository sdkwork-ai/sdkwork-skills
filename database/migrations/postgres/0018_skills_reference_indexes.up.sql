-- sdkwork:migration
-- id: 0018_skills_reference_indexes
-- engine: postgres
-- module: skills
-- purpose: Add leading supporting indexes for reference/foreign-key columns
--   and tenant-leading indexes for tenant-scoped tables without one
--   (DATABASE_SPEC.md sections 10.1 and 10.2, DB180).
-- reversible: true
-- rollback: down-migration
-- transactional: false
-- lock: share-update-exclusive (concurrent builds; does not block reads/writes)
-- lock_timeout: 5s
-- statement_timeout: 60min
--
-- Run each statement outside a transaction (CREATE INDEX CONCURRENTLY is
-- rejected inside one). An interrupted build may leave an invalid index; drop
-- that exact invalid index and rerun.

SET lock_timeout = '5s';
SET statement_timeout = '60min';

CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_category_parent_id
    ON skills_category (parent_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_definition_tenant_id_package_id
    ON skills_definition (tenant_id, package_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_category_binding_category_id
    ON skills_category_binding (category_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_artifact_capability_capability_id
    ON skills_artifact_capability (capability_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_installation_tenant_id_package_id_artifact_id
    ON skills_installation (tenant_id, package_id, artifact_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_asset_skill_id
    ON skills_asset (skill_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_asset_package_id
    ON skills_asset (package_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_asset_artifact_id
    ON skills_asset (artifact_id);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_skills_action_skill_id
    ON skills_action (skill_id);
