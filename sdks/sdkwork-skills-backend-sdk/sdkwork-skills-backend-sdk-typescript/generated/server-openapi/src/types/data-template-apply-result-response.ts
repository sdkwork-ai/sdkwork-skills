import type { DataTemplateApplyResult } from './data-template-apply-result';

export interface DataTemplateApplyResultResponse {
  code: 0;
  data: unknown & { item: DataTemplateApplyResult; };
  /** Server-owned request correlation id. */
  traceId: string;
}
