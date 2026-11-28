-- sdkwork:migration
-- id: 0001_skills_category_taxonomy
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Align the skill category taxonomy with the connector/plugin/agent
--   category surfaces: a Drive logo reference, tags and free-form attributes.
--   Existing rows keep their placement and receive empty tags/attributes.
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

COMMIT;
