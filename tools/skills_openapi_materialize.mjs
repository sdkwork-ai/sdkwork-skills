#!/usr/bin/env node
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { sdkWorkEnvelopeComponentSchemas } from "../../sdkwork-specs/tools/lib/openapi-envelope-schemas.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDir, "..");
const OWNER = "sdkwork-skills";
const DOMAIN = "skills";
const TAG = "skills";

const invocationKind = ["local-workflow", "process-adapter", "mcp-tool", "kernel-provider"];
const lifecycleStatus = ["draft", "active", "disabled", "archived", "deleted"];
const visibility = ["private", "tenant", "organization", "public"];
const artifactStatus = ["draft", "published", "yanked"];
const subjectKind = ["user", "organization", "project", "agent"];
const capabilityRisk = ["standard", "sensitive", "privileged"];
const categoryType = ["skill_market", "skills_collection"];
const featuredScope = ["plugin", "skill", "mcp", "expert"];
const featuredKind = ["item", "collection"];
/** Upper bound of an uploaded ZIP, matching the Rust contract. */
const maxUploadedArchiveBytes = 10 * 1024 * 1024;

function uint64StringProperty() {
  return {
    type: "string",
    format: "int64",
    pattern: "^[0-9]+$",
    minLength: 1,
    "x-sdkwork-int64-string": true,
    "x-sdkwork-rust-type": "u64",
  };
}

function int64StringProperty() {
  return {
    type: "string",
    format: "int64",
    pattern: "^[0-9]+$",
    minLength: 1,
    "x-sdkwork-int64-string": true,
    "x-sdkwork-rust-type": "i64",
  };
}

function nullable(schema) {
  return { ...schema, nullable: true };
}

function strictObject(required, properties) {
  return { type: "object", additionalProperties: false, required, properties };
}

const timestamp = { type: "string", format: "date-time" };
const optionalTimestamp = nullable(timestamp);
const stringArray = { type: "array", items: { type: "string" }, default: [] };
const roleCodeArray = {
  type: "array",
  items: { type: "string", pattern: "^[a-z][a-z0-9_.-]{0,127}$" },
  default: [],
  description:
    "IAM role codes allowed to see this resource. An empty list means every role (the default).",
};
/**
 * Skill package artwork reference. A cover may be empty (no cover), while a
 * gallery entry must name a real image, hence the stricter item schema below.
 */
const packageMediaRef = {
  type: "string",
  maxLength: 512,
  description:
    "Image reference: a drive://spaces/{spaceId}/nodes/{nodeId} Drive reference or an absolute http(s) URL.",
};
const packageScreenshotRefs = {
  type: "array",
  items: { ...packageMediaRef, minLength: 1 },
  maxItems: 8,
  description:
    "Ordered screenshot gallery of the skill package (at most eight images), shown like App Store screenshots.",
};
const jsonObject = { type: "object", additionalProperties: true };
const driveUri = {
  type: "string",
  minLength: 1,
  maxLength: 2048,
  pattern: "^drive://spaces/[^/]+/nodes/[^/]+$",
};
const gitRepositoryUrl = {
  type: "string",
  minLength: 1,
  maxLength: 2048,
  pattern: "^https://[A-Za-z0-9][A-Za-z0-9.-]*(?::[0-9]{1,5})?/[^\\s]+$",
};
const gitRepositoryPath = {
  type: "string",
  minLength: 1,
  maxLength: 1024,
  pattern: "^[^\\\\]+$",
};
const gitRef = {
  type: "string",
  minLength: 1,
  maxLength: 255,
  pattern: "^[A-Za-z0-9._/-]+$",
};

const artifactSourceSchemas = {
  SkillArtifactDriveFileSource: {
    ...strictObject(
      ["kind", "driveUri", "checksumSha256"],
      {
        kind: { type: "string", enum: ["drive_file"] },
        driveUri,
        checksumSha256: { type: "string", pattern: "^[0-9a-f]{64}$" },
        sizeBytes: nullable(uint64StringProperty()),
      },
    ),
    description:
      "An archive uploaded to sdkwork-drive. checksumSha256 is the SHA-256 of the archive bytes.",
  },
  SkillArtifactDriveDirectorySource: {
    ...strictObject(
      ["kind", "driveUri"],
      {
        kind: { type: "string", enum: ["drive_directory"] },
        driveUri: {
          ...driveUri,
          description:
            "Drive folder node URI. The runtime materializes the folder contents as the skill package.",
        },
      },
    ),
    description:
      "An existing sdkwork-drive folder. The folder contents are the skill package; no archive checksum applies.",
  },
  SkillArtifactGitSource: {
    ...strictObject(
      ["kind", "repositoryUrl", "repositoryPath"],
      {
        kind: { type: "string", enum: ["git"] },
        repositoryUrl: {
          ...gitRepositoryUrl,
          description:
            "Absolute https clone URL. Embedded credentials are rejected; private repositories require a future credential binding.",
        },
        repositoryPath: {
          ...gitRepositoryPath,
          description:
            "Path inside the repository. Use . for the repository root. Absolute and parent-traversal paths are rejected.",
        },
        gitRef: {
          ...nullable(gitRef),
          description:
            "Optional branch, tag, or commit id. When omitted, the repository default branch is used.",
        },
      },
    ),
    description:
      "A path inside an https Git repository. The backend stores the descriptor; the skill runtime clones at installation time.",
  },
  SkillArtifactUploadSource: {
    ...strictObject(
      ["kind", "storageKey", "checksumSha256", "sizeBytes"],
      {
        kind: { type: "string", enum: ["upload"] },
        storageKey: {
          type: "string",
          pattern: "^[0-9a-f]{64}\\.zip$",
          description:
            "Bare file name of the stored archive: its lowercase SHA-256 followed by .zip. The key never carries a directory separator.",
        },
        checksumSha256: { type: "string", pattern: "^[0-9a-f]{64}$" },
        sizeBytes: uint64StringProperty(),
      },
    ),
    description:
      "A ZIP archive uploaded through the Skills App API or the Backend API and stored by this service. The checksum is the SHA-256 of the uploaded archive bytes.",
  },
  SkillArtifactSource: {
    oneOf: [
      { $ref: "#/components/schemas/SkillArtifactDriveFileSource" },
      { $ref: "#/components/schemas/SkillArtifactDriveDirectorySource" },
      { $ref: "#/components/schemas/SkillArtifactGitSource" },
      { $ref: "#/components/schemas/SkillArtifactUploadSource" },
    ],
    discriminator: { propertyName: "kind" },
    description:
      "Artifact content source: a Drive archive, an existing Drive directory, a Git repository path, or an archive stored by the Skills App API after an upload.",
  },
};

