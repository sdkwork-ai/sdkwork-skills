export {
  SKILLS_ADMIN_PERMISSIONS,
  SKILLS_ADMIN_ROLES,
  canManagePackagesInCategories,
  packageManagePermissionForCategory,
  resolveCategoryPackagePermission,
  type SkillsAdminPermission,
} from './permissions';

export type { SkillCapabilityRecord } from '@sdkwork/skills-backend-sdk';

export {
  SKILLS_ASSIGNABLE_ROLES,
  describeAllowedRoleCodes,
  isSkillVisibleToRoles,
  normalizeAllowedRoleCodes,
  type SkillsAssignableRole,
} from './roleAssignment';

export {
  createSkillsBackendClients,
  type SkillsBackendClients,
  type SkillsBackendClientConfig,
} from './clients';

export {
  createSkillArtifact,
  createSkillCapability,
  createSkillCategory,
  createSkillPackage,
  deleteSkillCategory,
  deleteSkillPackage,
  getVisibilityPolicy,
  listManagedSkillCategories,
  listManagedSkillPackages,
  listPackageArtifacts,
  listSkillCapabilities,
  moveSkillCategory,
  updateSkillCapability,
  updateSkillCategory,
  updateSkillPackage,
  updateVisibilityPolicy,
  type ManagedSkillPackagesListParams,
} from './services';
