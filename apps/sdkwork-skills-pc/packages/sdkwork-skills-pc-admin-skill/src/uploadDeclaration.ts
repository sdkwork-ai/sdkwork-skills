import type { DriveUploadImageDeclaration } from '@sdkwork/drive-upload-image-core';
import {
  createDriveNodesImagePreviewReader,
  createDriveUploadImageService,
} from '@sdkwork/drive-upload-image-core';
import type { SdkworkDriveAppClient } from '@sdkwork/drive-app-sdk';

/**
 * Application upload declaration for a Skill category logo.
 *
 * The values mirror `apps/sdkwork-skills-pc/specs/upload.declaration.json`
 * (DRIVE_SPEC.md §18): the component never inlines upload intent, and this
 * module is the single place that maps the declared slot to the Drive image
 * service.
 */
export const SKILL_CATEGORY_ICON_UPLOAD = {
  appResourceType: 'skill.category_icon',
  appResourceIdKind: 'entity',
  scene: 'skill-category-icon',
  source: 'sdkwork-skills-pc',
  uploadProfileCode: 'image',
  retention: 'long_term',
  purpose:
    'Skill category logo shown in the admin taxonomy and the console category picker.',
} as const satisfies DriveUploadImageDeclaration;

/** Builds the category-logo upload service around the app Drive client. */
export function createSkillCategoryIconService(drive: SdkworkDriveAppClient) {
  return createDriveUploadImageService({
    uploader: drive.uploader,
    declaration: SKILL_CATEGORY_ICON_UPLOAD,
    previewReader: createDriveNodesImagePreviewReader(drive.drive.nodes),
  });
}
