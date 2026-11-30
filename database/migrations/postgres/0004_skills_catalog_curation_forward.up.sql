-- sdkwork:migration
-- id: 0004_skills_catalog_curation_forward
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Forward-fix for installs whose migration ledger keys version 0001 and
--   0002 to earlier, unrelated migrations (`organization_id_not_null`,
--   `skill_package_allowed_role_codes`) and version 0003 to
--   `skill_artifact_sources`. The consolidation in 44f061b renamed the
--   taxonomy and curation migrations to 0001/0002, so those already-recorded
--   versions were skipped and an upgraded database never received the category
--   taxonomy columns or the featured-shelf tables, making seed
--   004_featured_shelves fail at bootstrap. This migration re-states both
--   bodies under an unused version; every statement is idempotent, so a fresh
--   install that already applied 0001/0002 is unaffected.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE skills_category
    ADD COLUMN IF NOT EXISTS icon_ref VARCHAR(512);

ALTER TABLE skills_category
    ADD COLUMN IF NOT EXISTS tags_json JSONB NOT NULL DEFAULT '[]'::jsonb;

ALTER TABLE skills_category
    ADD COLUMN IF NOT EXISTS attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_skills_category_tags'
          AND conrelid = 'skills_category'::regclass
    ) THEN
        ALTER TABLE skills_category
            ADD CONSTRAINT ck_skills_category_tags
            CHECK (jsonb_typeof(tags_json) = 'array');
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_skills_category_attributes'
          AND conrelid = 'skills_category'::regclass
    ) THEN
        ALTER TABLE skills_category
            ADD CONSTRAINT ck_skills_category_attributes
            CHECK (jsonb_typeof(attributes_json) = 'object');
    END IF;
END
$$;

UPDATE skills_category
SET tags_json = '[]'::jsonb
WHERE tags_json IS NULL OR jsonb_typeof(tags_json) <> 'array';

UPDATE skills_category
SET attributes_json = '{}'::jsonb
WHERE attributes_json IS NULL OR jsonb_typeof(attributes_json) <> 'object';

CREATE TABLE IF NOT EXISTS skills_featured_shelf (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    organization_id BIGINT NOT NULL DEFAULT 0,
    shelf_code VARCHAR(128) NOT NULL,
    scope VARCHAR(32) NOT NULL,
    kind VARCHAR(16) NOT NULL DEFAULT 'item',
    title VARCHAR(255) NOT NULL,
    description TEXT,
    title_locales_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    description_locales_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    artwork_url VARCHAR(1024),
    sort_order INTEGER NOT NULL DEFAULT 0,
    visibility VARCHAR(16) NOT NULL DEFAULT 'public',
    allowed_role_codes_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (tenant_id, scope, shelf_code),
    CONSTRAINT ck_skills_featured_shelf_scope
        CHECK (scope IN ('plugin', 'skill', 'mcp', 'expert')),
    CONSTRAINT ck_skills_featured_shelf_kind
        CHECK (kind IN ('item', 'collection')),
    CONSTRAINT ck_skills_featured_shelf_visibility
        CHECK (visibility IN ('private', 'organization', 'tenant', 'public')),
    CONSTRAINT ck_skills_featured_shelf_title_locales
        CHECK (jsonb_typeof(title_locales_json) = 'object'),
    CONSTRAINT ck_skills_featured_shelf_description_locales
        CHECK (jsonb_typeof(description_locales_json) = 'object'),
    CONSTRAINT ck_skills_featured_shelf_roles
        CHECK (jsonb_typeof(allowed_role_codes_json) = 'array'),
    CONSTRAINT ck_skills_featured_shelf_attributes
        CHECK (jsonb_typeof(attributes_json) = 'object')
);

CREATE TABLE IF NOT EXISTS skills_featured_shelf_item (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    featured_id BIGINT NOT NULL,
    item_key VARCHAR(128) NOT NULL,
    display_name VARCHAR(255),
    display_description TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    install_with_collection BOOLEAN NOT NULL DEFAULT TRUE,
    attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (featured_id, item_key),
    CONSTRAINT ck_skills_featured_shelf_item_attributes
        CHECK (jsonb_typeof(attributes_json) = 'object')
);

CREATE INDEX IF NOT EXISTS idx_skills_featured_shelf_tenant_scope
    ON skills_featured_shelf (tenant_id, scope, lifecycle_status, sort_order);

CREATE INDEX IF NOT EXISTS idx_skills_featured_shelf_item_featured
    ON skills_featured_shelf_item (featured_id, sort_order);

CREATE INDEX IF NOT EXISTS idx_skills_featured_shelf_item_key
    ON skills_featured_shelf_item (tenant_id, item_key);

COMMIT;
