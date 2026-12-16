import type { UploadedSkillArchive } from './uploaded-skill-archive';

export interface SkillPackageUploadArchiveResponse {
  code: 0;
  data: unknown & UploadedSkillArchive;
  /** Server-owned request correlation id. */
  traceId: string;
}
