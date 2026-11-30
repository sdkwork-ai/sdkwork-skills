import type { SkillVisibilityPolicyResourceData } from './skill-visibility-policy-resource-data';

export interface SkillVisibilityPolicyResponse {
  code: 0;
  data: unknown & SkillVisibilityPolicyResourceData;
  /** Server-owned request correlation id. */
  traceId: string;
}