const domainSchemas = {
  SkillRecord: strictObject(
    [
      "id", "uuid", "tenantId", "organizationId", "skillKey", "packageKey", "packageId", "name",
      "marketStatus", "visibility", "reviewStatus", "categories", "enabled", "featured",
      "installCount", "tags", "allowedRoleCodes", "version", "createdAt", "updatedAt",
    ],
    {
      id: uint64StringProperty(),
      uuid: { type: "string" },
      tenantId: uint64StringProperty(),
      organizationId: uint64StringProperty(),
      skillKey: { type: "string", pattern: "^skill\\.[a-z0-9_-]+(?:\\.[a-z0-9_-]+)*$" },
      packageKey: { type: "string", minLength: 1, maxLength: 128 },
      packageId: uint64StringProperty(),
      name: { type: "string" },
      summary: nullable({ type: "string" }),
      description: nullable({ type: "string" }),
      marketStatus: { type: "string" },
      visibility: { type: "string", enum: visibility },
      reviewStatus: { type: "string" },
      categories: stringArray,
      enabled: { type: "boolean" },
      featured: { type: "boolean" },
      installCount: uint64StringProperty(),
      tags: stringArray,
      allowedRoleCodes: roleCodeArray,
      version: uint64StringProperty(),
      createdAt: timestamp,
      updatedAt: timestamp,
      deletedAt: optionalTimestamp,
    },
  ),
  SkillPackageRecord: strictObject(
    [
      "id", "uuid", "tenantId", "organizationId", "ownerUserId", "skillKey", "packageKey",
      "code", "displayName", "categories", "tags", "allowedRoleCodes", "status",
      "visibility", "featured", "sortWeight", "coverRef", "screenshotRefs", "version",
      "createdAt", "updatedAt",
    ],
    {
      id: uint64StringProperty(),
      uuid: { type: "string" },
      tenantId: uint64StringProperty(),
      organizationId: uint64StringProperty(),
      ownerUserId: uint64StringProperty(),
      skillKey: { type: "string", pattern: "^skill\\.[a-z0-9_-]+(?:\\.[a-z0-9_-]+)*$" },
      packageKey: { type: "string", minLength: 1, maxLength: 128 },
      code: { type: "string", minLength: 1, maxLength: 128 },
      displayName: { type: "string", minLength: 1, maxLength: 255 },
      summary: nullable({ type: "string" }),
      description: nullable({ type: "string" }),
      categories: stringArray,
      tags: stringArray,
      allowedRoleCodes: roleCodeArray,
      coverRef: packageMediaRef,
      screenshotRefs: packageScreenshotRefs,
      status: { type: "string", enum: lifecycleStatus },
      visibility: { type: "string", enum: visibility },
      featured: { type: "boolean" },
      sortWeight: { type: "integer", format: "int32" },
      version: uint64StringProperty(),
      createdAt: timestamp,
      updatedAt: timestamp,
      deletedAt: optionalTimestamp,
    },
  ),
  PublicMarketPublicationRecord: strictObject(
    ["sourceId", "sourceKey", "publicId"],
    {
      sourceId: uint64StringProperty(),
      sourceKey: { type: "string", minLength: 1, maxLength: 128 },
      publicId: uint64StringProperty(),
    },
  ),
  SkillArtifactRecord: strictObject(
    [
      "id", "uuid", "tenantId", "packageId", "versionLabel", "source",
      "invocationKind", "entrypoint", "inputSchema", "outputSchema",
      "configSchema", "defaultConfig", "status", "capabilityKeys", "createdAt",
    ],
    {
      id: uint64StringProperty(),
      uuid: { type: "string" },
      tenantId: uint64StringProperty(),
      packageId: uint64StringProperty(),
      versionLabel: { type: "string", minLength: 1, maxLength: 128 },
      source: { $ref: "#/components/schemas/SkillArtifactSource" },
      invocationKind: { type: "string", enum: invocationKind },
      entrypoint: { type: "string", minLength: 1, maxLength: 255 },
      inputSchema: jsonObject,
      outputSchema: jsonObject,
      configSchema: jsonObject,
      defaultConfig: jsonObject,
      securityProfileId: nullable({ type: "string" }),
      status: { type: "string", enum: artifactStatus },
      capabilityKeys: stringArray,
      publishedAt: optionalTimestamp,
      yankedAt: optionalTimestamp,
      createdAt: timestamp,
    },
  ),
  SkillCategoryRecord: strictObject(
    [
      "id", "uuid", "tenantId", "organizationId", "categoryType", "code", "name",
      "sortWeight", "iconRef", "tags", "attributes", "permissionCode", "visible", "status",
      "version", "createdAt", "updatedAt",
    ],
    {
      id: uint64StringProperty(),
      uuid: { type: "string" },
      tenantId: uint64StringProperty(),
      organizationId: uint64StringProperty(),
      categoryType: { type: "string", enum: categoryType },
      code: { type: "string", minLength: 1, maxLength: 128 },
      name: { type: "string", minLength: 1, maxLength: 255 },
      description: nullable({ type: "string" }),
      parentId: nullable(uint64StringProperty()),
      sortWeight: { type: "integer", format: "int32" },
      iconRef: nullable({
        type: "string",
        pattern: "^drive://spaces/[^/]+/nodes/[^/]+$",
      }),
      tags: { type: "array", items: { type: "string" } },
      attributes: { type: "object", additionalProperties: { type: "string" } },
      permissionCode: { type: "string", minLength: 1 },
      visible: { type: "boolean" },
      status: { type: "integer", format: "int16", enum: [0, 1] },
      version: uint64StringProperty(),
      createdAt: timestamp,
      updatedAt: timestamp,
    },
  ),
  SkillCapabilityRecord: strictObject(
    [
      "id", "uuid", "tenantId", "organizationId", "capabilityKey", "displayName",
      "riskLevel", "status", "version", "createdAt", "updatedAt",
    ],
    {
      id: uint64StringProperty(),
      uuid: { type: "string" },
      tenantId: uint64StringProperty(),
      organizationId: uint64StringProperty(),
      capabilityKey: { type: "string", pattern: "^[a-z0-9_-]+(?:\\.[a-z0-9_-]+)+$" },
      displayName: { type: "string", minLength: 1, maxLength: 255 },
      description: nullable({ type: "string" }),
      riskLevel: { type: "string", enum: capabilityRisk },
      status: { type: "integer", format: "int16", enum: [0, 1] },
      version: uint64StringProperty(),
      createdAt: timestamp,
      updatedAt: timestamp,
    },
  ),
  SkillInstallationRecord: strictObject(
    [
      "id", "uuid", "tenantId", "organizationId", "subjectKind", "subjectId", "skillId",
      "packageId", "artifactId", "installedByUserId", "installStatus", "enabled", "config",
      "version", "installedAt", "updatedAt",
    ],
    {
      id: uint64StringProperty(),
      uuid: { type: "string" },
      tenantId: uint64StringProperty(),
      organizationId: uint64StringProperty(),
      subjectKind: { type: "string", enum: subjectKind },
      subjectId: uint64StringProperty(),
      skillId: uint64StringProperty(),
      packageId: uint64StringProperty(),
      artifactId: uint64StringProperty(),
      installedByUserId: uint64StringProperty(),
      installStatus: { type: "string", enum: ["installed", "disabled", "removed"] },
      enabled: { type: "boolean" },
      config: jsonObject,
      version: uint64StringProperty(),
      installedAt: timestamp,
      updatedAt: timestamp,
    },
  ),
  SkillInstallationTargetCommand: strictObject(["kind", "id"], {
    kind: { type: "string", enum: subjectKind },
    id: uint64StringProperty(),
  }),
  CreateSkillInstallationCommand: strictObject(["artifactId"], {
    artifactId: uint64StringProperty(),
    target: { $ref: "#/components/schemas/SkillInstallationTargetCommand" },
    config: { ...jsonObject, default: {} },
  }),
  UpdateSkillInstallationCommand: strictObject(["expectedVersion", "installStatus"], {
    expectedVersion: uint64StringProperty(),
    installStatus: { type: "string", enum: ["installed", "disabled", "removed"] },
    artifactId: uint64StringProperty(),
    config: jsonObject,
    target: { $ref: "#/components/schemas/SkillInstallationTargetCommand" },
  }),
  UpdateSkillArtifactCommand: strictObject([], {
    versionLabel: { type: "string", minLength: 1, maxLength: 128 },
    source: { $ref: "#/components/schemas/SkillArtifactSource" },
    invocationKind: { type: "string", enum: invocationKind },
    entrypoint: { type: "string", minLength: 1, maxLength: 255 },
    inputSchema: jsonObject,
    outputSchema: jsonObject,
    configSchema: jsonObject,
    defaultConfig: jsonObject,
    securityProfileId: nullable({ type: "string" }),
    status: { type: "string", enum: artifactStatus },
    capabilityKeys: stringArray,
  }),
  CreateSkillArtifactCommand: strictObject(
    ["versionLabel", "source", "invocationKind", "entrypoint"],
    {
      versionLabel: { type: "string", minLength: 1, maxLength: 128 },
      source: { $ref: "#/components/schemas/SkillArtifactSource" },
      invocationKind: { type: "string", enum: invocationKind },
      entrypoint: { type: "string", minLength: 1, maxLength: 255 },
      inputSchema: { ...jsonObject, default: {} },
      outputSchema: { ...jsonObject, default: {} },
      configSchema: { ...jsonObject, default: {} },
      defaultConfig: { ...jsonObject, default: {} },
      securityProfileId: nullable({ type: "string" }),
      status: { type: "string", enum: artifactStatus, default: "draft" },
      capabilityKeys: stringArray,
    },
  ),
  CreateSkillPackageCommand: strictObject(
    ["skillKey", "code", "displayName", "initialArtifact"],
    {
      skillKey: { type: "string", pattern: "^skill\\.[a-z0-9_-]+(?:\\.[a-z0-9_-]+)*$" },
      packageKey: { type: "string", minLength: 1, maxLength: 128 },
      code: { type: "string", minLength: 1, maxLength: 128 },
      displayName: { type: "string", minLength: 1, maxLength: 255 },
      summary: nullable({ type: "string" }),
      description: nullable({ type: "string" }),
      categories: stringArray,
      tags: stringArray,
      allowedRoleCodes: roleCodeArray,
      coverRef: packageMediaRef,
      screenshotRefs: { ...packageScreenshotRefs, default: [] },
      status: { type: "string", enum: lifecycleStatus, default: "draft" },
      visibility: { type: "string", enum: visibility, default: "tenant" },
      featured: { type: "boolean", default: false },
      sortWeight: { type: "integer", format: "int32", default: 0 },
      initialArtifact: { $ref: "#/components/schemas/CreateSkillArtifactCommand" },
    },
  ),
  UploadSkillPackageCommand: strictObject(["fileName", "archive"], {
    fileName: {
      type: "string",
      minLength: 1,
      maxLength: 255,
      description:
        "Original archive file name. Also the fallback package name when the SKILL.md frontmatter names none.",
    },
    archive: {
      type: "string",
      minLength: 4,
      maxLength: Math.ceil(maxUploadedArchiveBytes / 3) * 4,
      contentEncoding: "base64",
      description:
        "Base64 of the ZIP archive bytes. The decoded archive is capped at 10 MiB; a larger payload or an undecodable value is rejected with the 40003 problem code.",
    },
    displayName: { type: "string", minLength: 1, maxLength: 255 },
    summary: nullable({ type: "string" }),
    categories: stringArray,
    tags: stringArray,
    visibility: {
      type: "string",
      enum: visibility,
      default: "tenant",
      description:
        "Accepted for wire compatibility. The self-service upload always publishes tenant visibility.",
    },
  }),
  UploadSkillArchiveCommand: strictObject(["fileName", "archive"], {
    fileName: {
      type: "string",
      minLength: 1,
      maxLength: 255,
      description:
        "Original archive file name, echoed back in the stored-archive descriptor for operator confirmation.",
    },
    archive: {
      type: "string",
      minLength: 4,
      maxLength: Math.ceil(maxUploadedArchiveBytes / 3) * 4,
      contentEncoding: "base64",
      description:
        "Base64 of the ZIP archive bytes. The decoded archive is capped at 10 MiB, must contain SKILL.md at its root or in one top-level directory, and is stored content-addressed by its SHA-256. No package or artifact row is created by this operation.",
    },
  }),
  UploadedSkillArchive: strictObject(
    ["storageKey", "checksumSha256", "sizeBytes", "fileName", "skillFilePath", "name", "description"],
    {
      storageKey: {
        type: "string",
        pattern: "^[0-9a-f]{64}\\.zip$",
        description:
          "Bare file name of the stored archive: its lowercase SHA-256 followed by .zip. Use it as the upload artifact source storageKey.",
      },
      checksumSha256: { type: "string", pattern: "^[0-9a-f]{64}$" },
      sizeBytes: uint64StringProperty(),
      fileName: { type: "string", minLength: 1, maxLength: 255 },
      skillFilePath: {
        type: "string",
        minLength: 1,
        maxLength: 255,
        description:
          "Detected SKILL.md path inside the ZIP (at the root or inside its single top-level directory); the suggested artifact entrypoint.",
      },
      name: nullable({
        type: "string",
        description: "SKILL.md frontmatter name, when declared.",
      }),
      description: nullable({
        type: "string",
        description: "SKILL.md frontmatter description, when declared.",
      }),
    },
  ),
  UpdateSkillPackageCommand: strictObject(["version"], {
    version: uint64StringProperty(),
    displayName: { type: "string", minLength: 1, maxLength: 255 },
    summary: nullable({ type: "string" }),
    description: nullable({ type: "string" }),
    categories: stringArray,
    tags: stringArray,
    allowedRoleCodes: roleCodeArray,
    coverRef: {
      ...packageMediaRef,
      description:
        "Cover image reference. Omitted leaves it unchanged; an empty string clears it.",
    },
    screenshotRefs: {
      ...packageScreenshotRefs,
      description:
        "Full screenshot gallery replacement. Omitted leaves it unchanged; an empty array clears it.",
    },
    status: { type: "string", enum: lifecycleStatus },
    visibility: { type: "string", enum: visibility },
    featured: { type: "boolean" },
    sortWeight: { type: "integer", format: "int32" },
  }),
  UpdateOwnSkillPackageCommand: strictObject(["version"], {
    version: uint64StringProperty(),
    displayName: { type: "string", minLength: 1, maxLength: 255 },
    summary: nullable({ type: "string" }),
    description: nullable({ type: "string" }),
    categories: stringArray,
    tags: stringArray,
    coverRef: {
      ...packageMediaRef,
      description:
        "Cover image reference. Omitted leaves it unchanged; an empty string clears it.",
    },
    screenshotRefs: {
      ...packageScreenshotRefs,
      description:
        "Full screenshot gallery replacement. Omitted leaves it unchanged; an empty array clears it.",
    },
  }),
  CreateSkillCategoryCommand: strictObject(["code", "name"], {
    categoryType: { type: "string", enum: categoryType, default: "skill_market" },
    code: { type: "string", minLength: 1, maxLength: 128 },
    name: { type: "string", minLength: 1, maxLength: 255 },
    description: nullable({ type: "string" }),
    parentId: nullable(uint64StringProperty()),
    sortWeight: { type: "integer", format: "int32", default: 0 },
    iconRef: {
      type: "string",
      pattern: "^drive://spaces/[^/]+/nodes/[^/]+$",
    },
    tags: { type: "array", items: { type: "string" } },
    attributes: { type: "object", additionalProperties: { type: "string" } },
    permissionCode: { type: "string" },
    visible: { type: "boolean", default: true },
    status: { type: "integer", format: "int16", enum: [0, 1], default: 1 },
  }),
  UpdateSkillCategoryCommand: strictObject(["version"], {
    version: uint64StringProperty(),
    name: { type: "string", minLength: 1, maxLength: 255 },
    description: nullable({ type: "string" }),
    parentId: nullable(uint64StringProperty()),
    sortWeight: { type: "integer", format: "int32" },
    iconRef: nullable({
      type: "string",
      pattern: "^drive://spaces/[^/]+/nodes/[^/]+$",
    }),
    tags: { type: "array", items: { type: "string" } },
    attributes: { type: "object", additionalProperties: { type: "string" } },
    permissionCode: { type: "string", minLength: 1 },
    visible: { type: "boolean" },
    status: { type: "integer", format: "int16", enum: [0, 1] },
  }),
  MoveSkillCategoryCommand: strictObject(["direction"], {
    direction: { type: "string", enum: ["up", "down"] },
  }),
  SetSkillPackagesStatusCommand: strictObject(["status"], {
    status: {
      type: "string",
      enum: ["active", "disabled"],
      description:
        "Target status: `active` enables every disabled package, `disabled` disables every active one. The source status is derived from the target; drafts and archived packages never move.",
    },
  }),
  SetSkillCategoriesStatusCommand: strictObject(["status"], {
    status: {
      type: "integer",
      format: "int16",
      enum: [0, 1],
      description:
        "Target category status code: `1` enables every disabled category, `0` disables every active one.",
    },
    categoryType: {
      type: "string",
      enum: categoryType,
      description: "Optional category-type narrowing; omitted flips every category type of the tenant.",
    },
  }),
  CategoryTemplateIndustryRecord: strictObject(["industryCode", "name", "nameEn", "sortOrder"], {
    industryCode: { type: "string", minLength: 1, maxLength: 128 },
    name: { type: "string", minLength: 1, maxLength: 255 },
    nameEn: { type: "string", minLength: 1, maxLength: 255 },
    sortOrder: { type: "integer", format: "int32" },
  }),
  CategoryTemplateNodeRecord: strictObject(
    ["code", "parentCode", "name", "nameEn", "description", "descriptionEn", "sortOrder", "iconRef", "tags"],
    {
      code: { type: "string", minLength: 1, maxLength: 128 },
      parentCode: nullable({ type: "string", minLength: 1, maxLength: 128 }),
      name: { type: "string", minLength: 1, maxLength: 255 },
      nameEn: { type: "string", minLength: 1, maxLength: 255 },
      description: nullable({ type: "string", maxLength: 2000 }),
      descriptionEn: nullable({ type: "string", maxLength: 2000 }),
      sortOrder: { type: "integer", format: "int32" },
      iconRef: nullable({ type: "string", maxLength: 512 }),
      tags: { type: "array", items: { type: "string" }, default: [] },
    },
  ),
  CategoryTemplateRecord: strictObject(
    [
      "templateCode", "industryCode", "industryName", "industryNameEn", "name", "nameEn",
      "description", "descriptionEn", "version", "sortOrder", "quickStart", "nodeCount",
      "maxDepth", "nodes",
    ],
    {
      templateCode: { type: "string", minLength: 1, maxLength: 128 },
      industryCode: { type: "string", minLength: 1, maxLength: 128 },
      industryName: { type: "string", minLength: 1, maxLength: 255 },
      industryNameEn: { type: "string", minLength: 1, maxLength: 255 },
      name: { type: "string", minLength: 1, maxLength: 255 },
      nameEn: { type: "string", minLength: 1, maxLength: 255 },
      description: { type: "string", minLength: 1 },
      descriptionEn: { type: "string", minLength: 1 },
      version: { type: "string", minLength: 1, maxLength: 64 },
      sortOrder: { type: "integer", format: "int32" },
      quickStart: { type: "boolean" },
      nodeCount: { type: "integer", format: "int32", minimum: 0 },
      maxDepth: { type: "integer", format: "int32", minimum: 1, maximum: 5 },
      nodes: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateNodeRecord" } },
    },
  ),
  CategoryTemplateCatalog: strictObject(
    ["catalogVersion", "updatedAt", "industries", "templates"],
    {
      catalogVersion: { type: "string", minLength: 1, maxLength: 64 },
      updatedAt: timestamp,
      industries: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateIndustryRecord" } },
      templates: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateRecord" } },
    },
  ),
  ApplyCategoryTemplateCommand: strictObject([], {
    locale: {
      type: "string",
      enum: ["zh-CN", "en-US"],
      description: "Language of the created category names and descriptions; defaults to zh-CN.",
    },
  }),
  CategoryTemplateApplyResult: strictObject(
    [
      "templateCode", "templateVersion", "industryCode", "createdCount", "reusedCount",
      "totalCount", "items",
    ],
    {
      templateCode: { type: "string", minLength: 1, maxLength: 128 },
      templateVersion: { type: "string", minLength: 1, maxLength: 64 },
      industryCode: { type: "string", minLength: 1, maxLength: 128 },
      createdCount: { type: "integer", format: "int32", minimum: 0 },
      reusedCount: { type: "integer", format: "int32", minimum: 0 },
      totalCount: { type: "integer", format: "int32", minimum: 0 },
      items: { type: "array", items: { $ref: "#/components/schemas/SkillCategoryRecord" } },
    },
  ),
  DataTemplateItemRecord: strictObject(
    ["itemCode", "categoryCode", "name", "nameEn", "description", "descriptionEn", "tags", "sortOrder"],
    {
      itemCode: { type: "string", minLength: 1, maxLength: 128 },
      categoryCode: { type: "string", minLength: 1, maxLength: 128 },
      name: { type: "string", minLength: 1, maxLength: 255 },
      nameEn: { type: "string", minLength: 1, maxLength: 255 },
      description: { type: "string", minLength: 1, maxLength: 2000 },
      descriptionEn: { type: "string", minLength: 1, maxLength: 2000 },
      tags: { type: "array", items: { type: "string" }, default: [] },
      sortOrder: { type: "integer", format: "int32" },
    },
  ),
  DataTemplateRecord: strictObject(
    [
      "templateCode", "industryCode", "industryName", "industryNameEn", "name", "nameEn",
      "description", "descriptionEn", "version", "sortOrder", "quickStart",
      "requiredCategoryCodes", "itemCount", "items",
    ],
    {
      templateCode: { type: "string", minLength: 1, maxLength: 128 },
      industryCode: { type: "string", minLength: 1, maxLength: 128 },
      industryName: { type: "string", minLength: 1, maxLength: 255 },
      industryNameEn: { type: "string", minLength: 1, maxLength: 255 },
      name: { type: "string", minLength: 1, maxLength: 255 },
      nameEn: { type: "string", minLength: 1, maxLength: 255 },
      description: { type: "string", minLength: 1 },
      descriptionEn: { type: "string", minLength: 1 },
      version: { type: "string", minLength: 1, maxLength: 64 },
      sortOrder: { type: "integer", format: "int32" },
      quickStart: { type: "boolean" },
      requiredCategoryCodes: { type: "array", items: { type: "string" } },
      itemCount: { type: "integer", format: "int32", minimum: 0 },
      items: { type: "array", items: { $ref: "#/components/schemas/DataTemplateItemRecord" } },
    },
  ),
  DataTemplateCatalog: strictObject(
    ["catalogVersion", "updatedAt", "industries", "templates"],
    {
      catalogVersion: { type: "string", minLength: 1, maxLength: 64 },
      updatedAt: timestamp,
      industries: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateIndustryRecord" } },
      templates: { type: "array", items: { $ref: "#/components/schemas/DataTemplateRecord" } },
    },
  ),
  ApplyDataTemplateCommand: strictObject([], {
    locale: {
      type: "string",
      enum: ["zh-CN", "en-US"],
      description: "Language of the created data records; defaults to zh-CN.",
    },
  }),
  DataTemplateApplyResult: strictObject(
    ["templateCode", "templateVersion", "industryCode", "createdCount", "reusedCount", "totalCount"],
    {
      templateCode: { type: "string", minLength: 1, maxLength: 128 },
      templateVersion: { type: "string", minLength: 1, maxLength: 64 },
      industryCode: { type: "string", minLength: 1, maxLength: 128 },
      createdCount: { type: "integer", format: "int32", minimum: 0 },
      reusedCount: { type: "integer", format: "int32", minimum: 0 },
      totalCount: { type: "integer", format: "int32", minimum: 0 },
    },
  ),
  SkillBulkSetStatusResult: strictObject(["updatedCount", "sourceStatus", "targetStatus"], {
    updatedCount: {
      type: "integer",
      description:
        "Rows moved by the flip; `0` when nothing sat at the source status (the command is idempotent).",
    },
    sourceStatus: { type: "string", enum: lifecycleStatus },
    targetStatus: { type: "string", enum: lifecycleStatus },
  }),
  CreateSkillCapabilityCommand: strictObject(["capabilityKey", "displayName"], {
    capabilityKey: { type: "string", pattern: "^[a-z0-9_-]+(?:\\.[a-z0-9_-]+)+$" },
    displayName: { type: "string", minLength: 1, maxLength: 255 },
    description: nullable({ type: "string" }),
    riskLevel: { type: "string", enum: capabilityRisk, default: "standard" },
    status: { type: "integer", format: "int16", enum: [0, 1], default: 1 },
  }),
  UpdateSkillCapabilityCommand: strictObject(["version"], {
    version: uint64StringProperty(),
    displayName: { type: "string", minLength: 1, maxLength: 255 },
    description: nullable({ type: "string" }),
    riskLevel: { type: "string", enum: capabilityRisk },
    status: { type: "integer", format: "int16", enum: [0, 1] },
  }),
};

