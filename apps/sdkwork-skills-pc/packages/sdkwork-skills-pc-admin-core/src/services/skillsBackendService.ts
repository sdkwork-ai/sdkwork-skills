import type {
  CreateSkillArtifactCommand,
  CreateSkillCapabilityCommand,
  CreateSkillCategoryCommand,
  CreateSkillPackageCommand,
  FeaturedShelfAdminRecord,
  FeaturedShelvesPageData,
  SetSkillCategoriesStatusCommand,
  SetSkillPackagesStatusCommand,
  SkillArtifactRecord,
  SkillBulkSetStatusResult,
  SkillArtifactsPageData,
  SkillCapabilitiesPageData,
  SkillCapabilityRecord,
  SkillCategoriesPageData,
  SkillCategoryRecord,
  SkillPackageRecord,
  SkillPackagesPageData,
  UpdateSkillCapabilityCommand,
  UpdateSkillCategoryCommand,
  UpdateSkillPackageCommand,
  UpdateVisibilityPolicyCommand,
  UpsertFeaturedShelfCommand,
  VisibilityPolicyRecord,
} from '@sdkwork/skills-backend-sdk';

import type { SkillsBackendClients } from '../clients';

/**
 * Artifact record as the backend serves it. The backend union includes the
 * app-upload source variant the app SDK type predates, so admin surfaces
 * that list backend artifacts keep this alias instead of the app record.
 */
export type BackendSkillArtifactRecord = SkillArtifactRecord;

/**
 * List query parameters of the managed package catalog.
 *
 * The backend list accepts the shared catalog view filters
 * (`category_code`, `role_codes`) plus `q`/`page`/`page_size`; the admin page
 * passes them through rather than filtering a fully loaded page in memory, so
 * the page and its totals agree.
 */
export type ManagedSkillPackagesListParams = Parameters<
  SkillsBackendClients['backend']['skills']['skillPackages']['list']
>[0];

/** Category list query parameters of the generated backend client. */
export type ManagedSkillCategoriesListParams = Parameters<
  SkillsBackendClients['backend']['skills']['skillCategories']['list']
>[0];

/** Artifact list query parameters of the generated backend client. */
export type ManagedSkillArtifactsListParams = Parameters<
  SkillsBackendClients['backend']['skills']['skillPackages']['artifacts']['list']
>[1];

export async function listManagedSkillPackages(
  clients: SkillsBackendClients,
  params?: ManagedSkillPackagesListParams,
): Promise<SkillPackagesPageData> {
  return clients.backend.skills.skillPackages.list(params);
}

export async function listManagedSkillCategories(
  clients: SkillsBackendClients,
  params?: ManagedSkillCategoriesListParams,
): Promise<SkillCategoriesPageData> {
  return clients.backend.skills.skillCategories.list(params);
}

export async function createSkillPackage(
  clients: SkillsBackendClients,
  input: CreateSkillPackageCommand,
): Promise<SkillPackageRecord> {
  return clients.backend.skills.skillPackages.create(input);
}

export async function updateSkillPackage(
  clients: SkillsBackendClients,
  packageId: string,
  input: UpdateSkillPackageCommand,
): Promise<SkillPackageRecord> {
  return clients.backend.skills.skillPackages.update(packageId, input);
}

export async function deleteSkillPackage(
  clients: SkillsBackendClients,
  packageId: string,
): Promise<void> {
  return clients.backend.skills.skillPackages.delete(packageId);
}

/**
 * Tenant-wide bulk package enable/disable in one backend statement: `active`
 * enables every disabled package, `disabled` disables every active one.
 * Drafts and archived packages never move.
 */
export async function setSkillPackagesStatus(
  clients: SkillsBackendClients,
  input: SetSkillPackagesStatusCommand,
): Promise<SkillBulkSetStatusResult> {
  return clients.backend.skills.skillPackages.bulkStatus.update(input);
}

/**
 * Tenant-wide bulk category enable/disable, scoped to the caller's tenant.
 */
export async function setSkillCategoriesStatus(
  clients: SkillsBackendClients,
  input: SetSkillCategoriesStatusCommand,
): Promise<SkillBulkSetStatusResult> {
  return clients.backend.skills.skillCategories.bulkStatus.update(input);
}

/** Reads the tenant's role-restriction switch for the skill catalog. */
export async function getVisibilityPolicy(
  clients: SkillsBackendClients,
): Promise<VisibilityPolicyRecord> {
  return clients.backend.skills.visibilityPolicy.retrieve();
}

