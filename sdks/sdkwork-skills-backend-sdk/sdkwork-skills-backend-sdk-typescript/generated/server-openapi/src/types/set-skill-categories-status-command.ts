export interface SetSkillCategoriesStatusCommand {
  /** Target category status code: `1` enables every disabled category, `0` disables every active one. */
  status: 0 | 1;
  /** Optional category-type narrowing; omitted flips every category type of the tenant. */
  categoryType?: 'skill_market' | 'skills_collection';
}