const featuredShelfItemProperties = {
  itemKey: {
    type: "string",
    minLength: 1,
    maxLength: 128,
    description: "The owning catalog's key for one member: a Skill packageKey here.",
  },
  sortOrder: { type: "integer", format: "int32" },
  installWithCollection: { type: "boolean" },
  displayName: nullable({ type: "string", maxLength: 255 }),
  displayDescription: nullable({ type: "string" }),
};

const featuredShelfProperties = {
  // The shared Rust record carries the Snowflake id as a decimal string, so the
  // wire type is string without asserting a Rust numeric type.
  id: {
    type: "string",
    format: "int64",
    pattern: "^[0-9]+$",
    minLength: 1,
    "x-sdkwork-int64-string": true,
  },
  uuid: { type: "string" },
  shelfCode: { type: "string", minLength: 1, maxLength: 128 },
  scope: { type: "string", enum: featuredScope },
  kind: { type: "string", enum: featuredKind },
  title: { type: "string", minLength: 1, maxLength: 255 },
  description: nullable({ type: "string" }),
  titleLocales: { type: "object", additionalProperties: { type: "string" }, default: {} },
  descriptionLocales: { type: "object", additionalProperties: { type: "string" }, default: {} },
  artworkUrl: nullable({ type: "string", maxLength: 1024 }),
  sortOrder: { type: "integer", format: "int32" },
  items: {
    type: "array",
    items: { $ref: "#/components/schemas/FeaturedShelfItemRecord" },
  },
};

