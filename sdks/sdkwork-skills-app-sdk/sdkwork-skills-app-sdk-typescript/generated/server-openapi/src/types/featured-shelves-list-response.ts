import type { FeaturedShelvesPageData } from './featured-shelves-page-data';

export interface FeaturedShelvesListResponse {
  code: 0;
  data: unknown & FeaturedShelvesPageData;
  /** Server-owned request correlation id. */
  traceId: string;
}
