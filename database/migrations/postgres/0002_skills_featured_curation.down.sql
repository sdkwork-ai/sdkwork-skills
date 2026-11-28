-- sdkwork:migration
-- id: 0002_skills_featured_curation
-- engine: postgres
-- module: sdkwork-skills
-- direction: down
-- transactional: true

BEGIN;

DROP INDEX IF EXISTS idx_skills_featured_shelf_item_key;
DROP INDEX IF EXISTS idx_skills_featured_shelf_item_featured;
DROP INDEX IF EXISTS idx_skills_featured_shelf_tenant_scope;

DROP TABLE IF EXISTS skills_featured_shelf_item;
DROP TABLE IF EXISTS skills_featured_shelf;

COMMIT;
