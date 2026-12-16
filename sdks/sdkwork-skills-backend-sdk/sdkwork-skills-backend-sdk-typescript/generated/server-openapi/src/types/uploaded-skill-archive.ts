export interface UploadedSkillArchive {
  /** Bare file name of the stored archive: its lowercase SHA-256 followed by .zip. Use it as the upload artifact source storageKey. */
  storageKey: string;
  checksumSha256: string;
  sizeBytes: string;
  fileName: string;
  /** Detected SKILL.md path inside the ZIP (at the root or inside its single top-level directory); the suggested artifact entrypoint. */
  skillFilePath: string;
  /** SKILL.md frontmatter name, when declared. */
  name: string | null;
  /** SKILL.md frontmatter description, when declared. */
  description: string | null;
}
