export interface VisibilityPolicyRecord {
  /** When false every viewer sees the same published catalog; when true a package with role grants is visible only to a viewer holding one of them. */
  roleRestrictionEnabled: boolean;
  version: string;
  updatedAt: string;
  updatedBy: string;
}
