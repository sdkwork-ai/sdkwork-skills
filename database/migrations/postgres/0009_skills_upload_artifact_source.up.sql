-- sdkwork:migration
-- id: 0009_skills_upload_artifact_source
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Open skills_artifact.source_json to the `upload` descriptor so a ZIP
--   uploaded through the Skills App API becomes an immutable artifact row this
--   service stores and serves back, instead of a parallel file-lifecycle table.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_source_kind;
ALTER TABLE skills_artifact ADD CONSTRAINT ck_skills_artifact_source_kind
    CHECK (source_json::jsonb ->> 'kind' IN ('drive_file', 'drive_directory', 'git', 'skillhub', 'upload'));

COMMIT;
