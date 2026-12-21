import type { SkillPackageUploadData } from './skill-package-upload-data';

export interface SkillPackageUploadResponse {
  code: 0;
  data: unknown & SkillPackageUploadData;
  /** Server-owned request correlation id. */
  traceId: string;
}
