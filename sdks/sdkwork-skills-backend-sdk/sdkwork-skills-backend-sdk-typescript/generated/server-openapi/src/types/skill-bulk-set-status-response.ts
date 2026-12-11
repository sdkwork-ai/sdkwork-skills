import type { SkillBulkSetStatusResult } from './skill-bulk-set-status-result';

export interface SkillBulkSetStatusResponse {
  code: 0;
  data: unknown & SkillBulkSetStatusResult;
  /** Server-owned request correlation id. */
  traceId: string;
}
