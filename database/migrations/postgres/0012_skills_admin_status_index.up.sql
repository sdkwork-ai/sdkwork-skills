-- sdkwork:migration
-- id: 0012_skills_admin_status_index
-- engine: postgres
-- module: sdkwork-skills
-- purpose: Serve the admin package inventory's lifecycle narrowing and the
--   tenant-wide bulk status flip from one index (tenant + status seek in
--   inventory order), and gate the materialized catalog card's category
--   codes to visible, enabled categories so a closed category stops
--   labelling marketplace cards.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: access-exclusive
-- lock_timeout: 2s
-- statement_timeout: 300s

BEGIN;

CREATE INDEX IF NOT EXISTS idx_skills_package_admin_status
  ON skills_package (tenant_id, status, featured, sort_weight, updated_at DESC, code ASC)
  WHERE deleted_at IS NULL;

DROP MATERIALIZED VIEW IF EXISTS skill_catalog_card;

CREATE MATERIALIZED VIEW skill_catalog_card AS
SELECT s.tenant_id, s.id AS skill_id, p.id AS package_id, s.skill_key,
       s.uuid, p.display_name, p.summary, p.description, p.icon_url, p.tags_json,
       s.install_count, s.featured, p.sort_weight, p.code,
       p.visibility, p.organization_id, p.owner_user_id, p.role_restricted, s.updated_at,
       s.version, s.created_at, s.organization_id AS definition_organization_id,
       COALESCE(cat.codes,'[]'::jsonb) AS category_codes,
       COALESCE(gr.roles ,'[]'::jsonb) AS allowed_role_codes,
       row_number() OVER (PARTITION BY s.tenant_id
         ORDER BY s.featured DESC, s.updated_at DESC, s.skill_key) AS catalog_rank
FROM skills_definition s
JOIN skills_package p ON p.id = s.package_id AND p.deleted_at IS NULL
LEFT JOIN LATERAL (SELECT jsonb_agg(c.code ORDER BY c.code) codes FROM skills_category_binding b
                   JOIN skills_category c ON c.id = b.category_id AND c.deleted_at IS NULL
                     AND c.visible = 1 AND c.status = 1
                   WHERE b.skill_id = s.id) cat ON TRUE
LEFT JOIN LATERAL (SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code) roles FROM skills_visibility_grant vg
                   WHERE vg.tenant_id = p.tenant_id AND vg.resource_id = p.id) gr ON TRUE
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
