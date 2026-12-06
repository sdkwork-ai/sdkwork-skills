-- sdkwork:migration
-- id: 0007_skills_package_media
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Give a skill package a single cover image reference and an ordered
--   screenshot gallery (at most eight entries), so the marketplace card and the
--   admin edit drawer can show the package's artwork instead of text only.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE skills_package
    ADD COLUMN IF NOT EXISTS cover_ref VARCHAR(512) NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS screenshot_refs JSONB NOT NULL DEFAULT '[]'::jsonb;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'ck_skills_package_screenshots'
    ) THEN
        ALTER TABLE skills_package ADD CONSTRAINT ck_skills_package_screenshots
            CHECK (jsonb_typeof(screenshot_refs) = 'array');
    END IF;
END $$;

COMMIT;
