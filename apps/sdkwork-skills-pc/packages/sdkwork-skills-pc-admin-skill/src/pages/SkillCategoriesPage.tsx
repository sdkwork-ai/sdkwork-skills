import { useEffect, useId, useMemo, useRef, useState, type FormEvent } from 'react';
import type { DriveUploadImageService } from '@sdkwork/drive-upload-image-core';
import {
  createSkillCategory,
  deleteSkillCategory,
  listManagedSkillCategories,
  moveSkillCategory,
  packageManagePermissionForCategory,
  setSkillCategoriesStatus,
  updateSkillCategory,
} from '@sdkwork/skills-pc-admin-core';
import { useSkillsClients, type SkillCategoryRecord } from '@sdkwork/skills-pc-core';
import { ConfirmModal, SurfaceDrawer, useSkillsAdminCopy } from '@sdkwork/skills-pc-admin';
import {
  DriveUploadImage,
  type DriveUploadImageHandle,
  type DriveUploadImageProps,
} from 'sdkwork-drive-pc-upload-image';
import {
  AdminListPagination,
  DEFAULT_ADMIN_LIST_PAGE_SIZE,
} from '../components/AdminListPagination.tsx';
import { createSkillCategoryIconService } from '../uploadDeclaration.ts';

type UploadValue = NonNullable<DriveUploadImageProps['value']>;

/**
 * Skill category taxonomy, as declared by the backend write contract
 * (`CreateSkillCategoryCommand.categoryType` enum: `skill_market` |
 * `skills_collection`).
 *
 * The two are separate taxonomies over the same table, not two views of one
 * list: a *market* category files published packages for consumers, while a
 * *collection* category groups them for the operator. The console's package
 * form therefore resolves against one taxonomy, and an operator must be able to
 * see and curate each independently — hence the tab strip rather than a single
 * flat list.
 */
const CATEGORY_TYPES = ['skill_market', 'skills_collection'] as const;
type CategoryType = (typeof CATEGORY_TYPES)[number];

const INPUT_CLASS =
  'w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60';
const LABEL_TEXT_CLASS = 'text-xs font-medium text-zinc-400';
/** First editable control of a category form; the drawer opens focused on it
 *  instead of on its close button. */
const DRAWER_FIRST_FIELD_SELECTOR = 'input:not([disabled]), select, textarea';

/**
 * Image slots of a category logo accept every image mime type.
 *
 * The matcher compares `type` against each entry and only understands the
 * wildcard form (`image/*`); a bare `image/` prefix matches nothing and would
 * reject every picked file.
 */
const CATEGORY_IMAGE_ACCEPT = ['image/*'] as const;

/**
 * Anchor resolver of the create drawer.
 *
 * The category does not exist yet and the upload declaration is entity-anchored
 * (`DRIVE_SPEC.md` §18.3), so a picked image parks inside the field's own
 * controller and is flushed against the id the create returns.
 */
const PERSIST_FIRST_ANCHOR = () => null;

/**
 * Console ordering of one taxonomy: explicit sort weight first, then display
 * name. The admin list and the console category picker both read this order, so
 * they are ordered by the same function instead of each re-deriving it.
 */
function bySortWeightThenName(left: SkillCategoryRecord, right: SkillCategoryRecord): number {
  const byWeight = (left.sortWeight ?? 0) - (right.sortWeight ?? 0);
  if (byWeight !== 0) return byWeight;
  return (left.name ?? '').localeCompare(right.name ?? '');
}

/**
 * Permission code a market category grants.
 *
 * Delegates to the admin-core helper rather than re-deriving the string: the
 * console resolves a package's permission through
 * `packageManagePermissionForCategory` / `resolveCategoryPackagePermission`, so
 * a category created here must produce exactly the code the console will look
 * up. A *collection* is a presentation grouping and carries no
 * package-management grant, so it keeps `permissionCode` unset.
 */
const defaultPermissionCode = packageManagePermissionForCategory;

interface AttributeRow {
  id: number;
  key: string;
  value: string;
}

interface CreateFormState {
  categoryType: CategoryType;
  code: string;
  name: string;
  description: string;
  parentId: string;
  sortWeight: number;
  permissionCode: string;
  visible: boolean;
  status: 0 | 1;
  iconRef: string;
  tags: string[];
  attributes: AttributeRow[];
}

interface EditFormState {
  name: string;
  description: string;
  parentId: string;
  sortWeight: number;
  permissionCode: string;
  visible: boolean;
  status: 0 | 1;
  iconRef: string;
  tags: string[];
  attributes: AttributeRow[];
}

const EMPTY_CREATE: CreateFormState = {
  categoryType: 'skill_market',
  code: '',
  name: '',
  description: '',
  parentId: '',
  sortWeight: 0,
  permissionCode: '',
  visible: true,
  status: 1,
  iconRef: '',
  tags: [],
  attributes: [],
};

/**
 * Admin curation surface for the Skill category taxonomy.
 *
 * ## Why this page lives here
 * It is the page layer of the `sdkwork-skills-pc-admin-skill` package, which is
 * the module's own administrative surface. The host (`sdkwork-webserver`) only
 * mounts it; every rule below — which taxonomies exist, which fields are
 * mutable, what a permission code looks like — is owned here.
 *
 * ## What the backend does and does not allow
 * - `code` is **immutable**: `UpdateSkillCategoryCommand` carries no `code`
 *   field, so the edit form renders it read-only rather than pretending to
 *   accept an edit the server would ignore.
 * - `version` is **required** on update (optimistic concurrency) and is threaded
 *   from the record being edited, never from form state.
 * - There is **no delete endpoint** (`skillCategories` exposes list / create /
 *   retrieve / update). Rather than shipping a button that 404s, retirement is
 *   modelled as `status = 0` (disabled) plus `visible = false`, and the page says
 *   so explicitly. A disabled category stops being offered to the console
 *   picker while remaining addressable by packages already filed under it.
 */
