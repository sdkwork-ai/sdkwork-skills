import { useEffect, useId, useMemo, useState, type FormEvent, type ReactNode } from 'react';
import {
  useSkillsClients,
  type CreatePackageInput,
  type SkillArtifactSource,
  type SkillCategoryRecord,
  type SkillPackageRecord,
} from '@sdkwork/skills-pc-core';
import {
  canManagePackagesInCategories,
  createSkillPackage,
  deleteSkillPackage,
  getVisibilityPolicy,
  listManagedSkillCategories,
  listManagedSkillPackages,
  normalizeAllowedRoleCodes,
  updateSkillPackage,
  updateVisibilityPolicy,
} from '@sdkwork/skills-pc-admin-core';
import type { ManagedSkillPackagesListParams } from '@sdkwork/skills-pc-admin-core';
import type { VisibilityPolicyRecord } from '@sdkwork/skills-backend-sdk';

import {
  AdminListPagination,
  DEFAULT_ADMIN_LIST_PAGE_SIZE,
} from './components/AdminListPagination.tsx';
import { ConfirmModal, SurfaceDrawer } from './components/SurfaceOverlay.tsx';
import { ArtifactSourceField } from './components/ArtifactSourceField.tsx';
import { CategoryMultiSelect } from './components/CategoryMultiSelect.tsx';
import { RoleMultiSelect } from './components/RoleMultiSelect.tsx';
import { useSkillsAdminCopy } from './copy/skillsAdminCopy';
import { SkillsFeaturedPage } from './pages/SkillsFeaturedPage';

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
export {
  ArtifactSourceField,
  type ArtifactSourceFieldProps,
} from './components/ArtifactSourceField';
export { SkillsFeaturedPage } from './pages/SkillsFeaturedPage';

const INPUT_CLASS =
  'w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60';
const LABEL_CLASS = 'grid gap-1.5 text-sm';
const LABEL_TEXT_CLASS = 'text-xs font-medium text-zinc-400';
const SECONDARY_BUTTON_CLASS =
  'rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-700/60 disabled:opacity-60';
const PRIMARY_BUTTON_CLASS =
  'rounded-md bg-blue-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-blue-500 disabled:opacity-60';
const ALERT_CLASS = 'admin-alert admin-alert--error';
const VISIBILITY_OPTIONS = ['private', 'organization', 'tenant', 'public'] as const;
type SkillVisibility = (typeof VISIBILITY_OPTIONS)[number];

type CreatePackageForm = Omit<CreatePackageInput, 'initialArtifact'> & {
  initialArtifact: Omit<CreatePackageInput['initialArtifact'], 'source'> & {
    source: SkillArtifactSource | null;
  };
};

function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className={LABEL_CLASS}>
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

