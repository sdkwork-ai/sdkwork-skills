export type {
  SkillRecord,
  SkillPackageRecord,
  SkillCategoryRecord,
  SkillArtifactRecord,
  SkillInstallationRecord,
  SkillArtifactSource,
  SkillArtifactDriveFileSource,
  SkillArtifactDriveDirectorySource,
  SkillArtifactGitSource,
} from '@sdkwork/skills-app-sdk';

export type {
  CreateSkillPackageCommand,
  CreateSkillArtifactCommand,
  UpdateOwnSkillPackageCommand,
} from '@sdkwork/skills-app-sdk';

export type { SdkWorkPageData, PageInfo } from '@sdkwork/utils';

export type { DriveNode, DriveSpace } from '@sdkwork/drive-app-sdk';

export type {
  CreateSkillPackageCommand as CreatePackageInput,
  CreateSkillCategoryCommand as CreateCategoryInput,
} from '@sdkwork/skills-backend-sdk';

export {
  createSkillsAppClients,
  createSkillsBackendClients,
  type SkillsAppClients,
  type SkillsAppClientConfig,
  type SkillsBackendClients,
  type SkillsBackendClientConfig,
  type SkillsClients,
  type SkillsClientConfig,
} from './clients';

export {
  createSkillsTokenManager,
  readStoredAuthToken,
  readStoredAccessToken,
  clearStoredTokens,
} from './session';

export { SkillsClientsProvider, useSkillsClients } from './context';

export {
  SKILLS_APP_ID,
  SKILLS_UPLOAD_SOURCE,
  SKILLS_UPLOAD_DECLARATIONS,
  SKILLS_PACKAGE_ARTIFACT_UPLOAD,
  SKILLS_CATEGORY_ICON_UPLOAD,
  SKILLS_PACKAGE_COVER_UPLOAD,
  SKILLS_PACKAGE_SCREENSHOT_UPLOAD,
  type SkillsUploadDeclarationEntry,
} from './sdk/uploadDeclaration';

export {
  createOwnSkillPackage,
  deleteOwnSkillPackage,
  installUserSkill,
  listInstallableSkillArtifacts,
  listOwnedSkillPackages,
  listPublishedSkills,
  listSkillCategories,
  listSkillPackages,
  retrievePublishedSkill,
  updateOwnSkillPackage,
  uploadSkillPackageArchive,
  type SkillArtifactUploadResult,
  type SkillPackageUploadOptions,
} from './services';