export function SkillCategoriesPage() {
  const copy = useSkillsAdminCopy();
  const clients = useSkillsClients();
  const [categories, setCategories] = useState<SkillCategoryRecord[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [activeType, setActiveType] = useState<CategoryType>('skill_market');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  const [query, setQuery] = useState('');
  const [statusFilter, setStatusFilter] = useState<'all' | 'active' | 'disabled'>('all');
  const [createOpen, setCreateOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<SkillCategoryRecord | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<SkillCategoryRecord | null>(null);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [notice, setNotice] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  /**
   * Failure of the open create/edit drawer. It renders inside the drawer: a
   * page-level alert behind the drawer backdrop is invisible exactly when the
   * operator needs it, which made a rejected create look like a dead button.
   */
  const [formError, setFormError] = useState<string | null>(null);
  /** Failure of the delete command, rendered inside the confirm dialog. */
  const [deleteError, setDeleteError] = useState<string | null>(null);
  /** Tenant-wide bulk flip awaiting confirmation, with its own dialog error. */
  const [bulkTarget, setBulkTarget] = useState<'active' | 'disabled' | null>(null);
  const [bulkError, setBulkError] = useState<string | null>(null);
  const formAlertRef = useRef<HTMLDivElement | null>(null);
  // The submit buttons live in the drawer footer, outside the form element, so
  // they address their form by id.
  const createFormId = useId();
  const editFormId = useId();
  const createLogoRef = useRef<DriveUploadImageHandle | null>(null);
  const [createLogoPending, setCreateLogoPending] = useState(false);
  const [createForm, setCreateForm] = useState<CreateFormState>(EMPTY_CREATE);
  const [editForm, setEditForm] = useState<EditFormState>({
    name: '',
    description: '',
    parentId: '',
    sortWeight: 0,
    permissionCode: '',
    visible: true,
    status: 1,
    iconRef: '',
    tags: [],
    attributes: [],
  });

  // A rejected submit reports at the top of the drawer body; bring the message
  // into view even when the operator had scrolled down to the footer's submit
  // button before the request failed.
  useEffect(() => {
    if (formError) formAlertRef.current?.scrollIntoView({ block: 'nearest' });
  }, [formError]);

  const logoService = useMemo(
    () => createSkillCategoryIconService(clients.drive),
    [clients.drive],
  );

  async function reload() {
    // The tree renders the whole registry, so walk the backend pages
    // (bounded) instead of keeping the default first window only.
    const collected: SkillCategoryRecord[] = [];
    for (let pageNumber = 1; pageNumber <= 10; pageNumber += 1) {
      const page = await listManagedSkillCategories(clients, {
        page: pageNumber,
        pageSize: 200,
      });
      collected.push(...page.items);
      const total = Number(page.pageInfo.totalItems ?? collected.length);
      if (page.items.length === 0 || !Number.isFinite(total) || collected.length >= total) {
        break;
      }
    }
    setCategories(collected);
  }

  useEffect(() => {
    reload().catch((cause: Error) => setError(cause.message));
  }, [clients]);

  /** Categories of the taxonomy currently being curated, sorted the way the
   *  console orders them (sortWeight ascending, then name) so the admin list and
   *  the console picker never disagree on order. */
  const visibleCategories = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    return categories
      .filter((item) => (item.categoryType ?? 'skill_market') === activeType)
      .filter((item) => {
        if (statusFilter === 'active' && item.status !== 1) return false;
        if (statusFilter === 'disabled' && item.status === 1) return false;
        if (!keyword) return true;
        const parentName = item.parentId
          ? categories.find((candidate) => candidate.id === item.parentId)?.name ?? ''
          : '';
        const attributeText = Object.entries(item.attributes ?? {})
          .map(([key, value]) => `${key} ${value}`)
          .join(' ');
        return [
          item.name ?? '',
          item.code ?? '',
          item.description ?? '',
          parentName,
          (item.tags ?? []).join(' '),
          attributeText,
        ].some((value) => value.toLowerCase().includes(keyword));
      })
      .slice()
      .sort(bySortWeightThenName);
  }, [categories, activeType, query, statusFilter]);

  const childrenByParent = useMemo(() => {
    const map = new Map<string, SkillCategoryRecord[]>();
    for (const item of visibleCategories) {
      const parent = item.parentId ?? '0';
      const siblings = map.get(parent) ?? [];
      siblings.push(item);
      map.set(parent, siblings);
    }
    return map;
  }, [visibleCategories]);

  const treeRows = useMemo(() => {
    const rows: { item: SkillCategoryRecord; depth: number; hasChildren: boolean }[] = [];
    const visit = (item: SkillCategoryRecord, depth: number) => {
      const children = childrenByParent.get(item.id) ?? [];
      rows.push({ item, depth, hasChildren: children.length > 0 });
      if (collapsed.has(item.id)) return;
      for (const child of children) visit(child, depth + 1);
    };
    const roots = visibleCategories.filter(
      (item) => !item.parentId || !visibleCategories.some((candidate) => candidate.id === item.parentId),
    );
    for (const root of roots) visit(root, 0);
    return rows;
  }, [childrenByParent, collapsed, visibleCategories]);

  /** Page of the flattened tree the table renders.
   *
   *  The whole registry stays loaded: the tab counts, the empty state and the
   *  parent-option list below all need every row, so this list pages in the
   *  browser while the package list pages on the server. `page` is clamped
   *  during render rather than in an effect, so a taxonomy that shrinks under
   *  the operator (a reload after an update) can never slice past the end. */
  const totalItems = treeRows.length;
  const totalPages = Math.max(1, Math.ceil(totalItems / pageSize));
  const currentPage = Math.min(Math.max(1, page), totalPages);
  const pagedRows = treeRows.slice((currentPage - 1) * pageSize, currentPage * pageSize);

  /**
   * Parent options come from the whole taxonomy, not from the filtered list.
   *
   * Deriving them from `visibleCategories` coupled the edit form to the table's
   * search and status filters: with "disabled" selected, a retired parent
   * vanished from the select and the operator could not keep the category where
   * it already lives. The tree exclusion below walks the same full pool, so a
   * category still cannot be re-parented onto itself or into its own subtree.
   */
  const parentOptions = useMemo(() => {
    const type = editTarget ? editTarget.categoryType ?? 'skill_market' : activeType;
    const pool = categories
      .filter((item) => (item.categoryType ?? 'skill_market') === type)
      .slice()
      .sort(bySortWeightThenName);
    if (!editTarget) return pool;
    const excluded = new Set<string>([editTarget.id]);
    const frontier = [editTarget.id];
    while (frontier.length > 0) {
      const current = frontier.pop();
      if (!current) continue;
      for (const child of pool) {
        if (child.parentId !== current || excluded.has(child.id)) continue;
        excluded.add(child.id);
        frontier.push(child.id);
      }
    }
    return pool.filter((item) => !excluded.has(item.id));
  }, [activeType, categories, editTarget]);

  /** Parent options of the create drawer, for the taxonomy it is creating into. */
  const createParentOptions = useMemo(
    () =>
      categories
        .filter((item) => (item.categoryType ?? 'skill_market') === createForm.categoryType)
        .slice()
        .sort(bySortWeightThenName),
    [categories, createForm.categoryType],
  );

  const counts = useMemo(() => {
    const next: Record<CategoryType, number> = { skill_market: 0, skills_collection: 0 };
    for (const item of categories) {
      const type = (item.categoryType ?? 'skill_market') as CategoryType;
      if (type in next) next[type] += 1;
    }
    return next;
  }, [categories]);

  function openCreate() {
    setFormError(null);
    setCreateLogoPending(false);
    setCreateForm({ ...EMPTY_CREATE, categoryType: activeType });
    setCreateOpen(true);
  }

  /** Closing is refused while a write is in flight, so a submit can never land
   *  on a form the operator has already dismissed. */
  function closeCreate() {
    if (submitting) return;
    setCreateOpen(false);
    setFormError(null);
  }

  function openEdit(category: SkillCategoryRecord) {
    setFormError(null);
    setEditTarget(category);
    setEditForm({
      name: category.name ?? '',
      description: category.description ?? '',
      parentId: category.parentId ?? '',
      sortWeight: category.sortWeight ?? 0,
      permissionCode: category.permissionCode ?? '',
      visible: category.visible ?? true,
      status: category.status === 0 ? 0 : 1,
      iconRef: category.iconRef ?? '',
      tags: [...(category.tags ?? [])],
      attributes: Object.entries(category.attributes ?? {}).map(([key, value], index) => ({
        id: index + 1,
        key,
        value,
      })),
    });
  }

  function closeEdit() {
    if (submitting) return;
    setEditTarget(null);
    setFormError(null);
  }

  function attributesRecord(rows: AttributeRow[]): Record<string, string> {
    const record: Record<string, string> = {};
    for (const row of rows) {
      const key = row.key.trim();
      if (key) record[key] = row.value.trim();
    }
    return record;
  }

  async function onCreate(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setFormError(null);
    setSubmitting(true);
    try {
      const code = createForm.code.trim();
      // `iconRef` is deliberately not part of the create command: the image is
      // optional and, when the operator picked one, it is flushed below against
      // the id this call returns.
      const created = await createSkillCategory(clients, {
        categoryType: createForm.categoryType,
        code,
        name: createForm.name.trim(),
        description: createForm.description.trim() || undefined,
        parentId: createForm.parentId.trim() || undefined,
        sortWeight: createForm.sortWeight,
        // A market category needs a permission grant; a collection is a
        // presentation grouping and is created without one.
        permissionCode:
          createForm.categoryType === 'skill_market'
            ? createForm.permissionCode.trim() || defaultPermissionCode(code)
            : undefined,
        visible: createForm.visible,
        status: createForm.status,
        tags: createForm.tags,
        attributes: attributesRecord(createForm.attributes),
      });
      // Flush before closing: closing unmounts the upload field, and its
      // controller destroys the parked file with it.
      const logoWarning = await flushCreateLogo(created);
      setCreateOpen(false);
      setCreateLogoPending(false);
      setActiveType(createForm.categoryType);
      // Creating a category of another taxonomy switches the tab, so the table
      // starts from that taxonomy's first page like a manual tab switch.
      setPage(1);
      await reload();
      // The create succeeded, so this is reported as a failure banner rather
      // than a success notice: the category exists, its image does not.
      if (logoWarning) setError(logoWarning);
    } catch (cause) {
      setFormError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSubmitting(false);
    }
  }

  /**
   * Uploads the image parked in the create drawer against the new category and
   * stores it as the category's `iconRef`.
   *
   * Returns a warning instead of throwing when the category itself was created
   * but its optional image did not make it: the create is not rolled back, and
   * the operator needs to hear about the half that failed.
   */
  async function flushCreateLogo(created: SkillCategoryRecord): Promise<string | null> {
    const handle = createLogoRef.current;
    if (!handle?.hasPending()) return null;
    try {
      const values = await handle.uploadPending({ appResourceId: created.id });
      const uploaded = values[values.length - 1];
      if (!uploaded) return null;
      await updateSkillCategory(clients, created.id, {
        version: created.version,
        iconRef: uploaded.uri,
      });
      return null;
    } catch (cause) {
      return copy.categories.notices.logoUploadFailed(
        cause instanceof Error ? cause.message : String(cause),
      );
    }
  }

  async function onUpdate(event: FormEvent) {
    event.preventDefault();
    const target = editTarget;
    if (!target) return;
    setError(null);
    setFormError(null);
    setSubmitting(true);
    try {
      await updateSkillCategory(clients, target.id, {
        version: target.version,
        name: editForm.name.trim(),
        description: editForm.description.trim() || null,
        parentId: editForm.parentId.trim() || null,
        sortWeight: editForm.sortWeight,
        // `permissionCode` is `string | undefined` on the write contract (not
        // nullable), so an emptied field is sent as `undefined` and the server
        // keeps its current value rather than receiving an explicit null.
        permissionCode: editForm.permissionCode.trim() || undefined,
        visible: editForm.visible,
        status: editForm.status,
        iconRef: editForm.iconRef.trim() || null,
        tags: editForm.tags,
        attributes: attributesRecord(editForm.attributes),
      });
      setEditTarget(null);
      await reload();
    } catch (cause) {
      setFormError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSubmitting(false);
    }
  }

  async function runAction(action: () => Promise<unknown>, message: string) {
    setError(null);
    setNotice(null);
    setSubmitting(true);
    try {
      await action();
      setNotice(message);
      await reload();
      return true;
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      return false;
    } finally {
      setSubmitting(false);
    }
  }

  function toggleStatus(item: SkillCategoryRecord) {
    const next = item.status === 1 ? 0 : 1;
    void runAction(
      () =>
        updateSkillCategory(clients, item.id, {
          version: item.version,
          status: next,
        }),
      copy.categories.notices.status(
        item.name,
        next === 1 ? copy.categories.table.enabled : copy.categories.table.disabled,
      ),
    );
  }

  function move(item: SkillCategoryRecord, direction: 'up' | 'down') {
    void runAction(
      () => moveSkillCategory(clients, item.id, direction),
      copy.categories.notices.moved(item.name),
    );
  }

  /** Tenant-wide bulk flip for the taxonomy in view, in one backend statement. */
  async function confirmBulkStatus() {
    const target = bulkTarget;
    if (!target || submitting) return;
    setError(null);
    setNotice(null);
    setBulkError(null);
    setSubmitting(true);
    try {
      const result = await setSkillCategoriesStatus(clients, {
        status: target === 'active' ? 1 : 0,
        categoryType: activeType,
      });
      setBulkTarget(null);
      setNotice(
        copy.categories.bulk.done(
          result.updatedCount,
          target === 'active' ? copy.categories.table.enabled : copy.categories.table.disabled,
        ),
      );
      await reload();
    } catch (cause) {
      setBulkError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSubmitting(false);
    }
  }

  async function confirmDelete() {
    const target = deleteTarget;
    if (!target || submitting) return;
    setError(null);
    setNotice(null);
    setDeleteError(null);
    setSubmitting(true);
    try {
      await deleteSkillCategory(clients, target.id);
      setDeleteTarget(null);
      setNotice(copy.categories.notices.deleted(target.name));
      await reload();
    } catch (cause) {
      // The backend refuses a category that still has a subtree or filed
      // packages; that reason has to stay readable inside the open dialog.
      setDeleteError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section className="embedded-fill-page">
      <header className="admin-page-header">
        <div>
          <h2 className="admin-page-header__title">{copy.categories.title}</h2>
          <p className="admin-page-header__description">{copy.categories.description}</p>
        </div>
        <div className="admin-page-header__actions">
          <button
            type="button"
            className="admin-button admin-button--secondary"
            disabled={submitting}
            onClick={() => {
              setBulkError(null);
              setBulkTarget('active');
            }}
          >
            {copy.categories.bulk.enableAll}
          </button>
          <button
            type="button"
            className="admin-button admin-button--secondary"
            disabled={submitting}
            onClick={() => {
              setBulkError(null);
              setBulkTarget('disabled');
            }}
          >
            {copy.categories.bulk.disableAll}
          </button>
          <button type="button" className="admin-button admin-button--primary" onClick={openCreate}>
            {copy.categories.create}
          </button>
        </div>
      </header>

      {/* A drawer or dialog covers this band, so its own failure is rendered
          inside it instead of behind the backdrop. */}
      {error && !createOpen && editTarget === null ? (
        <div role="alert" className="admin-alert admin-alert--error">
          {error}
        </div>
      ) : null}
      {notice ? (
        <div role="status" className="admin-alert admin-alert--success">
          {notice}
        </div>
      ) : null}

      <div className="data-surface">
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <div
              className="admin-segmented"
              role="group"
              aria-label={copy.categories.taxonomyAria}
            >
              {CATEGORY_TYPES.map((type) => (
                <button
                  key={type}
                  type="button"
                  className="admin-segmented__item"
                  aria-pressed={activeType === type}
                  onClick={() => {
                    setActiveType(type);
                    // A taxonomy switch redefines the list, so start at its
                    // first page.
                    setPage(1);
                  }}
                >
                  {copy.categories.types[type]} ({counts[type]})
                </button>
              ))}
            </div>
            <label className="admin-field admin-field--search">
              <span className="admin-field__label">{copy.categories.search}</span>
              <input
                className="admin-control"
                onChange={(event) => {
                  setQuery(event.target.value);
                  setPage(1);
                }}
                placeholder={copy.categories.searchPlaceholder}
                value={query}
              />
            </label>
            <div className="admin-field">
              <span className="admin-field__label">{copy.categories.table.state}</span>
              <div className="admin-segmented" role="group" aria-label={copy.categories.table.state}>
                {(['all', 'active', 'disabled'] as const).map((value) => (
                  <button
                    aria-pressed={statusFilter === value}
                    className="admin-segmented__item"
                    key={value}
                    onClick={() => {
                      setStatusFilter(value);
                      setPage(1);
                    }}
                    type="button"
                  >
                    {value === 'all'
                      ? copy.categories.statusAll
                      : value === 'active'
                        ? copy.categories.statusActive
                        : copy.categories.statusDisabled}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </div>

        <div className="table-frame">
          {visibleCategories.length === 0 ? (
            <div className="empty-state">
              {categories.some((item) => (item.categoryType ?? 'skill_market') === activeType) ? (
                <>
                  <h3>{copy.categories.noResults}</h3>
                  <button
                    type="button"
                    className="admin-button admin-button--secondary"
                    onClick={() => {
                      setQuery('');
                      setStatusFilter('all');
                      setPage(1);
                    }}
                  >
                    {copy.categories.clearFilters}
                  </button>
                </>
              ) : (
                <>
                  <h3>{copy.categories.empty.title(copy.categories.types[activeType])}</h3>
                  <p>{copy.categories.empty.description}</p>
                  <button type="button" className="admin-button admin-button--primary" onClick={openCreate}>
                    {copy.categories.empty.create}
                  </button>
                </>
              )}
            </div>
          ) : (
            <table className="admin-list-table">
              <thead>
                <tr>
                  <th>{copy.categories.table.name}</th>
                  <th>{copy.categories.table.logo}</th>
                  <th>{copy.categories.table.code}</th>
                  <th>{copy.categories.table.parent}</th>
                  <th>{copy.categories.table.permission}</th>
                  <th>{copy.categories.table.sort}</th>
                  <th>{copy.categories.table.state}</th>
                  <th>{copy.categories.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {pagedRows.map(({ item, depth, hasChildren }) => {
                  const parent = item.parentId
                    ? categories.find((candidate) => candidate.id === item.parentId)
                    : undefined;
                  const siblings =
                    childrenByParent.get(item.parentId ?? '0') ?? visibleCategories;
                  const siblingIndex = siblings.findIndex(
                    (candidate) => candidate.id === item.id,
                  );
                  return (
                    <tr key={item.id}>
                      <td className="font-medium">
                        <div
                          className="flex items-center gap-1.5"
                          style={{ paddingLeft: depth > 0 ? `${depth * 1.25}rem` : undefined }}
                        >
                          {hasChildren ? (
                            <button
                              type="button"
                              className="admin-button admin-button--ghost h-6 w-6 p-0"
                              aria-label={
                                collapsed.has(item.id)
                                  ? copy.categories.table.expand
                                  : copy.categories.table.collapse
                              }
                              onClick={() =>
                                setCollapsed((current) => {
                                  const next = new Set(current);
                                  if (next.has(item.id)) next.delete(item.id);
                                  else next.add(item.id);
                                  return next;
                                })
                              }
                            >
                              {collapsed.has(item.id) ? '▸' : '▾'}
                            </button>
                          ) : (
                            <span className="inline-block h-6 w-6" aria-hidden="true" />
                          )}
                          <span>{item.name}</span>
                        </div>
                      </td>
                      <td>
                        <CategoryIconThumb
                          alt=""
                          emptyLabel={copy.categories.table.noValue}
                          reference={item.iconRef ?? ''}
                          service={logoService}
                        />
                      </td>
                      <td>
                        <code className="font-mono text-xs">{item.code}</code>
                      </td>
                      <td>{parent ? parent.name : copy.categories.table.noValue}</td>
                      <td>
                        {item.permissionCode ? (
                          <code className="font-mono text-xs">{item.permissionCode}</code>
                        ) : (
                          <span>{copy.categories.table.noValue}</span>
                        )}
                      </td>
                      <td>{item.sortWeight}</td>
                      <td>
                        {item.status === 1 ? (
                          <span className="admin-badge admin-badge--success">
                            {copy.categories.table.enabled}
                          </span>
                        ) : (
                          <span className="admin-badge admin-badge--neutral">
                            {copy.categories.table.disabled}
                          </span>
                        )}
                        {!item.visible ? (
                          <span className="ml-1.5 text-xs text-zinc-500">
                            {copy.categories.table.hidden}
                          </span>
                        ) : null}
                      </td>
                      <td>
                        <div className="flex flex-wrap items-center gap-1">
                          <button
                            type="button"
                            className="admin-button admin-button--secondary"
                            onClick={() => openEdit(item)}
                          >
                            {copy.categories.table.edit}
                          </button>
                          <button
                            type="button"
                            className="admin-button admin-button--secondary"
                            disabled={submitting}
                            onClick={() => toggleStatus(item)}
                          >
                            {item.status === 1
                              ? copy.categories.table.disable
                              : copy.categories.table.enable}
                          </button>
                          <button
                            type="button"
                            className="admin-button admin-button--ghost"
                            aria-label={copy.categories.table.moveUp}
                            title={copy.categories.table.moveUp}
                            disabled={submitting || siblingIndex <= 0}
                            onClick={() => move(item, 'up')}
                          >
                            ↑
                          </button>
                          <button
                            type="button"
                            className="admin-button admin-button--ghost"
                            aria-label={copy.categories.table.moveDown}
                            title={copy.categories.table.moveDown}
                            disabled={
                              submitting ||
                              siblingIndex < 0 ||
                              siblingIndex >= siblings.length - 1
                            }
                            onClick={() => move(item, 'down')}
                          >
                            ↓
                          </button>
                          <button
                            type="button"
                            className="admin-button admin-button--danger"
                            disabled={submitting}
                            onClick={() => {
                              setDeleteError(null);
                              setDeleteTarget(item);
                            }}
                          >
                            {copy.categories.table.delete}
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>

        {visibleCategories.length > 0 ? (
          <AdminListPagination
            page={currentPage}
            pageSize={pageSize}
            itemCount={pagedRows.length}
            totalItems={totalItems}
            hasNextPage={currentPage < totalPages}
            copy={copy.pagination}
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
        title={copy.categories.drawer.createTitle}
        description={copy.categories.drawer.createDescription}
        initialFocusSelector={DRAWER_FIRST_FIELD_SELECTOR}
        onClose={closeCreate}
        footer={
          <div className="flex items-center justify-end gap-2">
            <button
              type="button"
              className="admin-button admin-button--secondary"
              onClick={closeCreate}
              disabled={submitting}
            >
              {copy.categories.drawer.cancel}
            </button>
            <button
              type="submit"
              form={createFormId}
              className="admin-button admin-button--primary"
              disabled={submitting}
            >
              {submitting ? copy.categories.drawer.creating : copy.categories.drawer.create}
            </button>
          </div>
        }
      >
        <form id={createFormId} onSubmit={onCreate} className="grid gap-4">
          {formError ? (
            <div ref={formAlertRef} role="alert" className="admin-alert admin-alert--error">
              {formError}
            </div>
          ) : null}
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.taxonomy}</span>
            <select
              className={INPUT_CLASS}
              value={createForm.categoryType}
              onChange={(event) =>
                setCreateForm({ ...createForm, categoryType: event.target.value as CategoryType })
              }
            >
              {CATEGORY_TYPES.map((type) => (
                <option key={type} value={type}>
                  {copy.categories.types[type]}
                </option>
              ))}
            </select>
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.code}</span>
            <input
              className={INPUT_CLASS}
              value={createForm.code}
              onChange={(event) => {
                const code = event.target.value;
                setCreateForm((prev) => ({
                  ...prev,
                  code,
                  // Keep the suggested permission in step with the code until
                  // the operator overrides it, so a market category never lands
                  // without the grant the console looks up.
                  permissionCode:
                    prev.permissionCode === '' || prev.permissionCode === defaultPermissionCode(prev.code)
                      ? defaultPermissionCode(code)
                      : prev.permissionCode,
                }));
              }}
              placeholder={copy.categories.drawer.codePlaceholder}
              required
            />
            <small className="text-xs text-zinc-500">{copy.categories.drawer.codeHint}</small>
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.name}</span>
            <input
              className={INPUT_CLASS}
              value={createForm.name}
              onChange={(event) => setCreateForm({ ...createForm, name: event.target.value })}
              placeholder={copy.categories.drawer.namePlaceholder}
              required
            />
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.description}</span>
            <textarea
              className={INPUT_CLASS}
              value={createForm.description}
              onChange={(event) => setCreateForm({ ...createForm, description: event.target.value })}
              rows={3}
            />
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.parent}</span>
            <select
              className={INPUT_CLASS}
              value={createForm.parentId}
              onChange={(event) => setCreateForm({ ...createForm, parentId: event.target.value })}
            >
              <option value="">{copy.categories.drawer.parentNone}</option>
              {createParentOptions.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.sortWeight}</span>
            <input
              className={INPUT_CLASS}
              type="number"
              value={createForm.sortWeight}
              onChange={(event) =>
                setCreateForm({ ...createForm, sortWeight: Number(event.target.value) || 0 })
              }
            />
            <small className="text-xs text-zinc-500">
              {copy.categories.drawer.sortWeightHint}
            </small>
          </label>
          {createForm.categoryType === 'skill_market' ? (
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.permission}</span>
              <input
                className={INPUT_CLASS}
                value={createForm.permissionCode}
                onChange={(event) =>
                  setCreateForm({ ...createForm, permissionCode: event.target.value })
                }
                placeholder={defaultPermissionCode(createForm.code || 'category')}
              />
              <small className="text-xs text-zinc-500">
                {copy.categories.drawer.permissionHint}
              </small>
            </label>
          ) : null}
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.status}</span>
            <select
              className={INPUT_CLASS}
              value={createForm.status}
              onChange={(event) =>
                setCreateForm({
                  ...createForm,
                  status: Number(event.target.value) === 0 ? 0 : 1,
                })
              }
            >
              <option value={1}>{copy.categories.drawer.statusEnabled}</option>
              <option value={0}>{copy.categories.drawer.statusDisabled}</option>
            </select>
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.visible}</span>
            <input
              className="size-4 rounded border-zinc-600 bg-zinc-800"
              type="checkbox"
              checked={createForm.visible}
              onChange={(event) => setCreateForm({ ...createForm, visible: event.target.checked })}
            />
          </label>
          <div className="grid gap-1.5 text-sm">
            <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.logo}</span>
            <DriveUploadImage
              ref={createLogoRef}
              accept={CATEGORY_IMAGE_ACCEPT}
              appResourceId={PERSIST_FIRST_ANCHOR}
              copy={copy.categories.logoCopy}
              disabled={submitting}
              onChange={(value) =>
                setCreateForm((current) => ({ ...current, iconRef: value?.uri ?? '' }))
              }
              onPendingChange={setCreateLogoPending}
              service={logoService}
              shape="rounded"
              sizePx={56}
              value={
                createForm.iconRef
                  ? { source: 'drive', uri: createForm.iconRef, metadata: {} }
                  : null
              }
            />
            <small className="text-xs text-zinc-500">
              {createLogoPending
                ? copy.categories.drawer.logoPending
                : copy.categories.drawer.logoOptional}
            </small>
          </div>
          <TaxonomyFields
            attributes={createForm.attributes}
            copy={copy}
            onChange={(tags, attributes) => setCreateForm((current) => ({ ...current, tags, attributes }))}
            tags={createForm.tags}
          />
        </form>
      </SurfaceDrawer>

      <SurfaceDrawer
        open={editTarget != null}
        title={
          editTarget
            ? copy.categories.drawer.editTitle(editTarget.name)
            : copy.categories.drawer.editFallbackTitle
        }
        description={copy.categories.drawer.editDescription}
        initialFocusSelector={DRAWER_FIRST_FIELD_SELECTOR}
        onClose={closeEdit}
        footer={
          editTarget ? (
            <div className="flex items-center justify-end gap-2">
              <button
                type="button"
                className="admin-button admin-button--secondary"
                onClick={closeEdit}
                disabled={submitting}
              >
                {copy.categories.drawer.cancel}
              </button>
              <button
                type="submit"
                form={editFormId}
                className="admin-button admin-button--primary"
                disabled={submitting}
              >
                {submitting ? copy.categories.drawer.saving : copy.categories.drawer.save}
              </button>
            </div>
          ) : null
        }
      >
        {editTarget ? (
          <form id={editFormId} onSubmit={onUpdate} className="grid gap-4">
            {formError ? (
              <div ref={formAlertRef} role="alert" className="admin-alert admin-alert--error">
                {formError}
              </div>
            ) : null}
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.code}</span>
              <input className="w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 disabled:opacity-60" value={editTarget.code} readOnly disabled />
              <small className="text-xs text-zinc-500">
                {copy.categories.drawer.codeEditHint}
              </small>
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.taxonomy}</span>
              <input
                className={INPUT_CLASS}
                value={copy.categories.types[(editTarget.categoryType ?? 'skill_market') as CategoryType]}
                readOnly
                disabled
              />
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.name}</span>
              <input
                className={INPUT_CLASS}
                value={editForm.name}
                onChange={(event) => setEditForm({ ...editForm, name: event.target.value })}
                required
              />
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.description}</span>
              <textarea
                className={INPUT_CLASS}
                value={editForm.description}
                onChange={(event) => setEditForm({ ...editForm, description: event.target.value })}
                rows={3}
              />
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.parent}</span>
              <select
                className={INPUT_CLASS}
                value={editForm.parentId}
                onChange={(event) => setEditForm({ ...editForm, parentId: event.target.value })}
              >
                <option value="">{copy.categories.drawer.parentNone}</option>
                {parentOptions.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.sortWeight}</span>
              <input
                className={INPUT_CLASS}
                type="number"
                value={editForm.sortWeight}
                onChange={(event) =>
                  setEditForm({ ...editForm, sortWeight: Number(event.target.value) || 0 })
                }
              />
            </label>
            {/* Permission grants belong to the market taxonomy only; a
                collection groups packages for the operator and carries none,
                so it is not offered an editable grant the server would drop. */}
            {(editTarget.categoryType ?? 'skill_market') === 'skill_market' ? (
              <label className="grid gap-1.5 text-sm">
                <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.permission}</span>
                <input
                  className={INPUT_CLASS}
                  value={editForm.permissionCode}
                  onChange={(event) =>
                    setEditForm({ ...editForm, permissionCode: event.target.value })
                  }
                  placeholder={defaultPermissionCode(editTarget.code || 'category')}
                />
                <small className="text-xs text-zinc-500">
                  {copy.categories.drawer.permissionEditHint}
                </small>
              </label>
            ) : null}
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.status}</span>
              <select
                className={INPUT_CLASS}
                value={editForm.status}
                onChange={(event) =>
                  setEditForm({ ...editForm, status: Number(event.target.value) === 0 ? 0 : 1 })
                }
              >
                <option value={1}>{copy.categories.drawer.statusEnabled}</option>
                <option value={0}>{copy.categories.drawer.statusDisabled}</option>
              </select>
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.visible}</span>
              <input
                className="size-4 rounded border-zinc-600 bg-zinc-800"
                type="checkbox"
                checked={editForm.visible}
                onChange={(event) => setEditForm({ ...editForm, visible: event.target.checked })}
              />
            </label>
            <div className="grid gap-1.5 text-sm">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.logo}</span>
              <DriveUploadImage
                accept={CATEGORY_IMAGE_ACCEPT}
                appResourceId={editTarget?.id ?? ''}
                copy={copy.categories.logoCopy}
                disabled={submitting}
                onChange={(value) =>
                  setEditForm((current) => ({ ...current, iconRef: value?.uri ?? '' }))
                }
                service={logoService}
                shape="rounded"
                sizePx={56}
                value={
                  editForm.iconRef
                    ? { source: 'drive', uri: editForm.iconRef, metadata: {} }
                    : null
                }
              />
              <small className="text-xs text-zinc-500">{copy.categories.drawer.logoHint}</small>
            </div>
            <TaxonomyFields
              attributes={editForm.attributes}
              copy={copy}
              onChange={(tags, attributes) =>
                setEditForm((current) => ({ ...current, tags, attributes }))
              }
              tags={editForm.tags}
            />
          </form>
        ) : null}
      </SurfaceDrawer>

      <ConfirmModal
        open={deleteTarget !== null}
        title={copy.categories.table.delete}
        description={
          deleteTarget ? copy.categories.confirmDelete(deleteTarget.name) : ''
        }
        error={deleteError}
        confirmLabel={copy.categories.table.delete}
        cancelLabel={copy.categories.drawer.cancel}
        busy={submitting}
        onCancel={() => {
          if (submitting) return;
          setDeleteTarget(null);
          setDeleteError(null);
        }}
        onConfirm={() => {
          void confirmDelete();
        }}
      />

      <ConfirmModal
        open={bulkTarget !== null}
        title={
          bulkTarget === 'active'
            ? copy.categories.bulk.enableAllTitle
            : copy.categories.bulk.disableAllTitle
        }
        description={
          bulkTarget === 'active'
            ? copy.categories.bulk.enableAllDescription(copy.categories.types[activeType])
            : copy.categories.bulk.disableAllDescription(copy.categories.types[activeType])
        }
        error={bulkError}
        confirmLabel={
          bulkTarget === 'active' ? copy.categories.bulk.enableAll : copy.categories.bulk.disableAll
        }
        cancelLabel={copy.categories.drawer.cancel}
        busy={submitting}
        onCancel={() => {
          if (submitting) return;
          setBulkTarget(null);
          setBulkError(null);
        }}
        onConfirm={() => {
          void confirmBulkStatus();
        }}
      />
    </section>
  );
}

