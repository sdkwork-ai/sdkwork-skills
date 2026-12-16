import { useEffect, useId, useMemo, useState, type FormEvent, type KeyboardEvent, type ReactNode } from 'react';
import {
  useSkillsClients,
  type CreatePackageInput,
  type SkillArtifactSource,
  type SkillCategoryRecord,
  type SkillPackageRecord,
} from '@sdkwork/skills-pc-core';
import type { DriveUploadImageService, DriveUploadImageValue } from '@sdkwork/drive-upload-image-core';
import {
  DriveUploadImage,
  DriveUploadImageList,
  useDriveUploadImageController,
  useDriveUploadImageSnapshot,
} from 'sdkwork-drive-pc-upload-image';
import {
  canManagePackagesInCategories,
  createSkillArtifact,
  createSkillPackage,
  deleteSkillPackage,
  getVisibilityPolicy,
  listManagedSkillCategories,
  listManagedSkillPackages,
  normalizeAllowedRoleCodes,
  setSkillPackagesStatus,
  updateSkillPackage,
  updateVisibilityPolicy,
  type VisibilityPolicyRecord,
} from '@sdkwork/skills-pc-admin-core';
import type { ManagedSkillPackagesListParams } from '@sdkwork/skills-pc-admin-core';

import {
  AdminListPagination,
  DEFAULT_ADMIN_LIST_PAGE_SIZE,
} from './components/AdminListPagination.tsx';
import { ConfirmModal, SurfaceDrawer } from './components/SurfaceOverlay.tsx';
import { RowActionsMenu } from './components/RowActionsMenu.tsx';
import { ArtifactSourceField } from './components/ArtifactSourceField.tsx';
import { ArtifactSourcesField } from './components/ArtifactSourceField.tsx';
import { CategoryMultiSelect } from './components/CategoryMultiSelect.tsx';
import { RoleMultiSelect } from './components/RoleMultiSelect.tsx';
import { useSkillsAdminCopy } from './copy/skillsAdminCopy';
import { SkillsFeaturedPage } from './pages/SkillsFeaturedPage';
import {
  createSkillPackageCoverService,
  createSkillPackageScreenshotService,
} from './services/skillPackageMediaService';

export {
  SKILLS_ADMIN_COPY,
  useSkillsAdminCopy,
  useSkillsAdminLocale,
  type SkillsAdminCopy,
} from './copy/skillsAdminCopy';

export {
  SelectionField,
  type SelectionChip,
  type SelectionFieldProps,
} from './components/SelectionField';
export {
  SelectionModal,
  type SelectionModalProps,
  type SelectionOption,
} from './components/SelectionModal';
/*
 * Overlay primitives are part of the admin package's public surface: the
 * capability admin package (`@sdkwork/skills-pc-admin-skill`) owns sibling
 * management pages and must render the same right-side drawer and confirm
 * dialog instead of keeping a second, unstyled copy of its own.
 */
export {
  ConfirmModal,
  SurfaceDrawer,
  type ConfirmModalProps,
  type SurfaceDrawerProps,
} from './components/SurfaceOverlay';
export {
  ArtifactSourceField,
  type ArtifactSourceFieldProps,
} from './components/ArtifactSourceField';
export {
  ArtifactSourcesField,
  type ArtifactSourcesFieldProps,
} from './components/ArtifactSourceField';
/*
 * The capability admin package (`@sdkwork/skills-pc-admin-skill`) renders the
 * sibling category lists, whose action cells have to offer exactly the same
 * overflow menu as the package catalog: one trigger per row instead of a wall
 * of buttons, with the same commands in the same order.
 */
export {
  RowActionsMenu,
  type RowActionsMenuItem,
  type RowActionsMenuProps,
} from './components/RowActionsMenu';
export { SkillsFeaturedPage } from './pages/SkillsFeaturedPage';

const INPUT_CLASS =
  'w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60';
const LABEL_TEXT_CLASS = 'text-xs font-medium text-zinc-400';
const SECONDARY_BUTTON_CLASS =
  'rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-700/60 disabled:opacity-60';
const PRIMARY_BUTTON_CLASS =
  'rounded-md bg-blue-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-blue-500 disabled:opacity-60';
const ALERT_CLASS = 'admin-alert admin-alert--error';
const VISIBILITY_OPTIONS = ['private', 'organization', 'tenant', 'public'] as const;
type SkillVisibility = (typeof VISIBILITY_OPTIONS)[number];
type SkillPackageStatus = SkillPackageRecord['status'];
type ToggleablePackageStatus = Extract<SkillPackageStatus, 'active' | 'disabled'>;

/** Statuses the admin lifecycle filter offers; soft-deleted rows are never listable. */
const LIFECYCLE_FILTER_OPTIONS = ['draft', 'active', 'disabled', 'archived'] as const;

/**
 * The tab strip's primary action, as a host sees it.
 *
 * `id` names the tab the action belongs to, so a host that renders the action
 * itself (rather than the ready-made `node`) can build its own button without
 * re-deriving "which tab is active" from page internals.
 */
export interface SkillAdminTabAction {
  tab: 'catalog' | 'featured';
  id: 'create-package' | 'create-featured-shelf';
  label: string;
  run: () => void;
  /** The page's own primary button; a host slot may render it as-is. */
  node: ReactNode;
}

type CreatePackageForm = Omit<CreatePackageInput, 'initialArtifact'> & {
  initialArtifact: Omit<CreatePackageInput['initialArtifact'], 'source'>;
};

/**
 * `drive://` references are stable Drive identities, not delivery URLs, so they
 * cannot be used as an `<img>` source. Only an absolute http(s) URL is rendered
 * directly; every other reference falls back to a placeholder.
 */
