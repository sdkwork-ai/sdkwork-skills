-- sdkwork:migration
-- id: 0006_skills_market_snapshot
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Carry the upstream market record of a mirrored SkillHub package on
--   skills_package (publisher, labels, icon, homepage, verification, service
--   flags, upstream timestamps) and open skills_artifact.source_json to the
--   `skillhub` descriptor, so a mirrored release is an immutable artifact row
--   instead of a projection lost at import time.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE skills_package
    ADD COLUMN IF NOT EXISTS icon_url TEXT,
    ADD COLUMN IF NOT EXISTS homepage_url TEXT,
    ADD COLUMN IF NOT EXISTS publisher_handle VARCHAR(128),
    ADD COLUMN IF NOT EXISTS publisher_name VARCHAR(255),
    ADD COLUMN IF NOT EXISTS publisher_verified SMALLINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS upstream_verified SMALLINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS serviceized SMALLINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS labels_json TEXT NOT NULL DEFAULT '[]',
    ADD COLUMN IF NOT EXISTS upstream_created_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS upstream_updated_at TIMESTAMPTZ;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_skills_package_labels') THEN
        ALTER TABLE skills_package ADD CONSTRAINT ck_skills_package_labels
            CHECK (jsonb_typeof(labels_json::jsonb) = 'array');
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_skills_package_publisher_verified') THEN
        ALTER TABLE skills_package ADD CONSTRAINT ck_skills_package_publisher_verified
            CHECK (publisher_verified IN (0, 1));
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_skills_package_upstream_verified') THEN
        ALTER TABLE skills_package ADD CONSTRAINT ck_skills_package_upstream_verified
            CHECK (upstream_verified IN (0, 1));
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_skills_package_serviceized') THEN
        ALTER TABLE skills_package ADD CONSTRAINT ck_skills_package_serviceized
            CHECK (serviceized IN (0, 1));
    END IF;
END $$;

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_source_kind;
ALTER TABLE skills_artifact ADD CONSTRAINT ck_skills_artifact_source_kind
    CHECK (source_json::jsonb ->> 'kind' IN ('drive_file', 'drive_directory', 'git', 'skillhub'));

COMMIT;
