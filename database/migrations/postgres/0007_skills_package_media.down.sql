-- sdkwork:migration
-- id: 0007_skills_package_media
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Drop the cover and screenshot references added by the up migration.
--   Reverting discards the artwork references, so the application falls back to
--   the text-only package card.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE skills_package
    DROP CONSTRAINT IF EXISTS ck_skills_package_screenshots,
    DROP COLUMN IF EXISTS cover_ref,
    DROP COLUMN IF EXISTS screenshot_refs;

COMMIT;
