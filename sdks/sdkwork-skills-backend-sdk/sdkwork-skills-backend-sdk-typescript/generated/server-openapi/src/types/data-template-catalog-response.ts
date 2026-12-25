import type { DataTemplateCatalog } from './data-template-catalog';

export interface DataTemplateCatalogResponse {
  code: 0;
  data: unknown & { item: DataTemplateCatalog; };
  /** Server-owned request correlation id. */
  traceId: string;
}
