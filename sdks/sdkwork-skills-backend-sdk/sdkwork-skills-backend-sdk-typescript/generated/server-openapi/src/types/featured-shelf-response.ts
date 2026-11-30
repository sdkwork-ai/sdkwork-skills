import type { FeaturedShelfResourceData } from './featured-shelf-resource-data';

export interface FeaturedShelfResponse {
  code: 0;
  data: unknown & FeaturedShelfResourceData;
  /** Server-owned request correlation id. */
  traceId: string;
}