const featuredSchemas = {
  FeaturedShelfItemRecord: strictObject(
    ["itemKey", "sortOrder", "installWithCollection"],
    featuredShelfItemProperties,
  ),
  FeaturedShelfRecord: strictObject(
    [
      "id", "uuid", "shelfCode", "scope", "kind", "title", "titleLocales",
      "descriptionLocales", "sortOrder", "items",
    ],
    featuredShelfProperties,
  ),
  // The admin surface also round-trips the two governance columns stored on the
  // shelf; the consuming surface reads the shared record above.
  FeaturedShelfAdminRecord: strictObject(
    [
      "id", "uuid", "shelfCode", "scope", "kind", "title", "titleLocales",
      "descriptionLocales", "sortOrder", "items", "visibility", "allowedRoleCodes",
    ],
    {
      ...featuredShelfProperties,
      visibility: { type: "string", enum: visibility },
      allowedRoleCodes: roleCodeArray,
    },
  ),
  FeaturedShelfMemberCommand: strictObject(["itemKey"], {
    itemKey: {
      type: "string",
      minLength: 1,
      maxLength: 128,
      description: "The owning catalog's key for one member: a Skill packageKey here.",
    },
    sortOrder: { type: "integer", format: "int32", default: 0 },
    installWithCollection: { type: "boolean", default: true },
    displayName: nullable({ type: "string", maxLength: 255 }),
    displayDescription: nullable({ type: "string" }),
  }),
  UpsertFeaturedShelfCommand: strictObject(["kind", "title", "members"], {
    scope: {
      type: "string",
      enum: ["skill"],
      description: "Optional when the route carries the scope; the two must agree.",
    },
    shelfCode: {
      type: "string",
      minLength: 1,
      maxLength: 128,
      description: "Optional when the route carries the code; the two must agree.",
    },
    kind: { type: "string", enum: featuredKind },
    title: { type: "string", minLength: 1, maxLength: 255 },
    description: nullable({ type: "string" }),
    titleLocales: { type: "object", additionalProperties: { type: "string" }, default: {} },
    descriptionLocales: { type: "object", additionalProperties: { type: "string" }, default: {} },
    artworkUrl: nullable({ type: "string", maxLength: 1024 }),
    sortOrder: { type: "integer", format: "int32", default: 0 },
    visibility: { type: "string", enum: visibility },
    allowedRoleCodes: roleCodeArray,
    members: {
      type: "array",
      minItems: 1,
      items: { $ref: "#/components/schemas/FeaturedShelfMemberCommand" },
    },
  }),
};

function paginationParameters() {
  return [
    { name: "page", in: "query", required: false, schema: { type: "integer", format: "int32", minimum: 1, default: 1 } },
    { name: "page_size", in: "query", required: false, schema: { type: "integer", format: "int32", minimum: 1, maximum: 200, default: 20 } },
    { name: "cursor", in: "query", required: false, schema: { type: "string", minLength: 1, maxLength: 512 } },
  ];
}

function qParameter() {
  return { name: "q", in: "query", required: false, schema: { type: "string", maxLength: 256 } };
}

function listQueryParameters() {
  return [...paginationParameters(), qParameter()];
}

function categoryListParameters() {
  return [
    ...listQueryParameters(),
    { name: "category_type", in: "query", required: false, schema: { type: "string", enum: categoryType } },
  ];
}

/**
 * Backend-admin lifecycle narrowing for the package listing. The marketplace
 * surfaces never declare it: their rows are always `active`. `deleted` is
 * not listable (soft-deleted rows never appear) and the server rejects it.
 */
function lifecycleStatusParameter() {
  return {
    name: "lifecycle_status",
    in: "query",
    required: false,
    description:
      "Backend-admin narrowing by package lifecycle status. Omitted keeps every non-deleted row.",
    schema: { type: "string", enum: ["draft", "active", "disabled", "archived"] },
  };
}

/** Backend-admin category status narrowing (`0` disabled, `1` active). */
function categoryStatusParameter() {
  return {
    name: "status",
    in: "query",
    required: false,
    description:
      "Backend-admin narrowing by stored category status code. Omitted keeps every non-deleted row.",
    schema: { type: "integer", format: "int16", enum: [0, 1] },
  };
}

/** Catalog-view narrowing shared by the package list and its summary. */
function catalogFilterParameters() {
  return [
    qParameter(),
    {
      name: "category_code",
      in: "query",
      required: false,
      description:
        "One skill category code from the registered taxonomy. Omit it, or send `all`, to keep every category.",
      schema: { type: "string", maxLength: 128 },
    },
    {
      name: "role_codes",
      in: "query",
      required: false,
      description:
        "Comma-separated IAM role codes of the signed-in caller, used as the catalog's role scope. An empty value keeps the all-data view; a value keeps records naming one of these roles plus the records open to every role.",
      schema: { type: "string", maxLength: 1024 },
    },
  ];
}

