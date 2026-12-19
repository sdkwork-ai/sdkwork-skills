-- sdkwork:migration
-- id: 0015_skills_organization_scope_keys_and_policy
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Scope featured shelf natural keys and the role-restriction
--   visibility policy by organization. Existing tenant-wide rows become
--   organization 0 and remain shared/valid.
-- reversible: true
-- rollback: down-migration (requires no duplicate shelf_code or policy per
--   tenant across organizations)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE skills_featured_shelf
    DROP CONSTRAINT IF EXISTS skills_featured_shelf_tenant_id_scope_shelf_code_key;
ALTER TABLE skills_featured_shelf
    DROP CONSTRAINT IF EXISTS uk_skills_featured_shelf_tenant_org_scope_code;
ALTER TABLE skills_featured_shelf
    ADD CONSTRAINT uk_skills_featured_shelf_tenant_org_scope_code
    UNIQUE (tenant_id, organization_id, scope, shelf_code);

ALTER TABLE skills_visibility_policy
    ADD COLUMN IF NOT EXISTS organization_id BIGINT NOT NULL DEFAULT 0;
ALTER TABLE skills_visibility_policy
    DROP CONSTRAINT IF EXISTS skills_visibility_policy_pkey;
ALTER TABLE skills_visibility_policy
    ADD PRIMARY KEY (tenant_id, organization_id);

COMMIT;
