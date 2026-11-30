export interface FeaturedShelfMemberCommand {
  /** The owning catalog's key for one member: a Skill packageKey here. */
  itemKey: string;
  sortOrder?: number;
  installWithCollection?: boolean;
  displayName?: string | null;
  displayDescription?: string | null;
}