function catalogListParameters() {
  return [...paginationParameters(), ...catalogFilterParameters()];
}

function installationListParameters() {
  return [
    ...listQueryParameters(),
    { name: "subject_kind", in: "query", required: false, schema: { type: "string", enum: subjectKind } },
    { name: "subject_id", in: "query", required: false, schema: uint64StringProperty() },
  ];
}

function registerListSchemas(prefix, itemSchemaName) {
  const page = `${prefix}PageData`;
  const response = `${prefix}ListResponse`;
  return {
    [page]: strictObject(["items", "pageInfo"], {
      items: { type: "array", items: { $ref: `#/components/schemas/${itemSchemaName}` } },
      pageInfo: { $ref: "#/components/schemas/PageInfo" },
    }),
    [response]: {
      allOf: [
        { $ref: "#/components/schemas/SdkWorkApiResponse" },
        { type: "object", required: ["data"], properties: { data: { $ref: `#/components/schemas/${page}` } } },
      ],
    },
  };
}

function registerResourceSchemas(prefix, itemSchemaName) {
  const data = `${prefix}ResourceData`;
  const response = `${prefix}Response`;
  return {
    [data]: strictObject(["item"], { item: { $ref: `#/components/schemas/${itemSchemaName}` } }),
    [response]: {
      allOf: [
        { $ref: "#/components/schemas/SdkWorkApiResponse" },
        { type: "object", required: ["data"], properties: { data: { $ref: `#/components/schemas/${data}` } } },
      ],
    },
  };
}

const envelopeSchemas = structuredClone(sdkWorkEnvelopeComponentSchemas);

const appSchemas = {
  ...envelopeSchemas,
  ...artifactSourceSchemas,
  FeaturedShelfItemRecord: featuredSchemas.FeaturedShelfItemRecord,
  FeaturedShelfRecord: featuredSchemas.FeaturedShelfRecord,
  ...registerListSchemas("FeaturedShelves", "FeaturedShelfRecord"),
  SkillRecord: domainSchemas.SkillRecord,
  SkillPackageRecord: domainSchemas.SkillPackageRecord,
  SkillArtifactRecord: domainSchemas.SkillArtifactRecord,
  UploadSkillPackageCommand: domainSchemas.UploadSkillPackageCommand,
  SkillPackageUploadData: strictObject(["package", "artifact"], {
    package: { $ref: "#/components/schemas/SkillPackageRecord" },
    artifact: { $ref: "#/components/schemas/SkillArtifactRecord" },
  }),
  SkillPackageUploadResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: { $ref: "#/components/schemas/SkillPackageUploadData" },
        },
      },
    ],
  },
  SkillCategoryRecord: domainSchemas.SkillCategoryRecord,
  SkillInstallationRecord: domainSchemas.SkillInstallationRecord,
  SkillInstallationTargetCommand: domainSchemas.SkillInstallationTargetCommand,
  CreateSkillInstallationCommand: domainSchemas.CreateSkillInstallationCommand,
  UpdateSkillInstallationCommand: domainSchemas.UpdateSkillInstallationCommand,
  CreateSkillArtifactCommand: domainSchemas.CreateSkillArtifactCommand,
  CreateSkillPackageCommand: domainSchemas.CreateSkillPackageCommand,
  UpdateOwnSkillPackageCommand: domainSchemas.UpdateOwnSkillPackageCommand,
  ...registerListSchemas("Skills", "SkillRecord"),
  ...registerResourceSchemas("Skill", "SkillRecord"),
  ...registerListSchemas("SkillPackages", "SkillPackageRecord"),
  ...registerResourceSchemas("SkillPackage", "SkillPackageRecord"),
  ...registerListSchemas("SkillArtifacts", "SkillArtifactRecord"),
  ...registerResourceSchemas("SkillArtifact", "SkillArtifactRecord"),
  ...registerListSchemas("SkillCategories", "SkillCategoryRecord"),
  ...registerListSchemas("SkillInstallations", "SkillInstallationRecord"),
  ...registerResourceSchemas("SkillInstallation", "SkillInstallationRecord"),
};

const backendSchemas = {
  ...structuredClone(sdkWorkEnvelopeComponentSchemas),
  ...artifactSourceSchemas,
  ...featuredSchemas,
  VisibilityPolicyRecord: strictObject(
    ["roleRestrictionEnabled", "version", "updatedAt", "updatedBy"],
    {
      roleRestrictionEnabled: {
        type: "boolean",
        description:
          "When false every viewer sees the same published catalog; when true a package with role grants is visible only to a viewer holding one of them.",
      },
      version: uint64StringProperty(),
      updatedAt: timestamp,
      updatedBy: uint64StringProperty(),
    },
  ),
  UpdateVisibilityPolicyCommand: strictObject(
    ["roleRestrictionEnabled", "expectedVersion"],
    {
      roleRestrictionEnabled: { type: "boolean" },
      expectedVersion: uint64StringProperty(),
    },
  ),
  SkillRecord: domainSchemas.SkillRecord,
  SkillPackageRecord: domainSchemas.SkillPackageRecord,
  PublicMarketPublicationRecord: domainSchemas.PublicMarketPublicationRecord,
  SkillPackageSummary: strictObject(
    ["total", "active", "disabled", "featured"],
    {
      total: int64StringProperty(),
      active: int64StringProperty(),
      disabled: int64StringProperty(),
      featured: int64StringProperty(),
    },
  ),
  SkillPackageSummaryResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: { $ref: "#/components/schemas/SkillPackageSummary" },
        },
      },
    ],
  },
  SkillArtifactRecord: domainSchemas.SkillArtifactRecord,
  SkillCategoryRecord: domainSchemas.SkillCategoryRecord,
  SkillCapabilityRecord: domainSchemas.SkillCapabilityRecord,
  CreateSkillArtifactCommand: domainSchemas.CreateSkillArtifactCommand,
  UpdateSkillArtifactCommand: domainSchemas.UpdateSkillArtifactCommand,
  CreateSkillPackageCommand: domainSchemas.CreateSkillPackageCommand,
  UpdateSkillPackageCommand: domainSchemas.UpdateSkillPackageCommand,
  CreateSkillCategoryCommand: domainSchemas.CreateSkillCategoryCommand,
  UpdateSkillCategoryCommand: domainSchemas.UpdateSkillCategoryCommand,
  MoveSkillCategoryCommand: domainSchemas.MoveSkillCategoryCommand,
  SetSkillPackagesStatusCommand: domainSchemas.SetSkillPackagesStatusCommand,
  SetSkillCategoriesStatusCommand: domainSchemas.SetSkillCategoriesStatusCommand,
  CategoryTemplateIndustryRecord: domainSchemas.CategoryTemplateIndustryRecord,
  CategoryTemplateNodeRecord: domainSchemas.CategoryTemplateNodeRecord,
  CategoryTemplateRecord: domainSchemas.CategoryTemplateRecord,
  CategoryTemplateCatalog: domainSchemas.CategoryTemplateCatalog,
  CategoryTemplateCatalogResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: strictObject(["item"], {
            item: { $ref: "#/components/schemas/CategoryTemplateCatalog" },
          }),
        },
      },
    ],
  },
  ApplyCategoryTemplateCommand: domainSchemas.ApplyCategoryTemplateCommand,
  CategoryTemplateApplyResult: domainSchemas.CategoryTemplateApplyResult,
  CategoryTemplateApplyResultResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: strictObject(["item"], {
            item: { $ref: "#/components/schemas/CategoryTemplateApplyResult" },
          }),
        },
      },
    ],
  },
  DataTemplateItemRecord: domainSchemas.DataTemplateItemRecord,
  DataTemplateRecord: domainSchemas.DataTemplateRecord,
  DataTemplateCatalog: domainSchemas.DataTemplateCatalog,
  DataTemplateCatalogResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: strictObject(["item"], {
            item: { $ref: "#/components/schemas/DataTemplateCatalog" },
          }),
        },
      },
    ],
  },
  ApplyDataTemplateCommand: domainSchemas.ApplyDataTemplateCommand,
  DataTemplateApplyResult: domainSchemas.DataTemplateApplyResult,
  DataTemplateApplyResultResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: strictObject(["item"], {
            item: { $ref: "#/components/schemas/DataTemplateApplyResult" },
          }),
        },
      },
    ],
  },
  SkillBulkSetStatusResult: domainSchemas.SkillBulkSetStatusResult,
  SkillBulkSetStatusResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: { $ref: "#/components/schemas/SkillBulkSetStatusResult" },
        },
      },
    ],
  },
  UploadSkillArchiveCommand: domainSchemas.UploadSkillArchiveCommand,
  UploadedSkillArchive: domainSchemas.UploadedSkillArchive,
  SkillPackageUploadArchiveResponse: {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      { type: "object", required: ["data"], properties: { data: { $ref: "#/components/schemas/UploadedSkillArchive" } } },
    ],
  },
  CreateSkillCapabilityCommand: domainSchemas.CreateSkillCapabilityCommand,
  UpdateSkillCapabilityCommand: domainSchemas.UpdateSkillCapabilityCommand,
  ...registerListSchemas("Skills", "SkillRecord"),
  ...registerResourceSchemas("Skill", "SkillRecord"),
  ...registerListSchemas("SkillPackages", "SkillPackageRecord"),
  ...registerResourceSchemas("SkillPackage", "SkillPackageRecord"),
  ...registerListSchemas("SkillArtifacts", "SkillArtifactRecord"),
  ...registerResourceSchemas("SkillArtifact", "SkillArtifactRecord"),
  ...registerListSchemas("SkillCategories", "SkillCategoryRecord"),
  ...registerResourceSchemas("SkillCategory", "SkillCategoryRecord"),
  ...registerListSchemas("SkillCapabilities", "SkillCapabilityRecord"),
  ...registerResourceSchemas("SkillCapability", "SkillCapabilityRecord"),
  ...registerResourceSchemas("SkillVisibilityPolicy", "VisibilityPolicyRecord"),
  ...registerListSchemas("FeaturedShelves", "FeaturedShelfAdminRecord"),
  ...registerResourceSchemas("FeaturedShelf", "FeaturedShelfAdminRecord"),
  ...registerListSchemas("PublicMarketPublications", "PublicMarketPublicationRecord"),
  ...registerResourceSchemas("PublicMarketPublication", "PublicMarketPublicationRecord"),
};

