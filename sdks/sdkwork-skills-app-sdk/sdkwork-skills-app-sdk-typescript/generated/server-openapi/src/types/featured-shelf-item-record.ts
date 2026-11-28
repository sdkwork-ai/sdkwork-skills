export interface FeaturedShelfItemRecord {
  /** The owning catalog's key for the record, such as a skill package key. */
  itemKey: string;
  sortOrder: number;
  /** Whether a one-click collection install includes this member. */
  installWithCollection: boolean;
  displayName?: string | null;
  displayDescription?: string | null;
}
