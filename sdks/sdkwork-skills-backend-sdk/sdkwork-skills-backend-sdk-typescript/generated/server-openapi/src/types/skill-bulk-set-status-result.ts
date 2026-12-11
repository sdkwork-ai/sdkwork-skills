export interface SkillBulkSetStatusResult {
  /** Rows moved by the flip; `0` when nothing sat at the source status (the command is idempotent). */
  updatedCount: number;
  sourceStatus: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  targetStatus: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
}
