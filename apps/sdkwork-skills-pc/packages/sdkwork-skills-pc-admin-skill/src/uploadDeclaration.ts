import {
  createDriveNodesImagePreviewReader,
  createDriveUploadImageService,
} from '@sdkwork/drive-upload-image-core';
import {
  SKILLS_CATEGORY_ICON_UPLOAD,
  type SkillsAppClients,
} from '@sdkwork/skills-pc-core';

/**
 * Application upload declaration for a Skill category logo.
 *
 * The values mirror `apps/sdkwork-skills-pc/specs/upload.declaration.json`
 * (DRIVE_SPEC.md §18): the component never inlines upload intent, and this
 * module is the single place that maps the declared slot to the Drive image
 * service.
 */

/** Builds the category-logo upload service around the app Drive client. */
export function createSkillCategoryIconService(drive: SkillsAppClients['drive']) {
  return createDriveUploadImageService({
    uploader: drive.uploader,
    declaration: SKILLS_CATEGORY_ICON_UPLOAD,
    previewReader: createDriveNodesImagePreviewReader(drive.drive.nodes),
  });
}
