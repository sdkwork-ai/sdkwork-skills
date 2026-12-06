import {
  createDriveNodesImagePreviewReader,
  createDriveUploadImageService,
  type DriveUploadImageService,
} from '@sdkwork/drive-upload-image-core';
import {
  SKILLS_PACKAGE_COVER_UPLOAD,
  SKILLS_PACKAGE_SCREENSHOT_UPLOAD,
  type SkillsAppClients,
} from '@sdkwork/skills-pc-core';

/**
 * Drive image service for one Skill package media slot.
 *
 * The upload declaration (`apps/sdkwork-skills-pc/specs/upload.declaration.json`
 * §DRIVE_SPEC 18) owns `appResourceType`, `scene`, `source`, and the profile;
 * this factory only binds it to the application Drive client. Cover and
 * screenshot slots are separate declarations because they are distinct upload
 * purposes even though both store an image reference.
 */
function createSkillPackageMediaService(
  drive: SkillsAppClients['drive'],
  declaration:
    | typeof SKILLS_PACKAGE_COVER_UPLOAD
    | typeof SKILLS_PACKAGE_SCREENSHOT_UPLOAD,
): DriveUploadImageService {
  return createDriveUploadImageService({
    uploader: drive.uploader,
    declaration,
    previewReader: createDriveNodesImagePreviewReader(drive.drive.nodes),
  });
}

/** Service for the single package cover slot. */
export function createSkillPackageCoverService(
  drive: SkillsAppClients['drive'],
): DriveUploadImageService {
  return createSkillPackageMediaService(drive, SKILLS_PACKAGE_COVER_UPLOAD);
}

/** Service for the package screenshot gallery (at most eight entries). */
export function createSkillPackageScreenshotService(
  drive: SkillsAppClients['drive'],
): DriveUploadImageService {
  return createSkillPackageMediaService(drive, SKILLS_PACKAGE_SCREENSHOT_UPLOAD);
}