/** Flips the tenant's role-restriction switch with optimistic concurrency. */
export async function updateVisibilityPolicy(
  clients: SkillsBackendClients,
  input: UpdateVisibilityPolicyCommand,
): Promise<VisibilityPolicyRecord> {
  return clients.backend.skills.visibilityPolicy.update(input);
}

export async function listPackageArtifacts(
  clients: SkillsBackendClients,
  packageId: string,
  params?: ManagedSkillArtifactsListParams,
): Promise<SkillArtifactsPageData> {
  return clients.backend.skills.skillPackages.artifacts.list(packageId, params);
}

export async function createSkillArtifact(
  clients: SkillsBackendClients,
  packageId: string,
  input: CreateSkillArtifactCommand,
): Promise<SkillArtifactRecord> {
  return clients.backend.skills.skillPackages.artifacts.create(packageId, input);
}

export async function listSkillCapabilities(
  clients: SkillsBackendClients,
): Promise<SkillCapabilitiesPageData> {
  return clients.backend.skills.skillCapabilities.list();
}

export async function createSkillCapability(
  clients: SkillsBackendClients,
  input: CreateSkillCapabilityCommand,
): Promise<SkillCapabilityRecord> {
  return clients.backend.skills.skillCapabilities.create(input);
}

export async function updateSkillCapability(
  clients: SkillsBackendClients,
  capabilityId: string,
  input: UpdateSkillCapabilityCommand,
): Promise<SkillCapabilityRecord> {
  return clients.backend.skills.skillCapabilities.update(capabilityId, input);
}

export async function createSkillCategory(
  clients: SkillsBackendClients,
  input: CreateSkillCategoryCommand,
): Promise<SkillCategoryRecord> {
  return clients.backend.skills.skillCategories.create(input);
}

/**
 * Updates an existing Skill category.
 *
 * The category `code` is immutable after creation — the write contract
 * (`UpdateSkillCategoryCommand`) carries no `code` field, and the console binds
 * `permissionCode` to the code at creation time
 * (`packageManagePermissionForCategory`). Renaming is therefore out of scope
 * here; admins adjust the display name, description, sort weight, and status.
 * `version` is required for optimistic concurrency and comes from the record
 * being edited.
 */
export async function updateSkillCategory(
  clients: SkillsBackendClients,
  categoryId: string,
  input: UpdateSkillCategoryCommand,
): Promise<SkillCategoryRecord> {
  return clients.backend.skills.skillCategories.update(categoryId, input);
}

/**
 * Soft-deletes one category. The backend refuses a category that still owns a
 * subtree or that skills are filed under, and surfaces the reason as a problem
 * detail the caller displays verbatim.
 */
export async function deleteSkillCategory(
  clients: SkillsBackendClients,
  categoryId: string,
): Promise<void> {
  await clients.backend.skills.skillCategories.delete(categoryId);
}

/** Moves one category one position up or down among its siblings. */
export async function moveSkillCategory(
  clients: SkillsBackendClients,
  categoryId: string,
  direction: 'up' | 'down',
): Promise<void> {
  await clients.backend.skills.skillCategories.move(categoryId, { direction });
}

/** Curated Skill shelves with the governance columns the Admin page edits. */
export async function listFeaturedShelves(
  clients: SkillsBackendClients,
  params?: { page?: number; pageSize?: number; q?: string },
): Promise<FeaturedShelvesPageData> {
  return clients.backend.skills.featuredShelves.list({ scope: 'skill', ...params });
}

/**
 * Places or replaces one curated Skill shelf and its whole member set.
 *
 * The route names the shelf, so the command carries the body fields only; a
 * repeated request with the same member set is idempotent.
 */
export async function upsertFeaturedShelf(
  clients: SkillsBackendClients,
  shelfCode: string,
  input: UpsertFeaturedShelfCommand,
): Promise<FeaturedShelfAdminRecord> {
  return clients.backend.skills.featuredShelves.update('skill', shelfCode, input);
}

/** Removes one curated shelf and its members. A missing shelf is not an error. */
export async function deleteFeaturedShelf(
  clients: SkillsBackendClients,
  shelfCode: string,
): Promise<void> {
  await clients.backend.skills.featuredShelves.delete('skill', shelfCode);
}