function isHttpImageRef(reference: string): boolean {
  return /^https?:\/\//i.test(reference);
}

/**
 * Cover thumbnail of one skill package row.
 *
 * `http(s)` references render directly; a `drive://` identity is resolved
 * through the package cover service's bounded preview reader so the uploaded
 * cover renders instead of falling back to the placeholder.
 */
function SkillCoverThumb({
  reference,
  name,
  service,
  alt,
  noCover,
}: {
  reference: string;
  name: string;
  service: DriveUploadImageService;
  alt: string;
  noCover: string;
}): ReactNode {
  const [preview, setPreview] = useState<string | null>(() =>
    isHttpImageRef(reference) ? reference : null,
  );

  useEffect(() => {
    if (!reference) {
      setPreview(null);
      return;
    }
    if (isHttpImageRef(reference)) {
      setPreview(reference);
      return;
    }
    let active = true;
    service
      .resolvePreview({ uri: reference })
      .then((url) => {
        if (active) setPreview(url);
      })
      .catch(() => {
        if (active) setPreview(null);
      });
    return () => {
      active = false;
    };
  }, [reference, service]);

  if (preview !== null) {
    return (
      <img
        src={preview}
        alt={alt}
        className="h-10 w-10 rounded object-cover transition-transform duration-200 hover:scale-110"
        loading="lazy"
      />
    );
  }
  return (
    <span
      role="img"
      aria-label={reference ? alt : noCover}
      title={reference ? name : noCover}
      className="flex h-10 w-10 items-center justify-center rounded border border-slate-200 bg-slate-50 text-slate-400 dark:border-zinc-700 dark:bg-zinc-800"
    >
      <svg
        aria-hidden="true"
        viewBox="0 0 24 24"
        className="h-5 w-5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
      >
        <rect x="3" y="4" width="18" height="16" rx="2" />
        <circle cx="9" cy="10" r="1.5" />
        <path d="m4 18 5-5 3 3 3-3 4 4" />
      </svg>
    </span>
  );
}

/** Maps a stored reference back into the controlled upload-field value. */
function packageMediaValue(uri: string): DriveUploadImageValue {
  return {
    uri,
    source: isHttpImageRef(uri) ? 'external' : 'drive',
    metadata: {},
  };
}

/**
 * One form field.
 *
 * The label sits in a fixed leading column beside the control so a stack of
 * fields reads as one aligned form and every control starts on the same left
 * edge. `stacked` keeps the label above the control for a field that genuinely
 * needs the whole drawer width.
 */
function Field({
  label,
  hint,
  children,
  layout = 'inline',
}: {
  label: string;
  hint?: string;
  children: ReactNode;
  layout?: 'inline' | 'stacked';
}) {
  return (
    <label className={layout === 'inline' ? 'admin-field--inline' : 'admin-field--stacked'}>
      <span className={LABEL_TEXT_CLASS}>{label}</span>
      {children}
      {hint ? <span className="text-xs text-zinc-500">{hint}</span> : null}
    </label>
  );
}

/**
 * Visible category options for the filter select.
 *
 * A category can be hidden or retired after it was selected; keeping the
 * selected value as an option prevents the select from rendering blank while
 * the package list stays filtered by that code.
 */
function activeCategoryOptions(
  categories: readonly SkillCategoryRecord[],
  selected: string,
): { value: string; label: string }[] {
  const options = categories
    .filter((category) => category.visible && category.status === 1)
    .slice()
    .sort((left, right) => left.sortWeight - right.sortWeight)
    .map((category) => ({ value: category.code, label: category.name }));
  if (selected.length > 0 && !options.some((option) => option.value === selected)) {
    const retained = categories.find((category) => category.code === selected);
    options.push({ value: selected, label: retained?.name ?? selected });
  }
  return options;
}

function packageStatusBadgeClass(status: SkillPackageStatus): string {
  if (status === 'active') return 'admin-badge admin-badge--success';
  if (status === 'archived') return 'admin-badge admin-badge--warning';
  if (status === 'deleted') return 'admin-badge admin-badge--danger';
  return 'admin-badge admin-badge--neutral';
}

