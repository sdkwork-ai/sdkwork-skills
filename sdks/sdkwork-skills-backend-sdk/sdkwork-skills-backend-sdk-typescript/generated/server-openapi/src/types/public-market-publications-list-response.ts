import type { PublicMarketPublicationsPageData } from './public-market-publications-page-data';

export interface PublicMarketPublicationsListResponse {
  code: 0;
  data: unknown & PublicMarketPublicationsPageData;
  /** Server-owned request correlation id. */
  traceId: string;
}