/**
 * Category image in the list.
 *
 * `iconRef` is a `drive://` identity rather than a delivery URL, so it is
 * resolved through the same Drive image service the upload field uses; an
 * absolute `http(s)` reference is rendered directly. The cell keeps a constant
 * height while the preview resolves, and falls back to the empty marker when
 * the reference cannot be read, so a broken image never leaves a hole in a row.
 */
function CategoryIconThumb({
  reference,
  service,
  alt,
  emptyLabel,
}: {
  reference: string;
  service: DriveUploadImageService;
  alt: string;
  emptyLabel: string;
}) {
  const [preview, setPreview] = useState<string | null>(null);
  const [settled, setSettled] = useState(false);

  useEffect(() => {
    if (!reference) {
      setPreview(null);
      setSettled(true);
      return;
    }
    if (/^https?:\/\//i.test(reference)) {
      setPreview(reference);
      setSettled(true);
      return;
    }
    let active = true;
    setSettled(false);
    service
      .resolvePreview({ uri: reference })
      .then((url) => {
        if (!active) return;
        setPreview(url);
        setSettled(true);
      })
      .catch(() => {
        if (!active) return;
        setPreview(null);
        setSettled(true);
      });
    return () => {
      active = false;
    };
  }, [reference, service]);

  if (!preview) {
    return settled ? (
      <span className="text-xs text-zinc-500">{emptyLabel}</span>
    ) : (
      <span aria-hidden="true" className="inline-block h-8 w-8 rounded-md bg-zinc-800" />
    );
  }
  return (
    <img alt={alt} className="h-8 w-8 rounded-md object-cover" loading="lazy" src={preview} />
  );
}

