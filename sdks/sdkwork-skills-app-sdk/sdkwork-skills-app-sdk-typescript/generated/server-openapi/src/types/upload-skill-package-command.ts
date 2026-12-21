export interface UploadSkillPackageCommand {
  /** Original archive file name. Also the fallback package name when the SKILL.md frontmatter names none. */
  fileName: string;
  /** Base64 of the ZIP archive bytes. The decoded archive is capped at 10 MiB; a larger payload or an undecodable value is rejected with the 40003 problem code. */
  archive: string;
  displayName?: string;
  summary?: string | null;
  categories?: string[];
  tags?: string[];
  /** Accepted for wire compatibility. The self-service upload always publishes tenant visibility. */
  visibility?: 'private' | 'tenant' | 'organization' | 'public';
}
