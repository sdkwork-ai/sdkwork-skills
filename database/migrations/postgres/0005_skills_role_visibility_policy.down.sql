-- sdkwork:migration
-- id: 0005_skills_role_visibility_policy
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Preserve skill visibility data on reversal. Dropping the grant table
--   would destroy every tenant's role assignment, so this down migration
--   deliberately performs no DDL. The policy switch can be turned off through
--   the admin API instead, which restores "everyone sees the same data" without
--   a schema change.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: the grant table and policy switch are retained.
SELECT 1;

COMMIT;
