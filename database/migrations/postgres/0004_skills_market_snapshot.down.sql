-- sdkwork:migration
-- id: 0004_skills_market_snapshot.down
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Revert the market snapshot columns and the skillhub artifact source.
-- reversible: false
-- rollback: manual
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Reverting the artifact source kind requires removing mirrored artifacts first:
-- the narrowed check would reject their source_json rows.
DELETE FROM skills_artifact WHERE source_json::jsonb ->> 'kind' = 'skillhub';

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_source_kind;
ALTER TABLE skills_artifact ADD CONSTRAINT ck_skills_artifact_source_kind
    CHECK (source_json::jsonb ->> 'kind' IN ('drive_file', 'drive_directory', 'git'));

ALTER TABLE skills_package
    DROP CONSTRAINT IF EXISTS ck_skills_package_labels,
    DROP CONSTRAINT IF EXISTS ck_skills_package_publisher_verified,
    DROP CONSTRAINT IF EXISTS ck_skills_package_upstream_verified,
    DROP CONSTRAINT IF EXISTS ck_skills_package_serviceized,
    DROP COLUMN IF EXISTS icon_url,
    DROP COLUMN IF EXISTS homepage_url,
    DROP COLUMN IF EXISTS publisher_handle,
    DROP COLUMN IF EXISTS publisher_name,
    DROP COLUMN IF EXISTS publisher_verified,
    DROP COLUMN IF EXISTS upstream_verified,
    DROP COLUMN IF EXISTS serviceized,
    DROP COLUMN IF EXISTS labels_json,
    DROP COLUMN IF EXISTS upstream_created_at,
    DROP COLUMN IF EXISTS upstream_updated_at;

COMMIT;
