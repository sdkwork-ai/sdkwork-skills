-- sdkwork:migration
-- id: 0019_skills_catalog_card_aggregate_join
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Replace the per-skill lateral scans in the skill_catalog_card view
--   with one grouped aggregate per lookup table so the hourly concurrent
--   refresh completes inside the database guard on a six-figure catalog.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 5s
-- statement_timeout: 300s

BEGIN;

DROP MATERIALIZED VIEW IF EXISTS skill_catalog_card;

CREATE MATERIALIZED VIEW skill_catalog_card AS
WITH category_codes AS (
    SELECT b.skill_id, jsonb_agg(c.code ORDER BY c.code) AS codes
    FROM skills_category_binding b
    JOIN skills_category c ON c.id = b.category_id
        AND c.deleted_at IS NULL AND c.visible = 1 AND c.status = 1
    GROUP BY b.skill_id
),
visibility_roles AS (
    SELECT vg.tenant_id, vg.resource_id, jsonb_agg(vg.role_code ORDER BY vg.role_code) AS roles
    FROM skills_visibility_grant vg
    GROUP BY vg.tenant_id, vg.resource_id
)
SELECT s.tenant_id, s.id AS skill_id, p.id AS package_id, s.skill_key,
       s.uuid, p.display_name, p.summary, p.description, p.icon_url, p.tags_json,
       s.install_count, s.featured, p.sort_weight, p.code,
       p.visibility, p.organization_id, p.owner_user_id, p.role_restricted, s.updated_at,
       s.version, s.created_at, s.organization_id AS definition_organization_id,
       COALESCE(cat.codes,'[]'::jsonb) AS category_codes,
       COALESCE(gr.roles ,'[]'::jsonb) AS allowed_role_codes,
       row_number() OVER (PARTITION BY s.tenant_id
         ORDER BY s.featured DESC, s.created_at DESC, s.id DESC) AS catalog_rank
FROM skills_definition s
JOIN skills_package p ON p.id = s.package_id AND p.deleted_at IS NULL
LEFT JOIN category_codes cat ON cat.skill_id = s.id
LEFT JOIN visibility_roles gr ON gr.tenant_id = p.tenant_id AND gr.resource_id = p.id
WHERE s.deleted_at IS NULL AND s.enabled = 1
  AND s.market_status = 'published' AND s.review_status = 'approved' AND p.status = 1
WITH DATA;

CREATE UNIQUE INDEX IF NOT EXISTS uk_skill_catalog_card
    ON skill_catalog_card (tenant_id, skill_id);
CREATE INDEX IF NOT EXISTS idx_skill_catalog_card_rank
    ON skill_catalog_card (tenant_id, catalog_rank);
CREATE INDEX IF NOT EXISTS idx_skill_catalog_card_visibility
    ON skill_catalog_card (tenant_id)
    WHERE visibility NOT IN (1, 3);

COMMIT;
