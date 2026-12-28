import { backendApiPath } from './paths';
import type { ApiRequestOptions, HttpClient } from '../http/client';

import type { ApplyCategoryTemplateCommand, ApplyDataTemplateCommand, CategoryTemplateApplyResult, CategoryTemplateCatalog, CreateSkillArtifactCommand, CreateSkillCapabilityCommand, CreateSkillCategoryCommand, CreateSkillPackageCommand, DataTemplateApplyResult, DataTemplateCatalog, FeaturedShelfAdminRecord, FeaturedShelvesPageData, MoveSkillCategoryCommand, PublicMarketPublicationRecord, PublicMarketPublicationsPageData, SdkWorkCommandData, SetSkillCategoriesStatusCommand, SetSkillPackagesStatusCommand, SkillArtifactRecord, SkillArtifactsPageData, SkillBulkSetStatusResult, SkillCapabilitiesPageData, SkillCapabilityRecord, SkillCategoriesPageData, SkillCategoryRecord, SkillPackageRecord, SkillPackagesPageData, SkillPackageSummary, SkillsPageData, UpdateSkillArtifactCommand, UpdateSkillCapabilityCommand, UpdateSkillCategoryCommand, UpdateSkillPackageCommand, UpdateVisibilityPolicyCommand, UploadedSkillArchive, UploadSkillArchiveCommand, UpsertFeaturedShelfCommand, VisibilityPolicyRecord } from '../types';


