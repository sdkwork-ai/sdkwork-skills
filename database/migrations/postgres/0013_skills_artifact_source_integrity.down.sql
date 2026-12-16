-- sdkwork:migration
-- id: 0013_skills_artifact_source_integrity.down
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Drop the source-integrity constraints. The backfilled legacy
--   columns (artifact_ref / checksum_sha256 / size_bytes) are retained; they
--   remain a faithful projection and the service validation still applies.
-- reversible: true
-- rollback: manual re-apply of the up-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_upload_source;
ALTER TABLE skills_artifact DROP CONSTRAINT IF EXISTS ck_skills_artifact_drive_file_source;

COMMIT;