function TaxonomyFields({
  tags,
  attributes,
  onChange,
  copy,
}: {
  tags: string[];
  attributes: AttributeRow[];
  onChange: (tags: string[], attributes: AttributeRow[]) => void;
  copy: ReturnType<typeof useSkillsAdminCopy>;
}) {
  const [draft, setDraft] = useState('');

  const addTag = () => {
    const value = draft.trim();
    if (!value) return;
    if (!tags.some((tag) => tag.toLowerCase() === value.toLowerCase())) {
      onChange([...tags, value], attributes);
    }
    setDraft('');
  };

  const addAttribute = () => {
    const id = attributes.reduce((max, row) => Math.max(max, row.id), 0) + 1;
    onChange(tags, [...attributes, { id, key: '', value: '' }]);
  };

  return (
    <>
      <div className="grid gap-2 text-sm">
        <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.tags}</span>
        <div className="flex flex-wrap gap-1.5">
          {tags.map((tag) => (
            <span
              key={tag}
              className="inline-flex items-center gap-1 rounded-full bg-zinc-800 px-2 py-0.5 text-xs text-zinc-200"
            >
              {tag}
              <button
                type="button"
                aria-label={`${copy.categories.drawer.removeTag}: ${tag}`}
                className="text-zinc-500 hover:text-zinc-200"
                onClick={() => onChange(tags.filter((item) => item !== tag), attributes)}
              >
                ×
              </button>
            </span>
          ))}
        </div>
        <div className="flex gap-2">
          <input
            className={INPUT_CLASS}
            value={draft}
            placeholder={copy.categories.drawer.tagPlaceholder}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                event.preventDefault();
                addTag();
              }
            }}
          />
          <button type="button" className="admin-button admin-button--secondary" onClick={addTag}>
            {copy.categories.drawer.addTag}
          </button>
        </div>
        <small className="text-xs text-zinc-500">{copy.categories.drawer.tagsHint}</small>
      </div>

      <div className="grid gap-2 text-sm">
        <span className={LABEL_TEXT_CLASS}>{copy.categories.drawer.attributes}</span>
        {attributes.length === 0 ? (
          <small className="text-xs text-zinc-500">
            {copy.categories.drawer.emptyAttributes}
          </small>
        ) : null}
        {attributes.map((row) => (
          <div className="flex items-center gap-2" key={row.id}>
            <input
              className={INPUT_CLASS}
              value={row.key}
              placeholder={copy.categories.drawer.attributeKey}
              onChange={(event) =>
                onChange(
                  tags,
                  attributes.map((item) =>
                    item.id === row.id ? { ...item, key: event.target.value } : item,
                  ),
                )
              }
            />
            <input
              className={INPUT_CLASS}
              value={row.value}
              placeholder={copy.categories.drawer.attributeValue}
              onChange={(event) =>
                onChange(
                  tags,
                  attributes.map((item) =>
                    item.id === row.id ? { ...item, value: event.target.value } : item,
                  ),
                )
              }
            />
            <button
              type="button"
              className="admin-button admin-button--ghost"
              aria-label={copy.categories.drawer.removeAttribute}
              onClick={() => onChange(tags, attributes.filter((item) => item.id !== row.id))}
            >
              ×
            </button>
          </div>
        ))}
        <button
          type="button"
          className="admin-button admin-button--secondary justify-self-start"
          onClick={addAttribute}
        >
          {copy.categories.drawer.addAttribute}
        </button>
        <small className="text-xs text-zinc-500">
          {copy.categories.drawer.attributesHint}
        </small>
      </div>
    </>
  );
}