export function AdminSkillsPage({
  grantedPermissions = [],
  roleCodes = [],
  assignableRoles,
  initialEditPackageId = null,
  capabilityActions,
  actions,
  actionsSlot,
}: {
  grantedPermissions?: readonly string[];
  roleCodes?: readonly string[];
  /** Tenant IAM role catalog; the picker falls back to the built-in set. */
  assignableRoles?: readonly { code: string; label: string }[];
  initialEditPackageId?: string | null;
  /**
   * Host-provided row actions for one Skill package.
   *
   * "Set featured" and "add to collection" are curated-placement decisions
   * owned by the composing console (its featured shelves and its collection
   * catalog), so the package catalog renders the slots the host fills rather
   * than reaching into another package's transport. Omitting them leaves the
   * row with its own edit/delete actions only.
   */
  capabilityActions?: ReactNode | ((item: SkillPackageRecord) => ReactNode);
  /**
   * Host actions rendered at the right end of the tab strip, for a host that
   * already draws the page frame and wants its own primary actions there.
   *
   * The page's own primary action ("Create package") is published through
   * {@link AdminSkillsPageProps.actionsSlot} instead of a duplicated header
   * button, so the action always sits beside the tab it belongs to.
   */
  actions?: ReactNode;
  /**
   * Renders the active tab's primary action beside the tab strip.
   *
   * The host receives the action of the tab in front of the operator — create
   * package for the catalog, create shelf for the featured curation — and
   * decides where it lives. This is the slot form of
   * {@link AdminSkillsPageProps.actions}; when both are given, the slot wins.
   */
  actionsSlot?: (action: SkillAdminTabAction) => ReactNode;
}) {
  const copy = useSkillsAdminCopy();
  const clients = useSkillsClients();
  const coverPreviewService = useMemo(
    () => createSkillPackageCoverService(clients.drive),
    [clients.drive],
  );
  const coverUploadService = useMemo(
    () => createSkillPackageCoverService(clients.drive),
    [clients.drive],
  );
  const screenshotUploadService = useMemo(
    () => createSkillPackageScreenshotService(clients.drive),
    [clients.drive],
  );
  const createFormId = useId();
  const editFormId = useId();
  const [packages, setPackages] = useState<SkillPackageRecord[]>([]);
  const [categories, setCategories] = useState<SkillCategoryRecord[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [artifactSourceKey, setArtifactSourceKey] = useState(0);
  // Every source the operator filled in the create drawer. The first becomes
  // the package's initial artifact; the rest are attached right after the
  // package exists, so the three sources are not mutually exclusive.
  const [artifactSources, setArtifactSources] = useState<SkillArtifactSource[]>([]);
  const [createOpen, setCreateOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<SkillPackageRecord | null>(null);
  const [coverUploading, setCoverUploading] = useState(false);
  /**
   * Gallery controller owned by the page so Save can observe an in-flight
   * upload; saving mid-upload would persist the previous gallery.
   */
  const screenshotController = useDriveUploadImageController({
    service: screenshotUploadService,
    maxFiles: 8,
    replaceOnMax: false,
    accept: ['image/*'],
    resolveAppResourceId: () => editTarget?.id ?? null,
    onUploaded: (values) =>
      setEditTarget((current) =>
        current ? { ...current, screenshotRefs: values.map((value) => value.uri) } : current,
      ),
  });
  const screenshotSnapshot = useDriveUploadImageSnapshot(screenshotController);
  const editUploading = saving || coverUploading || screenshotSnapshot.isUploading;
  const [deleteTarget, setDeleteTarget] = useState<SkillPackageRecord | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [statusUpdatingId, setStatusUpdatingId] = useState<string | null>(null);
  const [bulkStatusTarget, setBulkStatusTarget] = useState<ToggleablePackageStatus | null>(null);
  const [bulkStatusRunning, setBulkStatusRunning] = useState(false);
  const [bulkStatusError, setBulkStatusError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [keyword, setKeyword] = useState('');
  const [categoryCode, setCategoryCode] = useState('');
  const [lifecycleFilter, setLifecycleFilter] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  const [totalItems, setTotalItems] = useState(0);
  const [loading, setLoading] = useState(false);
  const [policy, setPolicy] = useState<VisibilityPolicyRecord | null>(null);
  const [policySaving, setPolicySaving] = useState(false);
  const renderCapabilityActions = typeof capabilityActions === 'function'
    ? capabilityActions
    : () => capabilityActions ?? null;
  // The management page hosts the catalog and the featured curation of that
  // catalog side by side; the standalone /admin/featured route stays available.
  const [activeTab, setActiveTab] = useState<'catalog' | 'featured'>('catalog');
  // The featured-curation tab owns its create drawer, but its trigger is the tab
  // strip's action slot; this token asks the embedded page to open that drawer
  // once, and the page acknowledges it by calling `onFeaturedCreateHandled`.
  const [featuredCreateRequest, setFeaturedCreateRequest] = useState(0);
  // The category chip and the keyword travel to the list endpoint: the backend
  // filters and paginates, so the totals stay honest. The management catalog is
  // not scoped by the operator's own roles — an administrator curates the whole
  // catalog, and which roles a package is restricted to is a property of the row
  // (its own role column), not a view of it.
  const listParams = useMemo<ManagedSkillPackagesListParams | undefined>(() => {
    // The catalog is paged on the server: the request carries the current page
    // and page size, and the footer bar under the table drives both, so the
    // totals stay honest without loading the whole catalog into the table.
    const params: NonNullable<ManagedSkillPackagesListParams> = { page, pageSize };
    if (keyword.trim().length > 0) {
      params.q = keyword.trim();
    }
    if (categoryCode.length > 0) {
      params.categoryCode = categoryCode;
    }
    if (lifecycleFilter.length > 0) {
      params.lifecycleStatus = lifecycleFilter as NonNullable<
        ManagedSkillPackagesListParams
      >['lifecycleStatus'];
    }
    return params;
  }, [keyword, categoryCode, lifecycleFilter, page, pageSize]);
  const [form, setForm] = useState<CreatePackageForm>({
    skillKey: 'skill.demo.sample',
    packageKey: 'demo-sample',
    code: 'demo-sample',
    displayName: copy.admin.defaults.displayName,
    summary: copy.admin.defaults.summary,
    categories: [],
    tags: ['demo'],
    allowedRoleCodes: [],
    status: 'active',
    visibility: 'tenant',
    initialArtifact: {
      versionLabel: '1.0.0',
      invocationKind: 'local-workflow',
      entrypoint: 'run',
      inputSchema: {},
      outputSchema: {},
      configSchema: {},
      defaultConfig: {},
      status: 'published',
      capabilityKeys: [],
    },
  });

  async function reload() {
    setLoading(true);
    try {
      const [packagePage, categoryPage] = await Promise.all([
        listManagedSkillPackages(clients, listParams),
        // The category filter needs the full registry, not the default window.
        listManagedSkillCategories(clients, { pageSize: 200 }),
      ]);
      setPackages(packagePage.items);
      setCategories(categoryPage.items);
      // `pageInfo.totalItems` is an int64 wire field, so the generated SDK
      // hands it over as a decimal string.
      const nextTotalItems = Number(packagePage.pageInfo.totalItems ?? 0);
      setTotalItems(nextTotalItems);
      // Deleting rows or narrowing a filter can leave the operator on a page
      // past the end of the result set; step back to the last page instead of
      // rendering an empty table. The guard only fires while `page` is out of
      // range, so the follow-up load lands on a page that no longer clamps.
      const totalPages = Math.max(1, Math.ceil(nextTotalItems / pageSize));
      if (page > totalPages) {
        setPage(totalPages);
      }
    } finally {
      setLoading(false);
    }
  }

  async function updatePackageStatus(
    item: SkillPackageRecord,
    status: ToggleablePackageStatus,
  ): Promise<void> {
    if (statusUpdatingId || bulkStatusRunning) return;
    setError(null);
    setNotice(null);
    setStatusUpdatingId(item.id);
    try {
      const saved = await updateSkillPackage(clients, item.id, {
        version: item.version,
        status,
      });
      setPackages((current) => current.map((row) => (row.id === saved.id ? saved : row)));
      setNotice(copy.admin.notices.statusUpdated(item.displayName, status === 'active'));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setStatusUpdatingId(null);
    }
  }

  function openBulkStatusConfirmation(status: ToggleablePackageStatus): void {
    setError(null);
    setNotice(null);
    setBulkStatusError(null);
    setBulkStatusTarget(status);
  }

  /**
   * Applies one status transition to the entire managed package catalog, not
   * merely the current table page or filter. The backend flips the whole
   * tenant in one transaction: every package at the source status moves
   * together with its definition projection and one catalog revision bump,
   * so the dialog never enumerates pages or opens per-row transactions.
   */
  async function confirmBulkStatus(): Promise<void> {
    const targetStatus = bulkStatusTarget;
    if (!targetStatus || bulkStatusRunning) return;
    setBulkStatusRunning(true);
    setBulkStatusError(null);
    setError(null);
    setNotice(null);
    try {
      const result = await setSkillPackagesStatus(clients, { status: targetStatus });
      try {
        await reload();
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : String(cause));
      }
      setBulkStatusTarget(null);
      setNotice(
        result.updatedCount === 0
          ? copy.admin.bulkStatus.nothingToUpdate
          : copy.admin.bulkStatus.done(
              result.updatedCount,
              copy.admin.status[targetStatus],
            ),
      );
    } catch (cause) {
      setBulkStatusError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBulkStatusRunning(false);
    }
  }

  useEffect(() => {
    reload().catch((cause: Error) => setError(cause.message));
  }, [clients, listParams]);

  useEffect(() => {
    let active = true;
    getVisibilityPolicy(clients)
      .then((record) => {
        if (active) setPolicy(record);
      })
      .catch((cause: unknown) => {
        if (active) setError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      active = false;
    };
  }, [clients]);

  async function toggleRoleRestriction(enabled: boolean) {
    if (!policy) return;
    setPolicySaving(true);
    setError(null);
    try {
      const saved = await updateVisibilityPolicy(clients, {
        roleRestrictionEnabled: enabled,
        expectedVersion: policy.version,
      });
      setPolicy(saved);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setPolicySaving(false);
    }
  }

  useEffect(() => {
    if (!initialEditPackageId || packages.length === 0) return;
    const found = packages.find((item) => item.id === initialEditPackageId);
    if (found) setEditTarget(found);
  }, [initialEditPackageId, packages]);

  function openCreate() {
    setError(null);
    // The action is published for whichever tab is in front of the operator.
    // Opening the create drawer while the featured section renders would mount
    // it inside a subtree the page is not showing, so a create request always
    // lands on the catalog that owns the drawer.
    setActiveTab('catalog');
    setCreateOpen(true);
  }

  function closeCreate() {
    if (creating) return;
    setCreateOpen(false);
    setError(null);
  }

  function closeEdit() {
    if (saving) return;
    setEditTarget(null);
    setError(null);
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    if (artifactSources.length === 0) {
      setError(copy.admin.errors.needArtifact);
      return;
    }
    const selectedCategories = form.categories ?? [];
    if (
      !canManagePackagesInCategories(
        grantedPermissions,
        roleCodes,
        selectedCategories,
        categories,
      )
    ) {
      setError(copy.admin.errors.noCategoryPermission);
      return;
    }
    const input: CreatePackageInput = {
      ...form,
      initialArtifact: { ...form.initialArtifact, source: artifactSources[0]! },
    };
    setCreating(true);
    try {
      const created = await createSkillPackage(clients, input);
      const attachmentErrors: string[] = [];
      for (const source of artifactSources.slice(1)) {
        try {
          await createSkillArtifact(clients, created.id, {
            ...form.initialArtifact,
            source,
          });
        } catch (cause) {
          attachmentErrors.push(cause instanceof Error ? cause.message : String(cause));
        }
      }
      setCreateOpen(false);
      setArtifactSourceKey((key) => key + 1);
      setArtifactSources([]);
      await reload();
      if (attachmentErrors.length > 0) {
        setError(
          `${copy.admin.errors.partialArtifactCreate} ${attachmentErrors.join('; ')}`,
        );
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setCreating(false);
    }
  }

  async function onUpdatePackage(event: FormEvent) {
    event.preventDefault();
    if (editUploading) return;
    const current = editTarget;
    if (!current) return;
    setError(null);
    setSaving(true);
    try {
      await updateSkillPackage(clients, current.id, {
        version: current.version,
        ...(current.displayName ? { displayName: current.displayName } : {}),
        ...(current.summary ? { summary: current.summary } : {}),
        ...(current.description ? { description: current.description } : {}),
        ...(current.categories.length > 0 ? { categories: current.categories } : {}),
        ...(current.tags.length > 0 ? { tags: current.tags } : {}),
        allowedRoleCodes: normalizeAllowedRoleCodes(current.allowedRoleCodes ?? []),
        visibility: current.visibility,
        coverRef: current.coverRef ?? '',
        screenshotRefs: current.screenshotRefs ?? [],
      });
      setEditTarget(null);
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setDeleting(true);
    setError(null);
    try {
      await deleteSkillPackage(clients, deleteTarget.id);
      setDeleteTarget(null);
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setDeleting(false);
    }
  }

  function openFeaturedCreate() {
    setFeaturedCreateRequest((request) => request + 1);
  }

  /**
   * Primary action of the tab in front of the operator.
   *
   * The catalog and the featured curation each own exactly one create action,
   * and both are built here so the inline strip and a host slot render the same
   * button: the console keeps its action region without re-deriving which tab
   * owns the drawer behind it.
   */
  const tabAction: SkillAdminTabAction =
    activeTab === 'catalog'
      ? {
          tab: 'catalog',
          id: 'create-package',
          label: copy.admin.createPackage,
          run: openCreate,
          node: (
            <>
              <button
                type="button"
                className="admin-button admin-button--secondary"
                disabled={bulkStatusRunning || statusUpdatingId !== null}
                onClick={() => openBulkStatusConfirmation('active')}
              >
                {copy.admin.enableAll}
              </button>
              <button
                type="button"
                className="admin-button admin-button--secondary"
                disabled={bulkStatusRunning || statusUpdatingId !== null}
                onClick={() => openBulkStatusConfirmation('disabled')}
              >
                {copy.admin.disableAll}
              </button>
              <button
                type="button"
                className="admin-button admin-button--primary"
                onClick={openCreate}
              >
                {copy.admin.createPackage}
              </button>
            </>
          ),
        }
      : {
          tab: 'featured',
          id: 'create-featured-shelf',
          label: copy.featured.create,
          run: openFeaturedCreate,
          node: (
            <button
              type="button"
              className="admin-button admin-button--primary"
              onClick={openFeaturedCreate}
            >
              {copy.featured.create}
            </button>
          ),
        };
  const hostTabActions = actionsSlot ? actionsSlot(tabAction) : actions;

  /**
   * Tab strip keyboard pattern (WAI-ARIA tabs, automatic activation): the
   * arrow keys move both focus and selection, Home/End jump to the ends, and
   * the roving tabindex on the tabs keeps the strip to a single tab stop.
   * Every tabbed admin page (experts, skills, plugins, MCP) ships the same
   * strip, so the key map is identical on all four.
   */
  const handleTabListKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (!['ArrowRight', 'ArrowLeft', 'Home', 'End'].includes(event.key)) {
      return;
    }
    const tabs = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]'));
    const current = tabs.findIndex((tab) => tab.getAttribute('aria-selected') === 'true');
    if (current < 0 || tabs.length === 0) {
      return;
    }
    let next = current;
    if (event.key === 'ArrowRight') {
      next = (current + 1) % tabs.length;
    } else if (event.key === 'ArrowLeft') {
      next = (current - 1 + tabs.length) % tabs.length;
    } else if (event.key === 'Home') {
      next = 0;
    } else {
      next = tabs.length - 1;
    }
    event.preventDefault();
    tabs[next]?.focus();
    tabs[next]?.click();
  };

  return (
    <section className="embedded-fill-page">
      {/* The tab strip is the page frame: tabs on the left, the active tab's one
          primary action on the right. A composing host may hand its own action
          region in through `actionsSlot`/`actions`, so the create buttons live
          beside the tab they create into instead of in a second header row. */}
      <div className="admin-page-tabs">
        <nav
          className="admin-page-tabs__list"
          role="tablist"
          aria-label={copy.admin.tabs.label}
          onKeyDown={handleTabListKeyDown}
        >
          <button
            id="skills-admin-tab-catalog"
            type="button"
            role="tab"
            aria-selected={activeTab === 'catalog'}
            aria-controls="skills-admin-tabpanel-catalog"
            tabIndex={activeTab === 'catalog' ? 0 : -1}
            className="admin-page-tabs__tab"
            onClick={() => setActiveTab('catalog')}
          >
            {copy.admin.tabs.catalog}
          </button>
          <button
            id="skills-admin-tab-featured"
            type="button"
            role="tab"
            aria-selected={activeTab === 'featured'}
            aria-controls="skills-admin-tabpanel-featured"
            tabIndex={activeTab === 'featured' ? 0 : -1}
            className="admin-page-tabs__tab"
            onClick={() => setActiveTab('featured')}
          >
            {copy.admin.tabs.featured}
          </button>
        </nav>
        {/* An action region supplied by the composing host wins; otherwise the
            page renders its own primary action for the active tab. */}
        <div className="admin-page-tabs__actions">
          {hostTabActions ?? tabAction.node}
        </div>
      </div>

      <div
        className="admin-page-tabs__panel"
        role="tabpanel"
        id={`skills-admin-tabpanel-${activeTab}`}
        aria-labelledby={`skills-admin-tab-${activeTab}`}
      >
      {activeTab === 'featured' ? (
        <SkillsFeaturedPage
          embedded
          createRequest={featuredCreateRequest}
          onCreateRequestHandled={() => setFeaturedCreateRequest(0)}
        />
      ) : (
        <>
      {error && !createOpen && editTarget === null ? (
        <div role="alert" className={ALERT_CLASS}>
          {error}
        </div>
      ) : null}
      {notice ? (
        <div role="status" className="admin-alert admin-alert--success">
          {notice}
        </div>
      ) : null}

      <div className="data-surface">
        {/* Catalog filters: keyword, category, and the operator's role scope.
            Every page in the AI-foundation console renders the same three
            controls, and they all narrow the list endpoint rather than a loaded
            page, so the four catalogs read consistently. */}
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <label className="admin-field admin-field--search">
              <span className="admin-field__label">{copy.admin.filters.keywordLabel}</span>
              <input
                className="admin-control"
                value={keyword}
                onChange={(event) => {
                  setKeyword(event.target.value);
                  // A filter change redefines the result set, so its first page
                  // is the only meaningful page to land on.
                  setPage(1);
                }}
                placeholder={copy.admin.filters.keywordPlaceholder}
              />
            </label>
            <label className="admin-field admin-field--compact">
              <span className="admin-field__label">{copy.admin.filters.categoryLabel}</span>
              <select
                className="admin-control"
                value={categoryCode}
                onChange={(event) => {
                  setCategoryCode(event.target.value);
                  setPage(1);
                }}
              >
                <option value="">{copy.admin.filters.allCategories}</option>
                {activeCategoryOptions(categories, categoryCode).map((category) => (
                  <option key={category.value} value={category.value}>
                    {category.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="admin-field admin-field--compact">
              <span className="admin-field__label">{copy.admin.filters.lifecycleLabel}</span>
              <select
                className="admin-control"
                value={lifecycleFilter}
                onChange={(event) => {
                  setLifecycleFilter(event.target.value);
                  setPage(1);
                }}
              >
                <option value="">{copy.admin.filters.allLifecycles}</option>
                {LIFECYCLE_FILTER_OPTIONS.map((status) => (
                  <option key={status} value={status}>
                    {copy.admin.status[status]}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {/* Tenant policy: off keeps the catalog identical for every viewer; on
              narrows each restricted package to its granted IAM roles. The
              server enforces it, so this is a governance decision, not a client
              filter — but it is a single switch, so it belongs at the right end
              of the catalog's own header band beside the filters, not in a
              column of its own that would leave the rest of that column empty.
              Its current state rides on the visible toggle label. */}
          <div className="admin-list-toolbar__actions">
            <label className="admin-policy-toggle">
              <input
                type="checkbox"
                checked={policy?.roleRestrictionEnabled ?? false}
                disabled={!policy || policySaving}
                onChange={(event) => {
                  void toggleRoleRestriction(event.target.checked);
                }}
              />
              <span className="admin-policy-toggle__label">
                {copy.admin.visibilityPolicy.title}
              </span>
              <span className="admin-policy-toggle__state" aria-live="polite">
                {!policy
                  ? copy.admin.visibilityPolicy.loading
                  : policySaving
                    ? copy.admin.visibilityPolicy.saving
                    : policy.roleRestrictionEnabled
                      ? copy.admin.visibilityPolicy.stateOn
                      : copy.admin.visibilityPolicy.stateOff}
              </span>
              <span className="admin-policy-toggle__hint">
                {policy?.roleRestrictionEnabled
                  ? copy.admin.visibilityPolicy.on
                  : copy.admin.visibilityPolicy.off}
              </span>
            </label>
          </div>
        </div>

        <div className="table-frame">
          {packages.length === 0 ? (
            <div className="admin-list-state">
              <p>{copy.admin.empty}</p>
              <button
                type="button"
                className="admin-button admin-button--primary"
                onClick={openCreate}
              >
                {copy.admin.createPackage}
              </button>
            </div>
          ) : (
            <table className="admin-list-table">
              <thead>
                <tr>
                  <th>{copy.admin.table.name}</th>
                  <th>{copy.admin.table.cover}</th>
                  <th>{copy.admin.table.skillKey}</th>
                  <th>{copy.admin.table.categories}</th>
                  <th>{copy.admin.table.status}</th>
                  <th>{copy.admin.table.visibility}</th>
                  <th>{copy.admin.table.roles}</th>
                  <th>{copy.admin.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {packages.map((item) => (
                  <tr key={item.id} className="align-top">
                    <td className="font-medium">{item.displayName}</td>
                    <td>
                      <div className="flex items-center gap-2">
                        <SkillCoverThumb
                          reference={item.coverRef ?? ''}
                          name={item.displayName}
                          service={coverPreviewService}
                          alt={copy.admin.table.coverAlt(item.displayName)}
                          noCover={copy.admin.table.noCover}
                        />
                        {(item.screenshotRefs?.length ?? 0) > 0 ? (
                          <span
                            className="admin-badge admin-badge--info"
                            aria-label={copy.admin.table.screenshotCount(
                              item.screenshotRefs?.length ?? 0,
                            )}
                            title={copy.admin.table.screenshotCount(
                              item.screenshotRefs?.length ?? 0,
                            )}
                          >
                            {item.screenshotRefs?.length ?? 0}
                          </span>
                        ) : null}
                      </div>
                    </td>
                    <td>
                      <code className="font-mono text-xs">{item.skillKey}</code>
                    </td>
                    <td className="max-w-52">
                      {item.categories.length > 0 ? (
                        <div className="flex flex-wrap gap-1">
                          {item.categories.map((code) => (
                            <span key={code} className="admin-badge admin-badge--info">
                              {code}
                            </span>
                          ))}
                        </div>
                      ) : (
                        <span>{copy.admin.table.noValue}</span>
                      )}
                    </td>
                    <td>
                      <span className={packageStatusBadgeClass(item.status)}>
                        {copy.admin.status[item.status]}
                      </span>
                    </td>
                    <td>
                      <span className="admin-badge admin-badge--info">
                        {copy.admin.visibility.options[item.visibility]}
                      </span>
                    </td>
                    <td>
                      {item.allowedRoleCodes.length === 0
                        ? copy.admin.table.allRoles
                        : normalizeAllowedRoleCodes(item.allowedRoleCodes ?? []).join(', ')}
                    </td>
                    <td>
                      <div className="flex gap-2">
                        <button
                          type="button"
                          className="admin-button admin-button--secondary"
                          disabled={statusUpdatingId !== null || bulkStatusRunning}
                          onClick={() => setEditTarget(item)}
                        >
                          {copy.admin.table.edit}
                        </button>
                        {item.status === 'active' || item.status === 'disabled' ? (
                          <button
                            type="button"
                            className="admin-button admin-button--secondary"
                            disabled={statusUpdatingId !== null || bulkStatusRunning}
                            onClick={() => {
                              void updatePackageStatus(
                                item,
                                item.status === 'active' ? 'disabled' : 'active',
                              );
                            }}
                          >
                            {statusUpdatingId === item.id
                              ? copy.admin.table.updating
                              : item.status === 'active'
                                ? copy.admin.table.disable
                                : copy.admin.table.enable}
                          </button>
                        ) : null}
                        <RowActionsMenu
                          disabled={statusUpdatingId !== null || bulkStatusRunning}
                          items={[
                            {
                              key: 'delete',
                              label: copy.admin.table.delete,
                              tone: 'danger',
                              disabled: statusUpdatingId !== null || bulkStatusRunning,
                              onSelect: () => setDeleteTarget(item),
                            },
                          ]}
                          label={copy.admin.table.more}
                          testId="skill-package"
                        >
                          {renderCapabilityActions(item)}
                        </RowActionsMenu>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        {packages.length > 0 ? (
          <AdminListPagination
            page={page}
            pageSize={pageSize}
            itemCount={packages.length}
            totalItems={totalItems}
            hasNextPage={page < Math.max(1, Math.ceil(totalItems / pageSize))}
            copy={copy.pagination}
            disabled={loading}
            onPageChange={setPage}
            onPageSizeChange={(nextPageSize) => {
              setPageSize(nextPageSize);
              setPage(1);
            }}
          />
        ) : null}
        </div>

      <SurfaceDrawer
        open={createOpen}
        title={copy.admin.createDrawer.title}
        description={copy.admin.createDrawer.description}
        onClose={closeCreate}
        footer={
          <div className="flex items-center justify-end gap-2">
            <button
              type="button"
              className={SECONDARY_BUTTON_CLASS}
              onClick={closeCreate}
              disabled={creating}
            >
              {copy.admin.createDrawer.cancel}
            </button>
            <button
              type="submit"
              form={createFormId}
              className={PRIMARY_BUTTON_CLASS}
              disabled={creating || artifactSources.length === 0}
            >
              {creating
                ? copy.admin.createDrawer.submitting
                : copy.admin.createDrawer.submit}
            </button>
          </div>
        }
      >
        <form id={createFormId} onSubmit={onSubmit} className="grid gap-4">
          {error ? (
            <div role="alert" className={ALERT_CLASS}>
              {error}
            </div>
          ) : null}
          <Field label={copy.admin.createDrawer.skillKey}>
            <input
              className={INPUT_CLASS}
              value={form.skillKey}
              onChange={(event) => setForm({ ...form, skillKey: event.target.value })}
              placeholder={copy.admin.createDrawer.skillKeyPlaceholder}
              required
            />
          </Field>
          <Field label={copy.admin.createDrawer.displayName}>
            <input
              className={INPUT_CLASS}
              value={form.displayName}
              onChange={(event) => setForm({ ...form, displayName: event.target.value })}
              placeholder={copy.admin.createDrawer.displayNamePlaceholder}
              required
            />
          </Field>
          <CategoryMultiSelect
            categories={categories}
            value={form.categories ?? []}
            onChange={(selectedCategories) =>
              setForm({ ...form, categories: selectedCategories })
            }
            disabled={creating}
          />
          <RoleMultiSelect
            value={form.allowedRoleCodes ?? []}
            onChange={(allowedRoleCodes) => setForm({ ...form, allowedRoleCodes })}
            roles={assignableRoles}
            disabled={creating}
          />
          <Field label={copy.admin.visibility.label} hint={copy.admin.visibility.hint}>
            <select
              className={INPUT_CLASS}
              value={form.visibility ?? 'tenant'}
              onChange={(event) =>
                setForm({ ...form, visibility: event.target.value as SkillVisibility })
              }
              disabled={creating}
            >
              {VISIBILITY_OPTIONS.map((option) => (
                <option key={option} value={option}>
                  {copy.admin.visibility.options[option]}
                </option>
              ))}
            </select>
          </Field>
          <ArtifactSourcesField
            key={artifactSourceKey}
            driveClient={clients.drive}
            value={artifactSources}
            onChange={setArtifactSources}
            disabled={creating}
          />
          <Field label={copy.admin.createDrawer.artifactVersion}>
            <input
              className={`${INPUT_CLASS} w-40`}
              value={form.initialArtifact.versionLabel}
              onChange={(event) =>
                setForm({
                  ...form,
                  initialArtifact: {
                    ...form.initialArtifact,
                    versionLabel: event.target.value,
                  },
                })
              }
              placeholder={copy.admin.createDrawer.artifactVersionPlaceholder}
              required
            />
          </Field>
        </form>
      </SurfaceDrawer>

      <SurfaceDrawer
        open={editTarget != null}
        title={
          editTarget
            ? copy.admin.editDrawer.title(editTarget.skillKey)
            : copy.admin.editDrawer.fallbackTitle
        }
        onClose={closeEdit}
        footer={
          editTarget ? (
            <div className="flex items-center justify-end gap-2">
              <button
                type="button"
                className={SECONDARY_BUTTON_CLASS}
                onClick={closeEdit}
                disabled={editUploading}
              >
                {copy.admin.editDrawer.cancel}
              </button>
              <button
                type="submit"
                form={editFormId}
                className={PRIMARY_BUTTON_CLASS}
                disabled={editUploading}
              >
                {saving ? copy.admin.editDrawer.saving : copy.admin.editDrawer.save}
              </button>
            </div>
          ) : null
        }
      >
        {editTarget ? (
          <form id={editFormId} onSubmit={onUpdatePackage} className="grid gap-4">
            {error ? (
              <div role="alert" className={ALERT_CLASS}>
                {error}
              </div>
            ) : null}
            <Field label={copy.admin.editDrawer.displayName}>
              <input
                className={INPUT_CLASS}
                value={editTarget.displayName}
                onChange={(event) => setEditTarget({ ...editTarget, displayName: event.target.value })}
                placeholder={copy.admin.editDrawer.displayNamePlaceholder}
                required
              />
            </Field>
            <Field label={copy.admin.editDrawer.summary}>
              <input
                className={INPUT_CLASS}
                value={editTarget.summary ?? ''}
                onChange={(event) => setEditTarget({ ...editTarget, summary: event.target.value || null })}
                placeholder={copy.admin.editDrawer.summaryPlaceholder}
              />
            </Field>
            {/* A description runs to several lines, so it keeps the full width. */}
            <Field label={copy.admin.editDrawer.description} layout="stacked">
              <textarea
                className={`${INPUT_CLASS} min-h-24`}
                value={editTarget.description ?? ''}
                onChange={(event) => setEditTarget({ ...editTarget, description: event.target.value || null })}
                placeholder={copy.admin.editDrawer.descriptionPlaceholder}
                rows={4}
              />
            </Field>
            <div className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.admin.editDrawer.cover}</span>
              <DriveUploadImage
                accept={['image/*']}
                appResourceId={editTarget.id}
                copy={copy.admin.mediaUpload}
                disabled={saving}
                onUploadingChange={setCoverUploading}
                onChange={(value) =>
                  setEditTarget({ ...editTarget, coverRef: value?.uri ?? '' })
                }
                service={coverUploadService}
                shape="rounded"
                sizePx={96}
                value={
                  editTarget.coverRef ? packageMediaValue(editTarget.coverRef) : null
                }
              />
              <small className="text-xs text-zinc-500">{copy.admin.editDrawer.coverHint}</small>
            </div>
            <div className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.admin.editDrawer.screenshots}</span>
              <DriveUploadImageList
                accept={['image/*']}
                appResourceId={editTarget.id}
                copy={copy.admin.mediaUpload}
                controller={screenshotController}
                disabled={saving}
                maxFiles={8}
                service={screenshotUploadService}
                value={(editTarget.screenshotRefs ?? [])
                  .filter((reference) => reference.length > 0)
                  .map(packageMediaValue)}
              />
              <small className="text-xs text-zinc-500">
                {copy.admin.editDrawer.screenshotsHint}
              </small>
            </div>
            <RoleMultiSelect
              value={editTarget.allowedRoleCodes ?? []}
              onChange={(allowedRoleCodes) => setEditTarget({ ...editTarget, allowedRoleCodes })}
              roles={assignableRoles}
              disabled={saving}
            />
            <Field label={copy.admin.visibility.label} hint={copy.admin.visibility.hint}>
              <select
                className={INPUT_CLASS}
                value={editTarget.visibility}
                onChange={(event) =>
                  setEditTarget({
                    ...editTarget,
                    visibility: event.target.value as SkillVisibility,
                  })
                }
                disabled={saving}
              >
                {VISIBILITY_OPTIONS.map((option) => (
                  <option key={option} value={option}>
                    {copy.admin.visibility.options[option]}
                  </option>
                ))}
              </select>
            </Field>
          </form>
        ) : null}
      </SurfaceDrawer>

      <ConfirmModal
        open={bulkStatusTarget !== null}
        title={
          bulkStatusTarget === 'active'
            ? copy.admin.bulkStatus.enableTitle
            : copy.admin.bulkStatus.disableTitle
        }
        description={
          bulkStatusTarget === 'active'
            ? copy.admin.bulkStatus.enableDescription
            : copy.admin.bulkStatus.disableDescription
        }
        confirmLabel={
          bulkStatusRunning
            ? copy.admin.bulkStatus.running
            : bulkStatusTarget === 'active'
              ? copy.admin.bulkStatus.confirmEnable
              : copy.admin.bulkStatus.confirmDisable
        }
        cancelLabel={copy.admin.deleteConfirm.cancel}
        busy={bulkStatusRunning}
        tone={bulkStatusTarget === 'disabled' ? 'danger' : 'default'}
        error={bulkStatusError}
        onCancel={() => {
          if (!bulkStatusRunning) {
            setBulkStatusTarget(null);
            setBulkStatusError(null);
          }
        }}
        onConfirm={() => {
          void confirmBulkStatus();
        }}
      />

      <ConfirmModal
        open={deleteTarget != null}
        title={copy.admin.deleteConfirm.title}
        description={copy.admin.deleteConfirm.description(deleteTarget?.displayName ?? '')}
        confirmLabel={copy.admin.deleteConfirm.confirm}
        cancelLabel={copy.admin.deleteConfirm.cancel}
        busy={deleting}
        onCancel={() => setDeleteTarget(null)}
        onConfirm={() => {
          void confirmDelete();
        }}
      />
        </>
      )}
      </div>
    </section>
  );
}