function listResponse(name) {
  return { $ref: `#/components/schemas/${name}ListResponse` };
}

function resourceResponse(name) {
  return { $ref: `#/components/schemas/${name}Response` };
}

function pathParam(name, schema = { type: "string", minLength: 1 }) {
  return { name, in: "path", required: true, schema };
}

function problemResponse(description = "Problem detail") {
  return {
    description,
    content: { "application/problem+json": { schema: { $ref: "#/components/schemas/ProblemDetail" } } },
  };
}

function route(
  method,
  pathKey,
  operationId,
  responseSchema,
  parameters = [],
  bodySchemaName = null,
  permission = null,
  { successStatus = 200, rateLimitTier = null, binaryContentType = null, description = null } = {},
) {
  const successResponse = successStatus === 204
    ? { description: "No Content" }
    : binaryContentType
      ? {
          description: "OK",
          content: { [binaryContentType]: { schema: { type: "string", format: "binary" } } },
        }
    : {
        description: successStatus === 201 ? "Created" : "OK",
        content: { "application/json": { schema: responseSchema } },
      };
  return {
    method,
    path: pathKey,
    operation: {
      tags: [TAG],
      summary: operationId,
      operationId,
      ...(description ? { description } : {}),
      parameters,
      ...(bodySchemaName ? {
        requestBody: {
          required: true,
          content: { "application/json": { schema: { $ref: `#/components/schemas/${bodySchemaName}` } } },
        },
      } : {}),
      responses: {
        [successStatus]: successResponse,
        400: problemResponse("Invalid request"),
        401: problemResponse("Authentication required"),
        403: problemResponse("Permission denied"),
        404: problemResponse("Resource not found"),
        409: problemResponse("Resource state conflict"),
        429: problemResponse("Rate limit exceeded"),
        500: problemResponse("Internal server error"),
      },
      security: [{ AuthToken: [], AccessToken: [] }],
      "x-sdkwork-owner": OWNER,
      "x-sdkwork-api-authority": "",
      "x-sdkwork-domain": DOMAIN,
      "x-sdkwork-resource": operationId.split(".")[0],
      "x-sdkwork-public": false,
      "x-sdkwork-api-surface": "",
      "x-sdkwork-request-context": "WebRequestContext",
      ...(permission ? { "x-sdkwork-permission": permission } : {}),
      ...(rateLimitTier ? { "x-sdkwork-rate-limit-tier": rateLimitTier } : {}),
    },
  };
}

const RESOLVED_SCOPE_DESCRIPTION =
  "Tenant and organization are resolved server-side from the verified credential; the request never carries a tenant or organization selector. An ORGANIZATION login binds its own positive organization_id inside the verified tenant; a TENANT login binds the tenant-global sentinel organization_id = 0. A row outside the resolved scope is rejected, never widened.";
const PUBLIC_MARKET_DESCRIPTION =
  "Public-market read under the declared base-data tenant-global fallback (API_SPEC.md section 10.4.2, specs/organization-global-fallback.json): the verified tenant is bound server-side and only the shared public tiers are returned — the tenant-global tier (tenant_id = verified tenant, organization_id = 0) plus the platform-global tier (tenant_id = 0, organization_id = 0) — so an ORGANIZATION login browses the same public market a TENANT login sees, without ever widening into another organization or tenant. Every record carries tenantId and organizationId so the tiers stay distinguishable; the read is read-only and never returns the caller organization's own rows.";
const PUBLIC_IMPORT_DESCRIPTION =
  "Clones one active public-market package into the caller's organization as a new organization-owned package (visibility organization, unfeatured, owned by the operator), copying every non-yanked artifact and its capability bindings verbatim in one transaction. The source read follows the same declared base-data public tiers as marketplace.public.list; the write binds the resolved organization exactly and never mutates a public row. A package whose skillKey, packageKey, or code already exists in the caller's organization conflicts (409) instead of overwriting. A TENANT login has no organization to own the clone and is rejected with 40304.";
const PUBLIC_CATEGORY_LIST_DESCRIPTION =
  "Public-market skill category read under the declared base-data tenant-global fallback (API_SPEC.md section 10.4.2, specs/organization-global-fallback.json): the verified tenant is bound server-side and only the shared public tiers are returned — the tenant-global tier (tenant_id = verified tenant, organization_id = 0) plus the platform-global tier (tenant_id = 0, organization_id = 0) — so an ORGANIZATION login browses the same public categories a TENANT login sees, never widening into another organization or tenant. The read is read-only and never returns the caller organization's own rows.";
const PUBLIC_CATEGORY_IMPORT_DESCRIPTION =
  "Clones one public-market skill category into the caller's organization as an organization-owned category, preserving its ancestor chain: public ancestors are cloned top-down when missing and parentId is remapped to the new parent. The source read follows the same declared base-data public tiers as skillCategories.public.list; the write binds the resolved organization exactly and never mutates a public row. A category code that already exists in the caller's organization conflicts (409) instead of overwriting. A TENANT login is rejected with 40304.";
const PUBLIC_FEATURED_SHELF_LIST_DESCRIPTION =
  "Public-market featured shelf read under the declared base-data tenant-global fallback (API_SPEC.md section 10.4.2, specs/organization-global-fallback.json): the verified tenant is bound server-side and only the tenant-global tier (tenant_id = verified tenant, organization_id = 0) the TENANT login curates is returned, so an ORGANIZATION login browses the same public shelves without widening into another organization or tenant. The caller organization's own shelves are never returned by this read.";
const PUBLIC_FEATURED_SHELF_IMPORT_DESCRIPTION =
  "Clones one public-market featured shelf into the caller's organization under the same shelf code, copying its title, description, artwork, sort order, visibility and role audience. Members are remapped to the organization's own package keys: existing organization packages are reused, missing members whose public-market package is active are cloned into the organization first, and unresolvable members are dropped (the shelf must keep its kind's member rule); a shelf code already owned by the organization conflicts (409). The write binds the resolved organization exactly and never mutates a public row. A TENANT login is rejected with 40304.";
const PUBLIC_PUBLISH_DESCRIPTION =
  "Publishes one organization-owned skill package into the verified tenant's shared public-market bucket (tenant_id = verified tenant, organization_id = 0) as a new tenant-global public clone in one transaction, and returns the source-to-clone publication record. The source package must be active with a published artifact (400 otherwise) and must not already be published (409); a tenant-global package or definition whose packageKey, code, or skillKey collides is a conflict (409). The clone is Active, Public, unfeatured, sort weight 0, version 1, owned by the operator; every non-yanked artifact and its capability bindings copy verbatim, role grants copy and set roleRestricted, and source category codes copy only where the tenant-global public tier has an active matching category row (organization-only categories are skipped). The clone's definition is published/approved/enabled so it is visible through marketplace.public.list. This explicit publication write binds a non-zero organization: a TENANT login is rejected with 40304.";
const PUBLIC_UNPUBLISH_DESCRIPTION =
  "Withdraws one organization package's derived public-market clone from the verified tenant's tenant-global bucket (organization_id = 0) in one transaction. The source package itself is untouched; the clone's artifacts and capability bindings, category bindings, definition row, visibility grants and package row are hard-deleted only when the tenant, public bucket, recorded clone id and both source markers match, and the source publication marker is cleared. A source package with no active publication, or one outside the caller's exact organization scope, is 404. A TENANT login is rejected with 40304.";
const PUBLIC_PUBLICATIONS_DESCRIPTION =
  "Lists the active public-market publications of the caller's exact non-zero organization scope (live source rows with a non-zero public clone id), returning sourceId, sourceKey (the source packageKey) and publicId (the tenant-global clone id). The read binds the resolved tenant and organization exactly and never reads the tenant-global bucket as a fallback.";
const CATALOG_REFERENCE_READ_DESCRIPTION =
  "Two-tier read of shared base reference data: an ORGANIZATION login receives its own organization rows plus the read-only tenant-global organization_id = 0 and platform-global tenant_id = 0 rows; a TENANT login receives only the tenant-global and platform-global rows. Every record carries tenantId and organizationId so the tiers stay distinguishable; only the caller's own organization rows are mutable and inherited rows are rejected with 40304 (organization scope) or 40303 (tenant scope).";

