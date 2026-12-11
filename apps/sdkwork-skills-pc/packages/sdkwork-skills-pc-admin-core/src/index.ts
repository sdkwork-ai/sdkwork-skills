export {
  SKILLS_ADMIN_PERMISSIONS,
  SKILLS_ADMIN_ROLES,
  canManagePackagesInCategories,
  packageManagePermissionForCategory,
  resolveCategoryPackagePermission,
  type SkillsAdminPermission,
} from './permissions';

export type {
  FeaturedShelfAdminRecord,
  FeaturedShelfItemRecord,
  FeaturedShelfMemberCommand,
  FeaturedShelvesPageData,
  SkillCapabilityRecord,
  UpsertFeaturedShelfCommand,
  VisibilityPolicyRecord,
} from '@sdkwork/skills-backend-sdk';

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
  deleteFeaturedShelf,
  deleteSkillCategory,
  deleteSkillPackage,
  getVisibilityPolicy,
  listFeaturedShelves,
  listManagedSkillCategories,
  listManagedSkillPackages,
  listPackageArtifacts,
  listSkillCapabilities,
  moveSkillCategory,
  setSkillCategoriesStatus,
  setSkillPackagesStatus,
  updateSkillCapability,
  updateSkillCategory,
  updateSkillPackage,
  updateVisibilityPolicy,
  upsertFeaturedShelf,
  type BackendSkillArtifactRecord,
  type ManagedSkillPackagesListParams,
} from './services';
