-- sdkwork:migration
-- id: 0016_skills_public_market_publication
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Drop the public-market publication markers and source index.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

DROP INDEX IF EXISTS idx_skills_package_public_market_source;

ALTER TABLE skills_package
    DROP COLUMN IF EXISTS public_market_source_package_id,
    DROP COLUMN IF EXISTS public_market_source_organization_id,
    DROP COLUMN IF EXISTS public_market_public_id;

COMMIT;
