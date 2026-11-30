import type { FeaturedShelfMemberCommand } from './featured-shelf-member-command';

export interface UpsertFeaturedShelfCommand {
  /** Optional when the route carries the scope; the two must agree. */
  scope?: 'skill';
  /** Optional when the route carries the code; the two must agree. */
  shelfCode?: string;
  kind: 'item' | 'collection';
  title: string;
  description?: string | null;
  titleLocales?: Record<string, string>;
  descriptionLocales?: Record<string, string>;
  artworkUrl?: string | null;
  sortOrder?: number;
  visibility?: 'private' | 'tenant' | 'organization' | 'public';
  /** IAM role codes allowed to see this resource. An empty list means every role (the default). */
  allowedRoleCodes?: string[];
  members: FeaturedShelfMemberCommand[];
}
