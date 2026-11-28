-- sdkwork:migration
-- id: 0001_skills_category_taxonomy
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Preserve category logo, tag and attribute data on reversal.
--   Dropping these columns would destroy operator-curated taxonomy metadata, so
--   this down migration deliberately performs no DDL.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: icon_ref, tags_json and attributes_json are retained.
SELECT 1;

COMMIT;
