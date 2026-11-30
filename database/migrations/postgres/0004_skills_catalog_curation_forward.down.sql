-- sdkwork:migration
-- id: 0004_skills_catalog_curation_forward
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Reverses 0004_skills_catalog_curation_forward. The featured-shelf
--   tables are dropped in dependency order, then the taxonomy columns are
--   removed; the 0001/0002 counterparts stay untouched so a rollback always
--   leaves a database that matches an install which applied those versions.
-- reversible: true
-- rollback: forward-fix
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP TABLE IF EXISTS skills_featured_shelf_item;
DROP TABLE IF EXISTS skills_featured_shelf;

ALTER TABLE skills_category
    DROP CONSTRAINT IF EXISTS ck_skills_category_tags;

ALTER TABLE skills_category
    DROP CONSTRAINT IF EXISTS ck_skills_category_attributes;

ALTER TABLE skills_category
    DROP COLUMN IF EXISTS icon_ref;

ALTER TABLE skills_category
    DROP COLUMN IF EXISTS tags_json;

ALTER TABLE skills_category
    DROP COLUMN IF EXISTS attributes_json;

COMMIT;
