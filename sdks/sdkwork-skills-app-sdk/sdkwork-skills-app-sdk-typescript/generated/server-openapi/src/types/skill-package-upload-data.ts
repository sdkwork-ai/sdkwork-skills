import type { SkillArtifactRecord } from './skill-artifact-record';
import type { SkillPackageRecord } from './skill-package-record';

export interface SkillPackageUploadData {
  package: SkillPackageRecord;
  artifact: SkillArtifactRecord;
}
