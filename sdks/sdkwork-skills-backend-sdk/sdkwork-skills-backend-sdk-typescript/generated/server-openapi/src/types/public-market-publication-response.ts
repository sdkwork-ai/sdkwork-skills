import type { PublicMarketPublicationResourceData } from './public-market-publication-resource-data';

export interface PublicMarketPublicationResponse {
  code: 0;
  data: unknown & PublicMarketPublicationResourceData;
  /** Server-owned request correlation id. */
  traceId: string;
}
