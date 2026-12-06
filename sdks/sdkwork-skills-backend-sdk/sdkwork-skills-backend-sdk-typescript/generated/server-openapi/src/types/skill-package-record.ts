export interface SkillPackageRecord {
  id: string;
  uuid: string;
  tenantId: string;
  organizationId: string;
  ownerUserId: string;
  skillKey: string;
  packageKey: string;
  code: string;
  displayName: string;
  summary?: string | null;
  description?: string | null;
  categories: string[];
  tags: string[];
  /** IAM role codes allowed to see this resource. An empty list means every role (the default). */
  allowedRoleCodes: string[];
  /** Image reference: a drive://spaces/{spaceId}/nodes/{nodeId} Drive reference or an absolute http(s) URL. */
  coverRef: string;
  /** Ordered screenshot gallery of the skill package (at most eight images), shown like App Store screenshots. */
  screenshotRefs: string[];
  status: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  visibility: 'private' | 'tenant' | 'organization' | 'public';
  featured: boolean;
  sortWeight: number;
  version: string;
  createdAt: string;
  updatedAt: string;
  deletedAt?: string | null;
}
