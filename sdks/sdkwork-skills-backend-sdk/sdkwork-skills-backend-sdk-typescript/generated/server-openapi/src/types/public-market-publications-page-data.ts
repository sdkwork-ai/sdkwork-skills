import type { PageInfo } from './page-info';
import type { PublicMarketPublicationRecord } from './public-market-publication-record';

export interface PublicMarketPublicationsPageData {
  items: PublicMarketPublicationRecord[];
  pageInfo: PageInfo;
}
