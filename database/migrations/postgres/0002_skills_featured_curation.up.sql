-- sdkwork:migration
-- id: 0002_skills_featured_curation
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Give curation its own model for the skills catalog, carrying the same
--   columns and semantics as the plugins model (migrations/postgres/
--   0008_featured_curation in sdkwork-plugins): a shelf is one placement or a
--   collection, and members are logical package keys the catalog resolves. Each
--   service owns its tables; the shared thing is the contract, not the store.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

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
