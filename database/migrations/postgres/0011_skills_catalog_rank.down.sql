-- sdkwork:migration
-- id: 0011_skills_catalog_rank
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Drop the materialized catalog card projection and its indexes.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP MATERIALIZED VIEW IF EXISTS skill_catalog_card;

COMMIT;
