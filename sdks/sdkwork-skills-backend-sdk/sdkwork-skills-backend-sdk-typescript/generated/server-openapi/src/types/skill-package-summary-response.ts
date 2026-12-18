import type { SkillPackageSummary } from './skill-package-summary';

export interface SkillPackageSummaryResponse {
  code: 0;
  data: unknown & SkillPackageSummary;
  /** Server-owned request correlation id. */
  traceId: string;
}
