export interface CreateSkillCategoryCommand {
  categoryType?: 'skill_market' | 'skills_collection';
  code: string;
  name: string;
  description?: string | null;
  parentId?: string | null;
  sortWeight?: number;
  iconRef?: string;
  tags?: string[];
  attributes?: Record<string, string>;
  permissionCode?: string;
  visible?: boolean;
  status?: 0 | 1;
}
