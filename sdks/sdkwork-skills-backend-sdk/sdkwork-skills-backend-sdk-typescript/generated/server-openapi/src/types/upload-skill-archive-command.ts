export interface UploadSkillArchiveCommand {
  /** Original archive file name, echoed back in the stored-archive descriptor for operator confirmation. */
  fileName: string;
  /** Base64 of the ZIP archive bytes. The decoded archive is capped at 10 MiB, must contain SKILL.md at its root or in one top-level directory, and is stored content-addressed by its SHA-256. No package or artifact row is created by this operation. */
  archive: string;
}
