-- Published local workflows for the nine SDKWork Agents marketplace packages.
-- The pre-launch branch is resolved and pinned to an exact commit by the installer;
-- seeds deliberately retain the branch name instead of inventing a commit SHA.
--
-- Parent rows this seed depends on.
--
-- `skills_artifact (tenant_id, package_id)` is a foreign key into
-- `skills_package (tenant_id, id)`, so the artifact insert below fails with
-- `fk_skills_artifact_tenant_package` when the package rows are absent. A seed
-- only runs when its own checksum is not yet recorded, so a deployment that
-- applied an older `002_marketplace.sql` and later lost the package rows (a
-- catalog sync deletes non-catalog packages before reloading them) never gets
-- the packages back — the recorded `002` checksum keeps it from re-running and
-- `003` then has no parent to point at. Creating the parents first makes this
-- seed self-contained instead of depending on another seed's apply state.
--
-- This statement must stay OUTSIDE the WITH block below: a CTE is scoped to the
-- single statement it belongs to, so a parent insert placed inside it would not
-- be visible to the artifact insert, which is a separate statement.
--
-- The feature rows stay owned by `002_marketplace.sql`; the values inserted here
-- are the same keys, so `ON CONFLICT` reuses an existing row and keeps `002`
-- authoritative once it does run.
INSERT INTO skills_package (
    id, uuid, tenant_id, organization_id, owner_user_id, package_key, code,
    display_name, summary, description, tags_json, status, visibility,
    featured, sort_weight, version, created_at, updated_at
)
VALUES
    (9200000000001, 'pkg.agents.storyboard', 100001, 0, 9001, 'agents-storyboard', 'agents_storyboard', '叙事短片导演分镜', '从创意到镜头表，生成可执行的短片分镜方案。', '输出导演意图、镜头节奏、逐镜提示词与制作建议。', '["author:森海荧光","storyboard","video"]', 1, 3, 1, 100, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000002, 'pkg.agents.image-to-film', 100001, 0, 9001, 'agents-image-to-film', 'agents_image_to_film', '一图成片导演', '基于参考图片生成电影短片与品牌视频方案。', '完成视觉分析、镜头设计、提示词和成片规划。', '["author:渊静-中意","video","director"]', 1, 3, 1, 95, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000003, 'pkg.agents.world-design', 100001, 0, 9001, 'agents-world-design', 'agents_world_design', '世界观美术设定', '建立稳定的世界规则、场景语言与角色视觉体系。', '适用于影视、游戏和系列化内容的美术设定。', '["author:慕影-中意","worldbuilding","art"]', 1, 3, 0, 90, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000004, 'pkg.agents.pop-ad', 100001, 0, 9001, 'agents-pop-ad', 'agents_pop_ad', '波普视觉广告导演', '输出高频闪切、节奏明确的快消品短视频分镜。', '面向品牌广告和社媒短片的视觉创意技能。', '["author:即梦AI","marketing","video"]', 1, 3, 1, 85, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000005, 'pkg.agents.jewelry-commerce', 100001, 0, 9001, 'agents-jewelry-commerce', 'agents_jewelry_commerce', '珠宝电商图文视频', '面向珠宝品类生成图片、文案与视频素材。', '覆盖商品卖点、平台规格和系列化内容交付。', '["author:地质大学博士说AI","commerce","jewelry"]', 1, 3, 0, 80, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000006, 'pkg.agents.story-ad', 100001, 0, 9001, 'agents-story-ad', 'agents_story_ad', '反差叙事剧情广告', '根据产品卖点生成短时长反差剧情广告。', '构建人物、冲突、产品转折与收束文案。', '["author:话神闲","marketing","story"]', 1, 3, 0, 75, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000007, 'pkg.agents.series-images', 100001, 0, 9001, 'agents-series-images', 'agents_series_images', '系列套图生成', '把参考图和品牌资料抽象为稳定的系列视觉规则。', '支持角色、产品和品牌视觉的一致性批量创作。', '["author:渊静-中意","image","creative"]', 1, 3, 1, 70, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000008, 'pkg.agents.pixel-animation', 100001, 0, 9001, 'agents-pixel-animation', 'agents_pixel_animation', '角色精灵图动画产线', '端到端生成游戏角色像素帧动画。', '从角色参考到动作拆分、帧序列和预览视频。', '["author:AIGC炼丹师","pixel","animation"]', 1, 3, 0, 65, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (9200000000009, 'pkg.agents.jewelry-design', 100001, 0, 9001, 'agents-jewelry-design', 'agents_jewelry_design', '珠宝设计出款', '专业珠宝设计与系列化批量出款技能。', '支持文字描述、草图与风格参考驱动的设计方案。', '["author:地质大学博士说AI","design","jewelry"]', 1, 3, 0, 60, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
ON CONFLICT (id) DO NOTHING;

WITH artifact_defaults AS (
    SELECT
        $input${
          "title": "Agent workflow input",
          "type": "object",
          "additionalProperties": false,
          "required": ["brief"],
          "properties": {
            "brief": {
              "type": "string",
              "minLength": 1,
              "description": "Task objective, audience, output format, and delivery constraints."
            },
            "materials": {
              "type": "array",
              "items": {"type": "string"},
              "default": [],
              "description": "User-provided scripts, images, product facts, or other source materials."
            },
            "constraints": {
              "type": "array",
              "items": {"type": "string"},
              "default": [],
              "description": "Required restrictions and facts that the workflow must preserve."
            },
            "audience": {
              "type": "string",
              "default": "",
              "description": "Intended audience when it is not already stated in the brief."
            },
            "deliverableCount": {
              "type": "integer",
              "minimum": 1,
              "maximum": 100,
              "default": 12,
              "description": "Requested number of shots, frames, or design deliverables."
            }
          }
        }$input$::text AS input_schema_json,
        $output${
          "title": "Agent workflow output",
          "type": "object",
          "additionalProperties": false,
          "required": ["summary", "items", "qualityChecks", "unresolved"],
          "properties": {
            "summary": {
              "type": "string",
              "minLength": 1,
              "description": "Concise statement of the delivered result."
            },
            "items": {
              "type": "array",
              "minItems": 1,
              "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["title", "content"],
                "properties": {
                  "title": {"type": "string", "minLength": 1},
                  "content": {"type": "string", "minLength": 1}
                }
              },
              "description": "Named deliverables such as tables, scripts, prompts, or implementation files."
            },
            "qualityChecks": {
              "type": "array",
              "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["check", "passed"],
                "properties": {
                  "check": {"type": "string", "minLength": 1},
                  "passed": {"type": "boolean"}
                }
              },
              "description": "Checks actually performed, including any failed or pending checks."
            },
            "unresolved": {
              "type": "array",
              "items": {"type": "string"},
              "description": "Missing facts, assumptions, approvals, or generation work still required."
            }
          }
        }$output$::text AS output_schema_json,
        $config${
          "title": "Agent workflow configuration",
          "type": "object",
          "additionalProperties": false,
          "properties": {
            "language": {
              "type": "string",
              "enum": ["zh-CN"],
              "default": "zh-CN"
            },
            "detailLevel": {
              "type": "string",
              "enum": ["compact", "standard", "detailed"],
              "default": "standard"
            },
            "deliverableCount": {
              "type": "integer",
              "minimum": 1,
              "maximum": 100,
              "default": 12
            },
            "includeRationale": {
              "type": "boolean",
              "default": true
            }
          }
        }$config$::text AS config_schema_json,
        $defaults${
          "language": "zh-CN",
          "detailLevel": "standard",
          "deliverableCount": 12,
          "includeRationale": true
        }$defaults$::text AS default_config_json
),
artifact_seed (id, uuid, package_id, repository_path) AS (
    VALUES
        (9500000000001, 'artifact.agents.storyboard.v1', 9200000000001, 'skills/agents-storyboard'),
        (9500000000002, 'artifact.agents.image-to-film.v1', 9200000000002, 'skills/agents-image-to-film'),
        (9500000000003, 'artifact.agents.world-design.v1', 9200000000003, 'skills/agents-world-design'),
        (9500000000004, 'artifact.agents.pop-ad.v1', 9200000000004, 'skills/agents-pop-ad'),
        (9500000000005, 'artifact.agents.jewelry-commerce.v1', 9200000000005, 'skills/agents-jewelry-commerce'),
        (9500000000006, 'artifact.agents.story-ad.v1', 9200000000006, 'skills/agents-story-ad'),
        (9500000000007, 'artifact.agents.series-images.v1', 9200000000007, 'skills/agents-series-images'),
        (9500000000008, 'artifact.agents.pixel-animation.v1', 9200000000008, 'skills/agents-pixel-animation'),
        (9500000000009, 'artifact.agents.jewelry-design.v1', 9200000000009, 'skills/agents-jewelry-design')
)
INSERT INTO skills_artifact (
    id, uuid, tenant_id, package_id, version_label, source_json, artifact_ref,
    checksum_sha256, size_bytes, invocation_kind, entrypoint, input_schema_json,
    output_schema_json, config_schema_json, default_config_json,
    security_profile_id, status, published_at, yanked_at, created_at
)
SELECT
    seed.id,
    seed.uuid,
    100001,
    seed.package_id,
    '1.0.0',
    jsonb_build_object(
        'kind', 'git',
        'repositoryUrl', 'https://github.com/sdkwork-ai/sdkwork-skills.git',
        'repositoryPath', seed.repository_path,
        'gitRef', 'main'
    )::text,
    NULL,
    NULL,
    NULL,
    'local-workflow',
    'SKILL.md',
    defaults.input_schema_json,
    defaults.output_schema_json,
    defaults.config_schema_json,
    defaults.default_config_json,
    'skills.standard',
    'published',
    CURRENT_TIMESTAMP,
    NULL,
    CURRENT_TIMESTAMP
FROM artifact_seed AS seed
CROSS JOIN artifact_defaults AS defaults
ON CONFLICT (id) DO UPDATE SET
    source_json = EXCLUDED.source_json,
    status = EXCLUDED.status,
    published_at = COALESCE(skills_artifact.published_at, EXCLUDED.published_at),
    yanked_at = EXCLUDED.yanked_at;
