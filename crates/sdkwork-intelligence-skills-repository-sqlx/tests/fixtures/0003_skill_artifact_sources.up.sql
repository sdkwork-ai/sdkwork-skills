-- Frozen copy of the retired `0003_skill_artifact_sources` migration.
-- The migration was folded into the baseline and its file removed, but
-- `artifact_source_migration_check` still exercises the legacy backfill; this
-- fixture keeps that coverage without re-adding a runnable migration.

BEGIN;

ALTER TABLE skills_artifact
    ADD COLUMN IF NOT EXISTS source_json TEXT;

UPDATE skills_artifact
SET source_json = json_build_object(
    'kind', 'drive_file',
    'driveUri', artifact_ref,
    'checksumSha256', checksum_sha256,
    'sizeBytes', CASE WHEN size_bytes IS NULL THEN NULL ELSE size_bytes::text END
)::text
WHERE source_json IS NULL OR source_json = '';

ALTER TABLE skills_artifact
    ALTER COLUMN source_json SET NOT NULL;

ALTER TABLE skills_artifact
    DROP CONSTRAINT IF EXISTS ck_skills_artifact_ref;

ALTER TABLE skills_artifact
    DROP CONSTRAINT IF EXISTS ck_skills_artifact_checksum;

ALTER TABLE skills_artifact
    ALTER COLUMN artifact_ref DROP NOT NULL;

ALTER TABLE skills_artifact
    ALTER COLUMN checksum_sha256 DROP NOT NULL;

ALTER TABLE skills_artifact
    ADD CONSTRAINT ck_skills_artifact_source
        CHECK (jsonb_typeof(source_json::jsonb) = 'object');

ALTER TABLE skills_artifact
    ADD CONSTRAINT ck_skills_artifact_source_kind
        CHECK (source_json::jsonb ->> 'kind' IN ('drive_file', 'drive_directory', 'git'));

COMMIT;
