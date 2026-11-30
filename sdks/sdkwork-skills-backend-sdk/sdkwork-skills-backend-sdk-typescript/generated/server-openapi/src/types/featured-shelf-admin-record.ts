import type { FeaturedShelfItemRecord } from './featured-shelf-item-record';

export interface FeaturedShelfAdminRecord {
  id: string;
  uuid: string;
  shelfCode: string;
  scope: 'plugin' | 'skill' | 'mcp' | 'expert';
  kind: 'item' | 'collection';
  title: string;
  description?: string | null;
  titleLocales: Record<string, string>;
  descriptionLocales: Record<string, string>;
  artworkUrl?: string | null;
  sortOrder: number;
  items: FeaturedShelfItemRecord[];
  visibility: 'private' | 'tenant' | 'organization' | 'public';
  /** IAM role codes allowed to see this resource. An empty list means every role (the default). */
  allowedRoleCodes: string[];
}