export interface SkillsFeaturedShelvesPublicListParams {
  scope?: 'skill';
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class SkillsFeaturedShelvesPublicApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** featuredShelves.public.list */
  async list(params?: SkillsFeaturedShelvesPublicListParams, requestOptions?: ApiRequestOptions): Promise<FeaturedShelvesPageData> {
    const query = buildQueryString([
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<FeaturedShelvesPageData>(appendQueryString(backendApiPath(`/skills/featured_shelves/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** featuredShelves.public.import */
  async import(shelfCode: string, requestOptions?: ApiRequestOptions): Promise<FeaturedShelfAdminRecord> {
    return this.client.request<FeaturedShelfAdminRecord>(backendApiPath(`/skills/featured_shelves/public/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }
}

export interface SkillsFeaturedShelvesListParams {
  scope?: 'skill';
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class SkillsFeaturedShelvesApi {
  private client: HttpClient;
  public readonly public: SkillsFeaturedShelvesPublicApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new SkillsFeaturedShelvesPublicApi(client);
  }


/** featuredShelves.list */
  async list(params?: SkillsFeaturedShelvesListParams, requestOptions?: ApiRequestOptions): Promise<FeaturedShelvesPageData> {
    const query = buildQueryString([
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<FeaturedShelvesPageData>(appendQueryString(backendApiPath(`/skills/featured_shelves`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** featuredShelves.update */
  async update(scope: 'skill', shelfCode: string, body: UpsertFeaturedShelfCommand, requestOptions?: ApiRequestOptions): Promise<FeaturedShelfAdminRecord> {
    return this.client.request<FeaturedShelfAdminRecord>(backendApiPath(`/skills/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** featuredShelves.delete */
  async delete(scope: 'skill', shelfCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/skills/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export class SkillsVisibilityPolicyApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** visibilityPolicy.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/skills/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** visibilityPolicy.update */
  async update(body: UpdateVisibilityPolicyCommand, requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/skills/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export class SkillsSkillCategoriesTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillCategories.templates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<CategoryTemplateCatalog> {
    return this.client.request<CategoryTemplateCatalog>(backendApiPath(`/skill_categories/templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** skillCategories.templates.apply */
  async apply(templateCode: string, body: ApplyCategoryTemplateCommand, requestOptions?: ApiRequestOptions): Promise<CategoryTemplateApplyResult> {
    return this.client.request<CategoryTemplateApplyResult>(backendApiPath(`/skill_categories/templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface SkillsSkillCategoriesPublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryType?: 'skill_market' | 'skills_collection';
  status?: 0 | 1;
}

export class SkillsSkillCategoriesPublicApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillCategories.public.list */
  async list(params?: SkillsSkillCategoriesPublicListParams, requestOptions?: ApiRequestOptions): Promise<SkillCategoriesPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_type', value: params?.categoryType, style: 'form', explode: true, allowReserved: false },
      { name: 'status', value: params?.status, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillCategoriesPageData>(appendQueryString(backendApiPath(`/skill_categories/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** skillCategories.public.import */
  async import(categoryId: string, requestOptions?: ApiRequestOptions): Promise<SkillCategoryRecord> {
    return this.client.request<SkillCategoryRecord>(backendApiPath(`/skill_categories/public/${serializePathParameter(categoryId, { name: 'categoryId', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }
}

export interface SkillsSkillCategoriesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryType?: 'skill_market' | 'skills_collection';
  status?: 0 | 1;
}

export class SkillsSkillCategoriesApi {
  private client: HttpClient;
  public readonly public: SkillsSkillCategoriesPublicApi;
  public readonly templates: SkillsSkillCategoriesTemplatesApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new SkillsSkillCategoriesPublicApi(client);
    this.templates = new SkillsSkillCategoriesTemplatesApi(client);
  }


/** skillCategories.list */
  async list(params?: SkillsSkillCategoriesListParams, requestOptions?: ApiRequestOptions): Promise<SkillCategoriesPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_type', value: params?.categoryType, style: 'form', explode: true, allowReserved: false },
      { name: 'status', value: params?.status, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillCategoriesPageData>(appendQueryString(backendApiPath(`/skill_categories`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** skillCategories.create */
  async create(body: CreateSkillCategoryCommand, requestOptions?: ApiRequestOptions): Promise<SkillCategoryRecord> {
    return this.client.request<SkillCategoryRecord>(backendApiPath(`/skill_categories`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** skillCategories.bulkStatus */
  async bulkStatus(body: SetSkillCategoriesStatusCommand, requestOptions?: ApiRequestOptions): Promise<SkillBulkSetStatusResult> {
    return this.client.request<SkillBulkSetStatusResult>(backendApiPath(`/skill_categories/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** skillCategories.retrieve */
  async retrieve(categoryId: string, requestOptions?: ApiRequestOptions): Promise<SkillCategoryRecord> {
    return this.client.request<SkillCategoryRecord>(backendApiPath(`/skill_categories/${serializePathParameter(categoryId, { name: 'categoryId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** skillCategories.update */
  async update(categoryId: string, body: UpdateSkillCategoryCommand, requestOptions?: ApiRequestOptions): Promise<SkillCategoryRecord> {
    return this.client.request<SkillCategoryRecord>(backendApiPath(`/skill_categories/${serializePathParameter(categoryId, { name: 'categoryId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** skillCategories.delete */
  async delete(categoryId: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/skill_categories/${serializePathParameter(categoryId, { name: 'categoryId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** skillCategories.move */
  async move(categoryId: string, body: MoveSkillCategoryCommand, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/skill_categories/${serializePathParameter(categoryId, { name: 'categoryId', style: 'simple', explode: false })}/move`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'command' });
  }
}

export interface SkillsSkillCapabilitiesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class SkillsSkillCapabilitiesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillCapabilities.list */
  async list(params?: SkillsSkillCapabilitiesListParams, requestOptions?: ApiRequestOptions): Promise<SkillCapabilitiesPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillCapabilitiesPageData>(appendQueryString(backendApiPath(`/skill_capabilities`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** skillCapabilities.create */
  async create(body: CreateSkillCapabilityCommand, requestOptions?: ApiRequestOptions): Promise<SkillCapabilityRecord> {
    return this.client.request<SkillCapabilityRecord>(backendApiPath(`/skill_capabilities`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** skillCapabilities.retrieve */
  async retrieve(capabilityId: string, requestOptions?: ApiRequestOptions): Promise<SkillCapabilityRecord> {
    return this.client.request<SkillCapabilityRecord>(backendApiPath(`/skill_capabilities/${serializePathParameter(capabilityId, { name: 'capabilityId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** skillCapabilities.update */
  async update(capabilityId: string, body: UpdateSkillCapabilityCommand, requestOptions?: ApiRequestOptions): Promise<SkillCapabilityRecord> {
    return this.client.request<SkillCapabilityRecord>(backendApiPath(`/skill_capabilities/${serializePathParameter(capabilityId, { name: 'capabilityId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export class SkillsSkillPackagesTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillPackages.templates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<DataTemplateCatalog> {
    return this.client.request<DataTemplateCatalog>(backendApiPath(`/skill_packages/templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** skillPackages.templates.apply */
  async apply(templateCode: string, body: ApplyDataTemplateCommand, requestOptions?: ApiRequestOptions): Promise<DataTemplateApplyResult> {
    return this.client.request<DataTemplateApplyResult>(backendApiPath(`/skill_packages/templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export class SkillsSkillPackagesArtifactContentApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillPackages.artifactContent.retrieve */
  async retrieve(packageId: string, artifactId: string, requestOptions?: ApiRequestOptions): Promise<Blob> {
    return this.client.request<Blob>(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/artifacts/${serializePathParameter(artifactId, { name: 'artifactId', style: 'simple', explode: false })}/download`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'data', binaryResponse: true });
  }
}

export interface SkillsSkillPackagesArtifactsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class SkillsSkillPackagesArtifactsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillPackages.artifacts.list */
  async list(packageId: string, params?: SkillsSkillPackagesArtifactsListParams, requestOptions?: ApiRequestOptions): Promise<SkillArtifactsPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillArtifactsPageData>(appendQueryString(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/artifacts`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** skillPackages.artifacts.create */
  async create(packageId: string, body: CreateSkillArtifactCommand, requestOptions?: ApiRequestOptions): Promise<SkillArtifactRecord> {
    return this.client.request<SkillArtifactRecord>(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/artifacts`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** skillPackages.artifacts.update */
  async update(packageId: string, artifactId: string, body: UpdateSkillArtifactCommand, requestOptions?: ApiRequestOptions): Promise<SkillArtifactRecord> {
    return this.client.request<SkillArtifactRecord>(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/artifacts/${serializePathParameter(artifactId, { name: 'artifactId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface SkillsSkillPackagesSummaryRetrieveParams {
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class SkillsSkillPackagesSummaryApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** skillPackages.summary.retrieve */
  async retrieve(params?: SkillsSkillPackagesSummaryRetrieveParams, requestOptions?: ApiRequestOptions): Promise<SkillPackageSummary> {
    const query = buildQueryString([
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillPackageSummary>(appendQueryString(backendApiPath(`/skill_packages/summary`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'data' });
  }
}

export interface SkillsSkillPackagesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class SkillsSkillPackagesApi {
  private client: HttpClient;
  public readonly summary: SkillsSkillPackagesSummaryApi;
  public readonly artifacts: SkillsSkillPackagesArtifactsApi;
  public readonly artifactContent: SkillsSkillPackagesArtifactContentApi;
  public readonly templates: SkillsSkillPackagesTemplatesApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.summary = new SkillsSkillPackagesSummaryApi(client);
    this.artifacts = new SkillsSkillPackagesArtifactsApi(client);
    this.artifactContent = new SkillsSkillPackagesArtifactContentApi(client);
    this.templates = new SkillsSkillPackagesTemplatesApi(client);
  }


/** skillPackages.list */
  async list(params?: SkillsSkillPackagesListParams, requestOptions?: ApiRequestOptions): Promise<SkillPackagesPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillPackagesPageData>(appendQueryString(backendApiPath(`/skill_packages`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** skillPackages.create */
  async create(body: CreateSkillPackageCommand, requestOptions?: ApiRequestOptions): Promise<SkillPackageRecord> {
    return this.client.request<SkillPackageRecord>(backendApiPath(`/skill_packages`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** skillPackages.bulkStatus */
  async bulkStatus(body: SetSkillPackagesStatusCommand, requestOptions?: ApiRequestOptions): Promise<SkillBulkSetStatusResult> {
    return this.client.request<SkillBulkSetStatusResult>(backendApiPath(`/skill_packages/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** skillPackages.uploadArchive */
  async uploadArchive(body: UploadSkillArchiveCommand, requestOptions?: ApiRequestOptions): Promise<UploadedSkillArchive> {
    return this.client.request<UploadedSkillArchive>(backendApiPath(`/skill_packages/upload_archive`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }

/** skillPackages.retrieve */
  async retrieve(packageId: string, requestOptions?: ApiRequestOptions): Promise<SkillPackageRecord> {
    return this.client.request<SkillPackageRecord>(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** skillPackages.update */
  async update(packageId: string, body: UpdateSkillPackageCommand, requestOptions?: ApiRequestOptions): Promise<SkillPackageRecord> {
    return this.client.request<SkillPackageRecord>(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** skillPackages.delete */
  async delete(packageId: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/skill_packages/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export interface SkillsMarketplacePublicPublicationsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class SkillsMarketplacePublicPublicationsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** marketplace.public.publications.list */
  async list(params?: SkillsMarketplacePublicPublicationsListParams, requestOptions?: ApiRequestOptions): Promise<PublicMarketPublicationsPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<PublicMarketPublicationsPageData>(appendQueryString(backendApiPath(`/skills/public/publications`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }
}

export interface SkillsMarketplacePublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
}

export class SkillsMarketplacePublicApi {
  private client: HttpClient;
  public readonly publications: SkillsMarketplacePublicPublicationsApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.publications = new SkillsMarketplacePublicPublicationsApi(client);
  }


/** marketplace.public.list */
  async list(params?: SkillsMarketplacePublicListParams, requestOptions?: ApiRequestOptions): Promise<SkillsPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillsPageData>(appendQueryString(backendApiPath(`/skills/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** marketplace.public.import */
  async import(packageId: string, requestOptions?: ApiRequestOptions): Promise<SkillPackageRecord> {
    return this.client.request<SkillPackageRecord>(backendApiPath(`/skills/public/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** marketplace.public.publish */
  async publish(packageId: string, requestOptions?: ApiRequestOptions): Promise<PublicMarketPublicationRecord> {
    return this.client.request<PublicMarketPublicationRecord>(backendApiPath(`/skills/public/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/publish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** marketplace.public.unpublish */
  async unpublish(packageId: string, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/skills/public/${serializePathParameter(packageId, { name: 'packageId', style: 'simple', explode: false })}/unpublish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'command' });
  }
}

export interface SkillsMarketplaceListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
}

export class SkillsMarketplaceApi {
  private client: HttpClient;
  public readonly public: SkillsMarketplacePublicApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new SkillsMarketplacePublicApi(client);
  }


/** marketplace.list */
  async list(params?: SkillsMarketplaceListParams, requestOptions?: ApiRequestOptions): Promise<SkillsPageData> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<SkillsPageData>(appendQueryString(backendApiPath(`/skills`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }
}

export class SkillsApi {
  public readonly marketplace: SkillsMarketplaceApi;
  public readonly skillPackages: SkillsSkillPackagesApi;
  public readonly skillCapabilities: SkillsSkillCapabilitiesApi;
  public readonly skillCategories: SkillsSkillCategoriesApi;
  public readonly visibilityPolicy: SkillsVisibilityPolicyApi;
  public readonly featuredShelves: SkillsFeaturedShelvesApi;

  constructor(client: HttpClient) {
    this.marketplace = new SkillsMarketplaceApi(client);
    this.skillPackages = new SkillsSkillPackagesApi(client);
    this.skillCapabilities = new SkillsSkillCapabilitiesApi(client);
    this.skillCategories = new SkillsSkillCategoriesApi(client);
    this.visibilityPolicy = new SkillsVisibilityPolicyApi(client);
    this.featuredShelves = new SkillsFeaturedShelvesApi(client);
  }

}

export function createSkillsApi(client: HttpClient): SkillsApi {
  return new SkillsApi(client);
}

function appendQueryString(path: string, rawQueryString: string): string {
  const query = rawQueryString.replace(/^\?+/, '');
  if (!query) {
    return path;
  }
  return path.includes('?') ? `${path}&${query}` : `${path}?${query}`;
}

interface PathParameterSpec {
  name: string;
  style: string;
  explode: boolean;
}

function serializePathParameter(value: unknown, spec: PathParameterSpec): string {
  if (value === undefined || value === null) {
    return '';
  }

  const style = spec.style || 'simple';
  if (Array.isArray(value)) {
    return serializePathArray(spec.name, value, style, spec.explode);
  }
  if (typeof value === 'object') {
    return serializePathObject(spec.name, value as Record<string, unknown>, style, spec.explode);
  }
  return pathPrefix(spec.name, style, false) + encodePathValue(serializePathPrimitive(value));
}

function serializePathArray(name: string, values: unknown[], style: string, explode: boolean): string {
  const serialized = values
    .filter((item) => item !== undefined && item !== null)
    .map((item) => encodePathValue(serializePathPrimitive(item)));
  if (serialized.length === 0) {
    return pathPrefix(name, style, false);
  }
  if (style === 'matrix') {
    return explode
      ? serialized.map((item) => `;${name}=${item}`).join('')
      : `;${name}=${serialized.join(',')}`;
  }
  return pathPrefix(name, style, false) + serialized.join(explode ? '.' : ',');
}

function serializePathObject(name: string, value: Record<string, unknown>, style: string, explode: boolean): string {
  const entries = Object.entries(value).filter(([, entryValue]) => entryValue !== undefined && entryValue !== null);
  if (entries.length === 0) {
    return pathPrefix(name, style, true);
  }
  if (style === 'matrix') {
    return explode
      ? entries.map(([key, entryValue]) => `;${encodePathValue(key)}=${encodePathValue(serializePathPrimitive(entryValue))}`).join('')
      : `;${name}=${entries.flatMap(([key, entryValue]) => [encodePathValue(key), encodePathValue(serializePathPrimitive(entryValue))]).join(',')}`;
  }
  const serialized = explode
    ? entries.map(([key, entryValue]) => `${encodePathValue(key)}=${encodePathValue(serializePathPrimitive(entryValue))}`).join(style === 'label' ? '.' : ',')
    : entries.flatMap(([key, entryValue]) => [encodePathValue(key), encodePathValue(serializePathPrimitive(entryValue))]).join(',');
  return pathPrefix(name, style, true) + serialized;
}

function pathPrefix(name: string, style: string, _objectValue: boolean): string {
  if (style === 'label') return '.';
  if (style === 'matrix') return `;${name}`;
  return '';
}

function encodePathValue(value: string): string {
  return encodeURIComponent(value);
}

function serializePathPrimitive(value: unknown): string {
  if (value instanceof Date) {
    return value.toISOString();
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}
interface QueryParameterSpec {
  name: string;
  value: unknown;
  style: string;
  explode: boolean;
  allowReserved: boolean;
  contentType?: string;
}

function buildQueryString(parameters: QueryParameterSpec[]): string {
  const pairs: string[] = [];
  for (const parameter of parameters) {
    appendSerializedParameter(pairs, parameter);
  }
  return pairs.join('&');
}

function appendSerializedParameter(pairs: string[], parameter: QueryParameterSpec): void {
  if (parameter.value === undefined || parameter.value === null) {
    return;
  }

  if (parameter.contentType) {
    pairs.push(`${encodeQueryComponent(parameter.name)}=${encodeQueryValue(JSON.stringify(parameter.value), parameter.allowReserved)}`);
    return;
  }

  const style = parameter.style || 'form';
  if (style === 'deepObject') {
    appendDeepObjectParameter(pairs, parameter.name, parameter.value, parameter.allowReserved);
    return;
  }

  if (Array.isArray(parameter.value)) {
    appendArrayParameter(pairs, parameter.name, parameter.value, style, parameter.explode, parameter.allowReserved);
    return;
  }

  if (typeof parameter.value === 'object') {
    appendObjectParameter(pairs, parameter.name, parameter.value as Record<string, unknown>, style, parameter.explode, parameter.allowReserved);
    return;
  }

  pairs.push(`${encodeQueryComponent(parameter.name)}=${encodeQueryValue(serializePrimitive(parameter.value), parameter.allowReserved)}`);
}

function appendArrayParameter(
  pairs: string[],
  name: string,
  value: unknown[],
  style: string,
  explode: boolean,
  allowReserved: boolean,
): void {
  const values = value
    .filter((item) => item !== undefined && item !== null)
    .map((item) => serializePrimitive(item));
  if (values.length === 0) {
    return;
  }

  if (style === 'form' && explode) {
    for (const item of values) {
      pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(item, allowReserved)}`);
    }
    return;
  }

  pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(values.join(','), allowReserved)}`);
}

function appendObjectParameter(
  pairs: string[],
  name: string,
  value: Record<string, unknown>,
  style: string,
  explode: boolean,
  allowReserved: boolean,
): void {
  const entries = Object.entries(value).filter(([, entryValue]) => entryValue !== undefined && entryValue !== null);
  if (entries.length === 0) {
    return;
  }

  if (style === 'form' && explode) {
    for (const [key, entryValue] of entries) {
      pairs.push(`${encodeQueryComponent(key)}=${encodeQueryValue(serializePrimitive(entryValue), allowReserved)}`);
    }
    return;
  }

  const serialized = entries.flatMap(([key, entryValue]) => [key, serializePrimitive(entryValue)]).join(',');
  pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(serialized, allowReserved)}`);
}

function appendDeepObjectParameter(
  pairs: string[],
  name: string,
  value: unknown,
  allowReserved: boolean,
): void {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(serializePrimitive(value), allowReserved)}`);
    return;
  }

  for (const [key, entryValue] of Object.entries(value as Record<string, unknown>)) {
    if (entryValue === undefined || entryValue === null) {
      continue;
    }
    pairs.push(`${encodeQueryComponent(`${name}[${key}]`)}=${encodeQueryValue(serializePrimitive(entryValue), allowReserved)}`);
  }
}

function serializePrimitive(value: unknown): string {
  if (value instanceof Date) {
    return value.toISOString();
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}

function encodeQueryComponent(value: string): string {
  return encodeURIComponent(value);
}

function encodeQueryValue(value: string, allowReserved: boolean): string {
  const encoded = encodeURIComponent(value);
  if (!allowReserved) {
    return encoded;
  }
  return encoded.replace(/%3A/gi, ':')
    .replace(/%2F/gi, '/')
    .replace(/%3F/gi, '?')
    .replace(/%23/gi, '#')
    .replace(/%5B/gi, '[')
    .replace(/%5D/gi, ']')
    .replace(/%40/gi, '@')
    .replace(/%21/gi, '!')
    .replace(/%24/gi, '$')
    .replace(/%26/gi, '&')
    .replace(/%27/gi, "'")
    .replace(/%28/gi, '(')
    .replace(/%29/gi, ')')
    .replace(/%2A/gi, '*')
    .replace(/%2B/gi, '+')
    .replace(/%2C/gi, ',')
    .replace(/%3B/gi, ';')
    .replace(/%3D/gi, '=');
}