export function AdminSkillsPage({
  grantedPermissions = [],
  roleCodes = [],
  assignableRoles,
  initialEditPackageId = null,
  capabilityActions,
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
}) {
  const copy = useSkillsAdminCopy();
  const clients = useSkillsClients();
  const createFormId = useId();
  const editFormId = useId();
  const [packages, setPackages] = useState<SkillPackageRecord[]>([]);
  const [categories, setCategories] = useState<SkillCategoryRecord[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [artifactSourceKey, setArtifactSourceKey] = useState(0);
  const [createOpen, setCreateOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<SkillPackageRecord | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<SkillPackageRecord | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [keyword, setKeyword] = useState('');
  const [categoryCode, setCategoryCode] = useState('');
  const [roleScope, setRoleScope] = useState<'all' | 'mine'>('all');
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
  // The category chips, the keyword, and the role scope all travel to the list
  // endpoint: the backend filters and paginates, so the totals stay honest and
  // a role-scoped view is one request rather than a client-side judgement.
  const usableRoleCodes = useMemo(
    () => roleCodes.map((code) => code.trim()).filter((code) => code.length > 0),
    [roleCodes],
  );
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
    if (roleScope === 'mine' && usableRoleCodes.length > 0) {
      params.roleCodes = [...usableRoleCodes].sort().join(',');
    }
    return params;
  }, [keyword, categoryCode, roleScope, usableRoleCodes, page, pageSize]);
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
      source: null,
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
    const source = form.initialArtifact.source;
    if (!source) {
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
      initialArtifact: { ...form.initialArtifact, source },
    };
    setCreating(true);
    try {
      await createSkillPackage(clients, input);
      setCreateOpen(false);
      setArtifactSourceKey((key) => key + 1);
      setForm((current) => ({
        ...current,
        initialArtifact: { ...current.initialArtifact, source: null },
      }));
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setCreating(false);
    }
  }

  async function onUpdatePackage(event: FormEvent) {
    event.preventDefault();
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

  return (
    <section className="embedded-fill-page">
      <nav
        className="flex gap-1 border-b border-slate-200 pb-2 dark:border-zinc-700"
        role="tablist"
        aria-label={copy.admin.tabs.label}
      >
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'catalog'}
          className={
            activeTab === 'catalog'
              ? 'rounded-md bg-blue-600 px-3 py-1.5 text-sm font-medium text-white'
              : 'rounded-md px-3 py-1.5 text-sm font-medium text-slate-600 hover:bg-slate-100 dark:text-zinc-300 dark:hover:bg-zinc-800'
          }
          onClick={() => setActiveTab('catalog')}
        >
          {copy.admin.tabs.catalog}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'featured'}
          className={
            activeTab === 'featured'
              ? 'rounded-md bg-blue-600 px-3 py-1.5 text-sm font-medium text-white'
              : 'rounded-md px-3 py-1.5 text-sm font-medium text-slate-600 hover:bg-slate-100 dark:text-zinc-300 dark:hover:bg-zinc-800'
          }
          onClick={() => setActiveTab('featured')}
        >
          {copy.admin.tabs.featured}
        </button>
      </nav>

      {activeTab === 'featured' ? (
        <SkillsFeaturedPage embedded />
      ) : (
        <>
      <header className="admin-page-header">
        <div>
          <h2 className="admin-page-header__title">{copy.admin.title}</h2>
          <p className="admin-page-header__description">{copy.admin.description}</p>
        </div>
        <div className="admin-page-header__actions">
          <button
            type="button"
            className="admin-button admin-button--primary"
            onClick={openCreate}
          >
            {copy.admin.createPackage}
          </button>
        </div>
      </header>

      {error && !createOpen && editTarget === null ? (
        <div role="alert" className={ALERT_CLASS}>
          {error}
        </div>
      ) : null}

      {/* Tenant policy: off keeps the catalog identical for every viewer; on
          narrows each restricted package to its granted IAM roles. The server
          enforces it, so this switch is a governance decision, not a client
          filter. */}
      <div className="rounded-lg border border-slate-200 bg-white p-4 dark:border-zinc-700 dark:bg-zinc-900">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-slate-900 dark:text-zinc-100">
              {copy.admin.visibilityPolicy.title}
            </h2>
            <p className="mt-1 text-xs text-slate-500 dark:text-zinc-400">
              {!policy
                ? copy.admin.visibilityPolicy.loading
                : policy.roleRestrictionEnabled
                  ? copy.admin.visibilityPolicy.on
                  : copy.admin.visibilityPolicy.off}
            </p>
          </div>
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={policy?.roleRestrictionEnabled ?? false}
              disabled={!policy || policySaving}
              onChange={(event) => {
                void toggleRoleRestriction(event.target.checked);
              }}
            />
            <span>
              {policySaving
                ? copy.admin.visibilityPolicy.saving
                : copy.admin.visibilityPolicy.toggle}
            </span>
          </label>
        </div>
      </div>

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
            <div className="admin-field">
              <span className="admin-field__label">{copy.admin.filters.roleScopeLabel}</span>
              <div
                className="admin-segmented"
                role="group"
                aria-label={copy.admin.filters.roleScopeLabel}
              >
                {(['all', 'mine'] as const).map((scope) => {
                  const disabled = scope === 'mine' && usableRoleCodes.length === 0;
                  return (
                    <button
                      key={scope}
                      type="button"
                      className="admin-segmented__item"
                      aria-pressed={roleScope === scope}
                      disabled={disabled}
                      title={disabled ? copy.admin.filters.roleScopeUnavailable : undefined}
                      onClick={() => {
                        setRoleScope(scope);
                        setPage(1);
                      }}
                    >
                      {scope === 'all'
                        ? copy.admin.filters.roleScopeAll
                        : copy.admin.filters.roleScopeMine}
                    </button>
                  );
                })}
              </div>
            </div>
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
                  <th>{copy.admin.table.skillKey}</th>
                  <th>{copy.admin.table.categories}</th>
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
                        {renderCapabilityActions(item)}
                        <button
                          type="button"
                          className="admin-button admin-button--secondary"
                          onClick={() => setEditTarget(item)}
                        >
                          {copy.admin.table.edit}
                        </button>
                        <button
                          type="button"
                          className="admin-button admin-button--danger"
                          onClick={() => setDeleteTarget(item)}
                        >
                          {copy.admin.table.delete}
                        </button>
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
              disabled={creating || !form.initialArtifact.source}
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
          <ArtifactSourceField
            key={artifactSourceKey}
            driveClient={clients.drive}
            value={form.initialArtifact.source}
            onChange={(source) =>
              setForm((current) => ({
                ...current,
                initialArtifact: { ...current.initialArtifact, source },
              }))
            }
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
                disabled={saving}
              >
                {copy.admin.editDrawer.cancel}
              </button>
              <button
                type="submit"
                form={editFormId}
                className={PRIMARY_BUTTON_CLASS}
                disabled={saving}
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
            <Field label={copy.admin.editDrawer.description}>
              <textarea
                className={`${INPUT_CLASS} min-h-24`}
                value={editTarget.description ?? ''}
                onChange={(event) => setEditTarget({ ...editTarget, description: event.target.value || null })}
                placeholder={copy.admin.editDrawer.descriptionPlaceholder}
                rows={4}
              />
            </Field>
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
    </section>
  );
}
