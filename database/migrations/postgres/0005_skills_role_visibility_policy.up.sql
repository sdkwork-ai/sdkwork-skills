-- sdkwork:migration
-- id: 0005_skills_role_visibility_policy
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Replace the per-package `allowed_role_codes` JSON array with a
--   normalized grant table plus a per-tenant "role restriction" switch. When
--   the switch is off every viewer sees the same published catalog; when it is
--   on only a viewer holding a granted IAM role sees the restricted package.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

CREATE TABLE IF NOT EXISTS skills_visibility_policy (
    tenant_id                BIGINT NOT NULL PRIMARY KEY,
    role_restriction_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    version                  BIGINT NOT NULL DEFAULT 1,
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_by               BIGINT NOT NULL DEFAULT 0,
    CONSTRAINT ck_skills_visibility_policy_version CHECK (version > 0)
);

CREATE TABLE IF NOT EXISTS skills_visibility_grant (
    tenant_id   BIGINT NOT NULL,
    resource_id BIGINT NOT NULL,
    role_code   VARCHAR(128) NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (tenant_id, resource_id, role_code),
    CONSTRAINT ck_skills_visibility_grant_role_code
        CHECK (role_code ~ '^[a-z][a-z0-9_.-]{0,127}$')
);

CREATE INDEX IF NOT EXISTS idx_skills_visibility_grant_role
    ON skills_visibility_grant (tenant_id, role_code, resource_id);

ALTER TABLE skills_package
    ADD COLUMN IF NOT EXISTS role_restricted BOOLEAN NOT NULL DEFAULT FALSE;

-- Backfill: one grant row per existing role code, normalized to the canonical
-- lowercase form used by IAM. Guarded so re-applying this migration (the
-- catalog loader applies every `*.up.sql` on each run) is a no-op once the
-- legacy column is gone.
DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema = current_schema()
          AND table_name = 'skills_package'
          AND column_name = 'allowed_role_codes'
    ) THEN
        INSERT INTO skills_visibility_grant (tenant_id, resource_id, role_code)
        SELECT p.tenant_id, p.id, lower(btrim(role.code))
        FROM skills_package p
        CROSS JOIN LATERAL jsonb_array_elements_text(p.allowed_role_codes::jsonb) AS role(code)
        WHERE btrim(role.code) <> ''
        ON CONFLICT (tenant_id, resource_id, role_code) DO NOTHING;

        UPDATE skills_package p
        SET role_restricted = EXISTS (
            SELECT 1
            FROM skills_visibility_grant g
            WHERE g.tenant_id = p.tenant_id AND g.resource_id = p.id
        );
    END IF;
END $$;

-- The JSON array is superseded by the grant table; its constraint and GIN index
-- are dropped with the column.
ALTER TABLE skills_package DROP COLUMN IF EXISTS allowed_role_codes;

COMMIT;
