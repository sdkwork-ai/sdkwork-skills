export interface SkillCategoryRecord {
  id: string;
  uuid: string;
  tenantId: string;
  organizationId: string;
  categoryType: 'skill_market' | 'skills_collection';
  code: string;
  name: string;
  description?: string | null;
  parentId?: string | null;
  sortWeight: number;
  iconRef: string | null;
  tags: string[];
  attributes: Record<string, string>;
  permissionCode: string;
  visible: boolean;
  status: 0 | 1;
  version: string;
  createdAt: string;
  updatedAt: string;
}
