-- Published local workflows for the nine SDKWork Agents marketplace packages.
-- The pre-launch branch is resolved and pinned to an exact commit by the installer;
-- seeds deliberately retain the branch name instead of inventing a commit SHA.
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
