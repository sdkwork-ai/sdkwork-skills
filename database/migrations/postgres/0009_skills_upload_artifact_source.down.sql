-- sdkwork:migration
-- id: 0009_skills_upload_artifact_source.down
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Revert the upload artifact source kind. Uploaded artifact rows are
--   removed first because the narrowed constraint would reject their
--   source_json, and their local archive files are then unreachable.
-- reversible: false
-- rollback: manual
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DELETE FROM skills_artifact WHERE source_json::jsonb ->> 'kind' = 'upload';

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_source_kind;
ALTER TABLE skills_artifact ADD CONSTRAINT ck_skills_artifact_source_kind
    CHECK (source_json::jsonb ->> 'kind' IN ('drive_file', 'drive_directory', 'git', 'skillhub'));

COMMIT;
