export interface UpdateSkillPackageCommand {
  version: string;
  displayName?: string;
  summary?: string | null;
  description?: string | null;
  categories?: string[];
  tags?: string[];
  /** IAM role codes allowed to see this resource. An empty list means every role (the default). */
  allowedRoleCodes?: string[];
  /** Cover image reference. Omitted leaves it unchanged; an empty string clears it. */
  coverRef?: string;
  /** Full screenshot gallery replacement. Omitted leaves it unchanged; an empty array clears it. */
  screenshotRefs?: string[];
  status?: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  visibility?: 'private' | 'tenant' | 'organization' | 'public';
  featured?: boolean;
  sortWeight?: number;
}
