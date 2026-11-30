import type { FeaturedShelfAdminRecord } from './featured-shelf-admin-record';
import type { PageInfo } from './page-info';

export interface FeaturedShelvesPageData {
  items: FeaturedShelfAdminRecord[];
  pageInfo: PageInfo;
}
