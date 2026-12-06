export interface UpdateOwnSkillPackageCommand {
  version: string;
  displayName?: string;
  summary?: string | null;
  description?: string | null;
  categories?: string[];
  tags?: string[];
  /** Cover image reference. Omitted leaves it unchanged; an empty string clears it. */
  coverRef?: string;
  /** Full screenshot gallery replacement. Omitted leaves it unchanged; an empty array clears it. */
  screenshotRefs?: string[];
}
