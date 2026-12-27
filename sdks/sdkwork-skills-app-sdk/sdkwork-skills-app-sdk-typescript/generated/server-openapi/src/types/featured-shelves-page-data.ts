import type { FeaturedShelfRecord } from './featured-shelf-record';
import type { PageInfo } from './page-info';

export interface FeaturedShelvesPageData {
  items: FeaturedShelfRecord[];
  pageInfo: PageInfo;
}
