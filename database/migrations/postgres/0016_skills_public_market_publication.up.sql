-- sdkwork:migration
-- id: 0016_skills_public_market_publication
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Record each organization package's tenant-global public-market
--   clone id and the source organization/package of a public clone, with a
--   partial index for source-clone lookup.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE skills_package
    ADD COLUMN IF NOT EXISTS public_market_public_id BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS public_market_source_organization_id BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS public_market_source_package_id BIGINT NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_skills_package_public_market_source
    ON skills_package (
        tenant_id,
        organization_id,
        public_market_source_organization_id,
        public_market_source_package_id
    )
    WHERE deleted_at IS NULL;

COMMIT;