const appRoutes = [
  route("get", "/app/v3/api/skills", "marketplace.list", listResponse("Skills"), catalogListParameters(), null, "skills.marketplace.read", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/app/v3/api/skills/{skillKey}", "marketplace.retrieve", resourceResponse("Skill"), [pathParam("skillKey")], null, "skills.marketplace.read"),
  route(
    "get",
    "/app/v3/api/skills/featured_shelves",
    "featuredShelves.list",
    listResponse("FeaturedShelves"),
    [
      {
        name: "scope",
        in: "query",
        required: false,
        description: "Catalog scope of the shelves. This service owns the Skill store, so the value is fixed to skill.",
        schema: { type: "string", enum: ["skill"], default: "skill" },
      },
      ...listQueryParameters(),
    ],
    null,
    "skills.marketplace.read",
    {
      description:
        "Curated Skill shelves for the authenticated consumer. The server resolves the caller's login scope from the verified credential: an ORGANIZATION login reads only its own organization's shelves and a TENANT login reads the tenant-global organization_id = 0 tier. Shelf audience and role grants apply, and members are filtered to catalogue-visible Skill packages resolved against the same scope; a shelf with no visible members is omitted.",
    },
  ),
  route("get", "/app/v3/api/skill_packages", "skillPackages.list", listResponse("SkillPackages"), catalogListParameters(), null, "skills.marketplace.read"),
  route("post", "/app/v3/api/skill_packages", "skillPackages.create", resourceResponse("SkillPackage"), [], "CreateSkillPackageCommand", "skills.packages.create", { successStatus: 201 }),
  route("post", "/app/v3/api/skill_packages/upload", "skillPackages.upload", { $ref: "#/components/schemas/SkillPackageUploadResponse" }, [], "UploadSkillPackageCommand", "skills.packages.create"),
  route("get", "/app/v3/api/skill_packages/owned", "skillPackages.owned.list", listResponse("SkillPackages"), listQueryParameters(), null, "skills.marketplace.read"),
  route("get", "/app/v3/api/skill_packages/{packageId}", "skillPackages.retrieve", resourceResponse("SkillPackage"), [pathParam("packageId", uint64StringProperty())], null, "skills.marketplace.read"),
  route("patch", "/app/v3/api/skill_packages/{packageId}", "skillPackages.update", resourceResponse("SkillPackage"), [pathParam("packageId", uint64StringProperty())], "UpdateOwnSkillPackageCommand", "skills.packages.update"),
  route("delete", "/app/v3/api/skill_packages/{packageId}", "skillPackages.delete", null, [pathParam("packageId", uint64StringProperty())], null, "skills.packages.delete", { successStatus: 204 }),
  route("get", "/app/v3/api/skill_packages/{packageId}/artifacts", "skillPackages.artifacts.list", listResponse("SkillArtifacts"), [pathParam("packageId", uint64StringProperty()), ...listQueryParameters()], null, "skills.marketplace.read"),
  route("post", "/app/v3/api/skill_packages/{packageId}/artifacts", "skillPackages.artifacts.create", resourceResponse("SkillArtifact"), [pathParam("packageId", uint64StringProperty())], "CreateSkillArtifactCommand", "skills.artifacts.create", { successStatus: 201 }),
  route("get", "/app/v3/api/skill_packages/{packageId}/artifacts/{artifactId}/download", "skillArtifactContent.retrieve", null, [pathParam("packageId", uint64StringProperty()), pathParam("artifactId", uint64StringProperty())], null, "skills.marketplace.read", { binaryContentType: "application/zip" }),
  route("get", "/app/v3/api/skill_categories", "skillCategories.list", listResponse("SkillCategories"), categoryListParameters(), null, "skills.marketplace.read", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/app/v3/api/skill_packages/{packageId}/installations", "skillPackages.installations.create", resourceResponse("SkillInstallation"), [pathParam("packageId", uint64StringProperty())], "CreateSkillInstallationCommand", "skills.packages.install", { successStatus: 201 }),
  route("get", "/app/v3/api/skill_installations", "skillInstallations.list", listResponse("SkillInstallations"), installationListParameters(), null, "skills.installations.read"),
  route("patch", "/app/v3/api/skill_installations/{installationId}", "skillInstallations.update", resourceResponse("SkillInstallation"), [pathParam("installationId", uint64StringProperty())], "UpdateSkillInstallationCommand", "skills.packages.install"),
];

const backendRoutes = [
  route("get", "/backend/v3/api/skills", "marketplace.list", listResponse("Skills"), catalogListParameters(), null, "skills.marketplace.read", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skills/public", "marketplace.public.list", listResponse("Skills"), catalogListParameters(), null, "skills.marketplace.read", { description: PUBLIC_MARKET_DESCRIPTION }),
  route("post", "/backend/v3/api/skills/public/{packageId}/import", "marketplace.public.import", resourceResponse("SkillPackage"), [pathParam("packageId", uint64StringProperty())], null, "skills.packages.manage", { description: PUBLIC_IMPORT_DESCRIPTION }),
  route("post", "/backend/v3/api/skills/public/{packageId}/publish", "marketplace.public.publish", resourceResponse("PublicMarketPublication"), [pathParam("packageId", uint64StringProperty())], null, "skills.packages.manage", { description: PUBLIC_PUBLISH_DESCRIPTION }),
  route("post", "/backend/v3/api/skills/public/{packageId}/unpublish", "marketplace.public.unpublish", { $ref: "#/components/schemas/SdkWorkCommandResponse" }, [pathParam("packageId", uint64StringProperty())], null, "skills.packages.manage", { rateLimitTier: "auth_critical", description: PUBLIC_UNPUBLISH_DESCRIPTION }),
  route("get", "/backend/v3/api/skills/public/publications", "marketplace.public.publications.list", listResponse("PublicMarketPublications"), listQueryParameters(), null, "skills.packages.manage", { description: PUBLIC_PUBLICATIONS_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_packages", "skillPackages.list", listResponse("SkillPackages"), [...catalogListParameters(), lifecycleStatusParameter()], null, "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_packages/summary", "skillPackages.summary.retrieve", { $ref: "#/components/schemas/SkillPackageSummaryResponse" }, [...catalogFilterParameters(), lifecycleStatusParameter()], null, "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_packages/bulk_status", "skillPackages.bulkStatus", { $ref: "#/components/schemas/SkillBulkSetStatusResponse" }, [], "SetSkillPackagesStatusCommand", "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_packages", "skillPackages.create", resourceResponse("SkillPackage"), [], "CreateSkillPackageCommand", "skills.packages.manage", { successStatus: 201, description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_packages/upload_archive", "skillPackages.uploadArchive", { $ref: "#/components/schemas/SkillPackageUploadArchiveResponse" }, [], "UploadSkillArchiveCommand", "skills.artifacts.manage"),
  route("get", "/backend/v3/api/skill_packages/{packageId}", "skillPackages.retrieve", resourceResponse("SkillPackage"), [pathParam("packageId", uint64StringProperty())], null, "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("patch", "/backend/v3/api/skill_packages/{packageId}", "skillPackages.update", resourceResponse("SkillPackage"), [pathParam("packageId", uint64StringProperty())], "UpdateSkillPackageCommand", "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("delete", "/backend/v3/api/skill_packages/{packageId}", "skillPackages.delete", null, [pathParam("packageId", uint64StringProperty())], null, "skills.packages.manage", { successStatus: 204, rateLimitTier: "auth_critical", description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_packages/{packageId}/artifacts", "skillPackages.artifacts.list", listResponse("SkillArtifacts"), [pathParam("packageId", uint64StringProperty()), ...listQueryParameters()], null, "skills.artifacts.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_packages/{packageId}/artifacts", "skillPackages.artifacts.create", resourceResponse("SkillArtifact"), [pathParam("packageId", uint64StringProperty())], "CreateSkillArtifactCommand", "skills.artifacts.manage", { successStatus: 201, description: RESOLVED_SCOPE_DESCRIPTION }),
  route("patch", "/backend/v3/api/skill_packages/{packageId}/artifacts/{artifactId}", "skillPackages.artifacts.update", resourceResponse("SkillArtifact"), [pathParam("packageId", uint64StringProperty()), pathParam("artifactId", uint64StringProperty())], "UpdateSkillArtifactCommand", "skills.artifacts.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_packages/{packageId}/artifacts/{artifactId}/download", "skillPackages.artifactContent.retrieve", null, [pathParam("packageId", uint64StringProperty()), pathParam("artifactId", uint64StringProperty())], null, "skills.artifacts.manage", { binaryContentType: "application/zip", description: "Raw ZIP bytes of an artifact uploaded and stored by the Skills service (`upload` source). Drive, Git, and directory artifacts have no local archive and answer 404; the admin console downloads uploaded Drive archives through the Drive client's signed download URL." }),
  route("get", "/backend/v3/api/skill_capabilities", "skillCapabilities.list", listResponse("SkillCapabilities"), listQueryParameters(), null, "skills.capabilities.manage", { description: CATALOG_REFERENCE_READ_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_capabilities", "skillCapabilities.create", resourceResponse("SkillCapability"), [], "CreateSkillCapabilityCommand", "skills.capabilities.manage", { successStatus: 201, description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_capabilities/{capabilityId}", "skillCapabilities.retrieve", resourceResponse("SkillCapability"), [pathParam("capabilityId", uint64StringProperty())], null, "skills.capabilities.manage", { description: CATALOG_REFERENCE_READ_DESCRIPTION }),
  route("patch", "/backend/v3/api/skill_capabilities/{capabilityId}", "skillCapabilities.update", resourceResponse("SkillCapability"), [pathParam("capabilityId", uint64StringProperty())], "UpdateSkillCapabilityCommand", "skills.capabilities.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_categories", "skillCategories.list", listResponse("SkillCategories"), [...categoryListParameters(), categoryStatusParameter()], null, "skills.categories.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_categories/public", "skillCategories.public.list", listResponse("SkillCategories"), [...categoryListParameters(), categoryStatusParameter()], null, "skills.categories.manage", { description: PUBLIC_CATEGORY_LIST_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_categories/public/{categoryId}/import", "skillCategories.public.import", resourceResponse("SkillCategory"), [pathParam("categoryId", uint64StringProperty())], null, "skills.categories.manage", { description: PUBLIC_CATEGORY_IMPORT_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_categories/templates", "skillCategories.templates.retrieve", { $ref: "#/components/schemas/CategoryTemplateCatalogResponse" }, [], null, "skills.categories.manage", { description: "Returns the backend-maintained, versioned industry category template catalog. Each template carries its ordered parent-first category tree and preview counts; the catalog is read-only reference data available to both TENANT and ORGANIZATION logins." }),
  route("post", "/backend/v3/api/skill_categories/templates/{templateCode}/apply", "skillCategories.templates.apply", { $ref: "#/components/schemas/CategoryTemplateApplyResultResponse" }, [pathParam("templateCode", { type: "string", minLength: 1, maxLength: 128, pattern: "^[a-z0-9][a-z0-9_-]{0,127}$" })], "ApplyCategoryTemplateCommand", "skills.categories.manage", { description: "Initializes one backend-maintained industry category template into the caller's exact login scope (tenant-global organizationId = 0 for TENANT; the caller organization for ORGANIZATION). Parent categories are created before children; an existing category code in the scope is reused untouched so re-applying is idempotent and never overwrites operator customizations. The created/reused category records are returned in template order." }),
  route("get", "/backend/v3/api/skill_packages/templates", "skillPackages.templates.retrieve", { $ref: "#/components/schemas/DataTemplateCatalogResponse" }, [], null, "skills.packages.manage", { description: "Returns the backend-maintained, versioned industry skill-package data template catalog. Each template names the required category codes, its items refer to those configured categories, and creation is only allowed after the matching category template exists." }),
  route("post", "/backend/v3/api/skill_packages/templates/{templateCode}/apply", "skillPackages.templates.apply", { $ref: "#/components/schemas/DataTemplateApplyResultResponse" }, [pathParam("templateCode", { type: "string", minLength: 1, maxLength: 128, pattern: "^[a-z0-9][a-z0-9_-]{0,127}$" })], "ApplyDataTemplateCommand", "skills.packages.manage", { description: "Initializes one backend-maintained industry data template into the caller's exact login scope. The matching industry category template MUST already be initialized; missing prerequisite category codes fail before any package is written. Existing package keys are reused untouched, making repeated applies idempotent." }),
  route("post", "/backend/v3/api/skill_categories/bulk_status", "skillCategories.bulkStatus", { $ref: "#/components/schemas/SkillBulkSetStatusResponse" }, [], "SetSkillCategoriesStatusCommand", "skills.categories.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_categories", "skillCategories.create", resourceResponse("SkillCategory"), [], "CreateSkillCategoryCommand", "skills.categories.manage", { successStatus: 201, description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skill_categories/{categoryId}", "skillCategories.retrieve", resourceResponse("SkillCategory"), [pathParam("categoryId", uint64StringProperty())], null, "skills.categories.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("patch", "/backend/v3/api/skill_categories/{categoryId}", "skillCategories.update", resourceResponse("SkillCategory"), [pathParam("categoryId", uint64StringProperty())], "UpdateSkillCategoryCommand", "skills.categories.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("delete", "/backend/v3/api/skill_categories/{categoryId}", "skillCategories.delete", null, [pathParam("categoryId", uint64StringProperty())], null, "skills.categories.manage", { successStatus: 204, rateLimitTier: "auth_critical", description: RESOLVED_SCOPE_DESCRIPTION }),
  route("post", "/backend/v3/api/skill_categories/{categoryId}/move", "skillCategories.move", { $ref: "#/components/schemas/SdkWorkCommandResponse" }, [pathParam("categoryId", uint64StringProperty())], "MoveSkillCategoryCommand", "skills.categories.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("get", "/backend/v3/api/skills/visibility_policy", "visibilityPolicy.retrieve", resourceResponse("SkillVisibilityPolicy"), [], null, "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route("put", "/backend/v3/api/skills/visibility_policy", "visibilityPolicy.update", resourceResponse("SkillVisibilityPolicy"), [], "UpdateVisibilityPolicyCommand", "skills.packages.manage", { description: RESOLVED_SCOPE_DESCRIPTION }),
  route(
    "get",
    "/backend/v3/api/skills/featured_shelves",
    "featuredShelves.list",
    listResponse("FeaturedShelves"),
    [
      {
        name: "scope",
        in: "query",
        required: false,
        description: "Catalog scope of the shelves. This service owns the Skill store, so the value is fixed to skill.",
        schema: { type: "string", enum: ["skill"], default: "skill" },
      },
      ...listQueryParameters(),
    ],
    null,
    "skills.packages.manage",
    { description: RESOLVED_SCOPE_DESCRIPTION },
  ),
  route(
    "get",
    "/backend/v3/api/skills/featured_shelves/public",
    "featuredShelves.public.list",
    listResponse("FeaturedShelves"),
    [
      {
        name: "scope",
        in: "query",
        required: false,
        description: "Catalog scope of the shelves. This service owns the Skill store, so the value is fixed to skill.",
        schema: { type: "string", enum: ["skill"], default: "skill" },
      },
      ...listQueryParameters(),
    ],
    null,
    "skills.packages.manage",
    { description: PUBLIC_FEATURED_SHELF_LIST_DESCRIPTION },
  ),
  route(
    "post",
    "/backend/v3/api/skills/featured_shelves/public/{shelfCode}/import",
    "featuredShelves.public.import",
    resourceResponse("FeaturedShelf"),
    [pathParam("shelfCode", { type: "string", minLength: 1, maxLength: 128 })],
    null,
    "skills.packages.manage",
    { description: PUBLIC_FEATURED_SHELF_IMPORT_DESCRIPTION },
  ),
  route(
    "put",
    "/backend/v3/api/skills/featured_shelves/{scope}/{shelfCode}",
    "featuredShelves.update",
    resourceResponse("FeaturedShelf"),
    [
      pathParam("scope", { type: "string", enum: ["skill"] }),
      pathParam("shelfCode", { type: "string", minLength: 1, maxLength: 128 }),
    ],
    "UpsertFeaturedShelfCommand",
    "skills.packages.manage",
    { rateLimitTier: "auth_critical", description: RESOLVED_SCOPE_DESCRIPTION },
  ),
  route(
    "delete",
    "/backend/v3/api/skills/featured_shelves/{scope}/{shelfCode}",
    "featuredShelves.delete",
    null,
    [
      pathParam("scope", { type: "string", enum: ["skill"] }),
      pathParam("shelfCode", { type: "string", minLength: 1, maxLength: 128 }),
    ],
    null,
    "skills.packages.manage",
    { successStatus: 204, rateLimitTier: "auth_critical", description: RESOLVED_SCOPE_DESCRIPTION },
  ),
];

function documentFor({ authority, componentSchemas, routes, serverUrl, title, surface }) {
  const paths = {};
  for (const item of routes) {
    paths[item.path] ??= {};
    item.operation["x-sdkwork-api-authority"] = authority;
    item.operation["x-sdkwork-api-surface"] = surface;
    paths[item.path][item.method] = item.operation;
  }
  return {
    openapi: "3.1.2",
    info: { title, version: "1.0.0", "x-sdkwork-owner": OWNER, "x-sdkwork-api-authority": authority },
    servers: [{ url: serverUrl }],
    tags: [{ name: TAG, description: "Skills marketplace and package resources.", "x-sdk-nested-resource-surface": true }],
    paths,
    components: {
      securitySchemes: {
        AuthToken: { type: "http", scheme: "bearer", bearerFormat: "JWT" },
        AccessToken: { type: "apiKey", in: "header", name: "Access-Token" },
      },
      schemas: componentSchemas,
    },
    "x-sdkwork-owner": OWNER,
    "x-sdkwork-api-authority": authority,
    "x-sdkwork-domain": DOMAIN,
    "x-sdkwork-standard-profile": "sdkwork-v3",
  };
}

const outputs = [
  {
    file: path.join(workspaceRoot, "apis/app-api/skills/skills-app-api.openapi.json"),
    document: documentFor({
      authority: "sdkwork-skills-app-api",
      componentSchemas: appSchemas,
      routes: appRoutes,
      serverUrl: "http://127.0.0.1:18092",
      title: "SDKWork Skills App API",
      surface: "app-api",
    }),
  },
  {
    file: path.join(workspaceRoot, "apis/backend-api/skills/skills-backend-api.openapi.json"),
    document: documentFor({
      authority: "sdkwork-skills-backend-api",
      componentSchemas: backendSchemas,
      routes: backendRoutes,
      serverUrl: "http://127.0.0.1:18092",
      title: "SDKWork Skills Backend API",
      surface: "backend-api",
    }),
  },
];

const checkOnly = process.argv.includes("--check");
let stale = false;
for (const { file, document } of outputs) {
  const expected = `${JSON.stringify(document, null, 2)}\n`;
  if (checkOnly) {
    let actual = "";
    try {
      actual = readFileSync(file, "utf8");
    } catch {
      console.error(`missing OpenAPI authority: ${file}`);
      stale = true;
      continue;
    }
    if (actual !== expected) {
      console.error(`stale OpenAPI authority: ${file}`);
      stale = true;
    }
  } else {
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, expected, "utf8");
  }
}

if (stale) {
  process.exit(1);
}
process.stdout.write(`[skills_openapi_materialize] ok app=${appRoutes.length} backend=${backendRoutes.length}\n`);
