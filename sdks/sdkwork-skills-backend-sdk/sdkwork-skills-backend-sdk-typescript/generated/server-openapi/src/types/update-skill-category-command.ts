export interface UpdateSkillCategoryCommand {
  version: string;
  name?: string;
  description?: string | null;
  parentId?: string | null;
  sortWeight?: number;
  iconRef?: string | null;
  tags?: string[];
  attributes?: Record<string, string>;
  permissionCode?: string;
  visible?: boolean;
  status?: 0 | 1;
}
