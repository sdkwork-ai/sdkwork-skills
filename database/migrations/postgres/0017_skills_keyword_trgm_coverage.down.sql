-- sdkwork:migration
-- id: 0017_skills_keyword_trgm_coverage
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Revert the additional keyword/identifier trigram indexes.
-- reversible: true
-- rollback: down-migration
-- transactional: false
-- lock: share-update-exclusive (DROP INDEX CONCURRENTLY does not block reads/writes)
-- lock_timeout: 5s
-- statement_timeout: 30min

SET lock_timeout = '5s';
SET statement_timeout = '30min';

DROP INDEX CONCURRENTLY IF EXISTS idx_skills_package_key_trgm;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_package_code_trgm;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_package_tags_trgm;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_category_name_trgm;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_category_code_trgm;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_capability_key_trgm;
DROP INDEX CONCURRENTLY IF EXISTS idx_skills_capability_name_trgm;
