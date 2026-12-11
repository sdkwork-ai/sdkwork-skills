export interface SetSkillPackagesStatusCommand {
  /** Target status: `active` enables every disabled package, `disabled` disables every active one. The source status is derived from the target; drafts and archived packages never move. */
  status: 'active' | 'disabled';
}
