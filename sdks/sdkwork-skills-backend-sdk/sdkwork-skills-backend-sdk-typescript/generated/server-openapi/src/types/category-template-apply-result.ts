import type { SkillCategoryRecord } from './skill-category-record';

export interface CategoryTemplateApplyResult {
  templateCode: string;
  templateVersion: string;
  industryCode: string;
  createdCount: number;
  reusedCount: number;
  totalCount: number;
  items: SkillCategoryRecord[];
}
