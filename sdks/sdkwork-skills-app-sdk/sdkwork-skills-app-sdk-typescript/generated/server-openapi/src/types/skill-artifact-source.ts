import type { SkillArtifactDriveDirectorySource } from './skill-artifact-drive-directory-source';
import type { SkillArtifactDriveFileSource } from './skill-artifact-drive-file-source';
import type { SkillArtifactGitSource } from './skill-artifact-git-source';
import type { SkillArtifactUploadSource } from './skill-artifact-upload-source';

/** Artifact content source: a Drive archive, an existing Drive directory, a Git repository path, or an archive stored by the Skills App API after an upload. */
export type SkillArtifactSource = SkillArtifactDriveFileSource | SkillArtifactDriveDirectorySource | SkillArtifactGitSource | SkillArtifactUploadSource;
