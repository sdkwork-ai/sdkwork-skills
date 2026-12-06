import { useEffect, useMemo, useState, type FormEvent, type ReactNode } from 'react';
import {
  deleteFeaturedShelf,
  listFeaturedShelves,
  listManagedSkillPackages,
  upsertFeaturedShelf,
  type FeaturedShelfAdminRecord,
  type FeaturedShelfMemberCommand,
  type UpsertFeaturedShelfCommand,
} from '@sdkwork/skills-pc-admin-core';
import { useSkillsClients } from '@sdkwork/skills-pc-core';

import { ConfirmModal, SurfaceDrawer } from '../components/SurfaceOverlay.tsx';
import { RoleMultiSelect } from '../components/RoleMultiSelect.tsx';
import { SelectionField } from '../components/SelectionField.tsx';
import { SelectionModal } from '../components/SelectionModal.tsx';
import { useSkillsAdminCopy } from '../copy/skillsAdminCopy';

const INPUT_CLASS =
  'w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60';
const LABEL_CLASS = 'grid gap-1.5 text-sm';
const LABEL_TEXT_CLASS = 'text-xs font-medium text-zinc-400';
const SECONDARY_BUTTON_CLASS =
  'rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-700/60 disabled:opacity-60';
const PRIMARY_BUTTON_CLASS =
  'rounded-md bg-blue-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-blue-500 disabled:opacity-60';
const DANGER_BUTTON_CLASS =
  'rounded-md bg-red-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-500 disabled:opacity-60';
const ALERT_CLASS = 'admin-alert admin-alert--error';
const VISIBILITY_OPTIONS = ['private', 'organization', 'tenant', 'public'] as const;
const KIND_OPTIONS = ['item', 'collection'] as const;

type FeaturedKind = (typeof KIND_OPTIONS)[number];
type FeaturedVisibility = (typeof VISIBILITY_OPTIONS)[number];

interface MemberDraft {
  itemKey: string;
  sortOrder: number;
  installWithCollection: boolean;
  displayName: string;
  displayDescription: string;
}

interface ShelfDraft {
  shelfCode: string;
  kind: FeaturedKind;
  title: string;
  description: string;
  artworkUrl: string;
  sortOrder: number;
  visibility: FeaturedVisibility;
  allowedRoleCodes: string[];
  members: MemberDraft[];
}

function emptyDraft(): ShelfDraft {
  return {
    shelfCode: '',
    kind: 'item',
    title: '',
    description: '',
    artworkUrl: '',
    sortOrder: 10,
    visibility: 'tenant',
    // An empty role list is the default and keeps the shelf open to every role.
    allowedRoleCodes: [],
    members: [],
  };
}

function draftFromRecord(record: FeaturedShelfAdminRecord): ShelfDraft {
  return {
    shelfCode: record.shelfCode,
    kind: record.kind,
    title: record.title,
    description: record.description ?? '',
    artworkUrl: record.artworkUrl ?? '',
    sortOrder: record.sortOrder,
    visibility: record.visibility,
    allowedRoleCodes: record.allowedRoleCodes,
    members: record.items.map((item, index) => ({
      itemKey: item.itemKey,
      sortOrder: item.sortOrder || (index + 1) * 10,
      installWithCollection: item.installWithCollection,
      displayName: item.displayName ?? '',
      displayDescription: item.displayDescription ?? '',
    })),
  };
}

/** Rewrites the member order so the persisted `sortOrder` always matches the list. */
function renumber(members: MemberDraft[]): MemberDraft[] {
  return members.map((member, index) => ({ ...member, sortOrder: (index + 1) * 10 }));
}

function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className={LABEL_CLASS}>
      <span className={LABEL_TEXT_CLASS}>{label}</span>
      {children}
      {hint ? <span className="text-xs text-zinc-500">{hint}</span> : null}
    </label>
  );
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/**
 * Featured curation for the Skill catalog.
 *
 * One page manages both presentations of a shelf: a single-item placement holds
 * exactly one Skill package, and a collection holds one or more in an explicit
 * order. The server enforces the same rule, so the form's checks are an early
 * answer rather than the final contract.
 *
 * The page carries no title header: its tab already names the section. Its one
 * primary action belongs to the tab strip of whichever surface composes it, so
 * it is published through the `actions` slot; an owner that moves the button
 * out of this subtree asks to open the create drawer through `createRequest`,
 * and the empty state keeps its own create button so the action stays reachable
 * without any owner at all.
 */
export function SkillsFeaturedPage({
  embedded = false,
  actions,
  createRequest = 0,
  onCreateRequestHandled,
}: {
  embedded?: boolean;
  actions?: ReactNode;
  /**
   * Incrementing counter; every change opens the create drawer once.
   *
   * The trigger may live outside this page (the Skills management tab strip
   * renders it), so the request is a value the owner controls rather than a
   * callback the page could call outwards.
   */
  createRequest?: number;
  /** Acknowledges a handled request so the owner can reset its counter. */
  onCreateRequestHandled?: () => void;
} = {}) {
  const copy = useSkillsAdminCopy();
  const clients = useSkillsClients();
  const [shelves, setShelves] = useState<FeaturedShelfAdminRecord[]>([]);
  const [packages, setPackages] = useState<{ packageKey: string; displayName: string }[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [editingCode, setEditingCode] = useState<string | null>(null);
  const [draft, setDraft] = useState<ShelfDraft>(emptyDraft);
  const [memberPickerOpen, setMemberPickerOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<FeaturedShelfAdminRecord | null>(null);
  const [deleting, setDeleting] = useState(false);

  const packageOptions = useMemo(
    () =>
      packages.map((item) => ({
        value: item.packageKey,
        label: item.displayName,
        description: item.packageKey,
      })),
    [packages],
  );

  async function reload() {
    const [shelfPage, packagePage] = await Promise.all([
      listFeaturedShelves(clients, { pageSize: 200 }),
      // Member candidates are the catalog's Skill packages; the shelf stores
      // their `packageKey`, never a foreign id.
      listManagedSkillPackages(clients, { pageSize: 200 }),
    ]);
    setShelves(shelfPage.items);
    setPackages(
      packagePage.items.map((item) => ({
        packageKey: item.packageKey,
        displayName: item.displayName,
      })),
    );
  }

  useEffect(() => {
    reload().catch((cause: unknown) => setError(errorMessage(cause)));
  }, [clients]);

  function openCreate() {
    setError(null);
    setNotice(null);
    setEditingCode(null);
    setDraft(emptyDraft());
    setDrawerOpen(true);
  }

  function openEdit(record: FeaturedShelfAdminRecord) {
    setError(null);
    setNotice(null);
    setEditingCode(record.shelfCode);
    setDraft(draftFromRecord(record));
    setDrawerOpen(true);
  }

  // An owner-held request opens the create drawer, then the owner resets its
  // counter so the same token never reopens a drawer the operator closed.
  useEffect(() => {
    if (createRequest <= 0) return;
    setError(null);
    setNotice(null);
    setEditingCode(null);
    setDraft(emptyDraft());
    setDrawerOpen(true);
    onCreateRequestHandled?.();
    // `emptyDraft` is a module constant factory with no props; the request
    // token and the acknowledgement are the only inputs.
  }, [createRequest, onCreateRequestHandled]);

  function closeDrawer() {
    if (saving) return;
    setDrawerOpen(false);
    setMemberPickerOpen(false);
    setError(null);
  }

  function changeKind(kind: FeaturedKind) {
    setDraft((current) => ({
      ...current,
      kind,
      // A single-item shelf holds exactly one member; keep the first rather than
      // letting an over-long collection reach the server.
      members: kind === 'item' ? current.members.slice(0, 1) : current.members,
    }));
  }

  function applyMembers(selectedKeys: string[]) {
    setDraft((current) => {
      const existing = new Map(current.members.map((member) => [member.itemKey, member]));
      const members = selectedKeys.map(
        (itemKey, index) =>
          existing.get(itemKey) ?? {
            itemKey,
            sortOrder: (index + 1) * 10,
            installWithCollection: true,
            displayName: '',
            displayDescription: '',
          },
      );
      return {
        ...current,
        members: renumber(current.kind === 'item' ? members.slice(0, 1) : members),
      };
    });
  }

  function moveMember(index: number, direction: -1 | 1) {
    setDraft((current) => {
      const target = index + direction;
      if (target < 0 || target >= current.members.length) return current;
      const members = [...current.members];
      const [moved] = members.splice(index, 1);
      members.splice(target, 0, moved);
      return { ...current, members: renumber(members) };
    });
  }

  function updateMember(index: number, patch: Partial<MemberDraft>) {
    setDraft((current) => ({
      ...current,
      members: current.members.map((member, position) =>
        position === index ? { ...member, ...patch } : member,
      ),
    }));
  }

  function removeMember(index: number) {
    setDraft((current) => ({
      ...current,
      members: renumber(current.members.filter((_, position) => position !== index)),
    }));
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setNotice(null);
    const title = draft.title.trim();
    if (title.length === 0) {
      setError(copy.featured.errors.needTitle);
      return;
    }
    const shelfCode = (editingCode ?? draft.shelfCode).trim();
    if (shelfCode.length === 0) {
      setError(copy.featured.errors.needShelfCode);
      return;
    }
    if (draft.kind === 'item' && draft.members.length !== 1) {
      setError(copy.featured.errors.itemNeedsOneMember);
      return;
    }
    if (draft.kind === 'collection' && draft.members.length === 0) {
      setError(copy.featured.errors.collectionNeedsMember);
      return;
    }
    const members: FeaturedShelfMemberCommand[] = draft.members.map((member) => ({
      itemKey: member.itemKey,
      sortOrder: member.sortOrder,
      installWithCollection: member.installWithCollection,
      ...(member.displayName.trim().length > 0
        ? { displayName: member.displayName.trim() }
        : {}),
      ...(member.displayDescription.trim().length > 0
        ? { displayDescription: member.displayDescription.trim() }
        : {}),
    }));
    const command: UpsertFeaturedShelfCommand = {
      kind: draft.kind,
      title,
      description: draft.description.trim().length > 0 ? draft.description.trim() : null,
      artworkUrl: draft.artworkUrl.trim().length > 0 ? draft.artworkUrl.trim() : null,
      sortOrder: draft.sortOrder,
      visibility: draft.visibility,
      allowedRoleCodes: draft.allowedRoleCodes,
      members,
    };
    setSaving(true);
    try {
      await upsertFeaturedShelf(clients, shelfCode, command);
      setDrawerOpen(false);
      setNotice(copy.featured.notices.saved);
      await reload();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setDeleting(true);
    setError(null);
    try {
      await deleteFeaturedShelf(clients, deleteTarget.shelfCode);
      setDeleteTarget(null);
      setNotice(copy.featured.notices.deleted);
      await reload();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setDeleting(false);
    }
  }

  const selectedChips = draft.members.map((member) => ({
    key: member.itemKey,
    label: member.itemKey,
  }));

  const content = (
    <>
      {actions ? <div className="admin-page-toolbar">{actions}</div> : null}

      {error && !drawerOpen ? (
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
        <div className="table-frame">
          {shelves.length === 0 ? (
            <div className="admin-list-state">
              <p>{copy.featured.empty}</p>
              <button
                type="button"
                className="admin-button admin-button--primary"
                onClick={openCreate}
              >
                {copy.featured.create}
              </button>
            </div>
          ) : (
            <table className="admin-list-table">
              <thead>
                <tr>
                  <th>{copy.featured.table.title}</th>
                  <th>{copy.featured.table.kind}</th>
                  <th>{copy.featured.table.members}</th>
                  <th>{copy.featured.table.sort}</th>
                  <th>{copy.featured.table.visibility}</th>
                  <th>{copy.featured.table.roles}</th>
                  <th>{copy.featured.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {shelves.map((record) => (
                  <tr key={record.id} className="align-top">
                    <td>
                      <div className="font-medium">{record.title}</div>
                      <code className="font-mono text-xs text-zinc-500">{record.shelfCode}</code>
                    </td>
                    <td>
                      <span className="admin-badge admin-badge--info">
                        {copy.featured.kind[record.kind]}
                      </span>
                    </td>
                    <td>{record.items.length}</td>
                    <td>{record.sortOrder}</td>
                    <td>
                      <span className="admin-badge admin-badge--info">
                        {copy.admin.visibility.options[record.visibility]}
                      </span>
                    </td>
                    <td>
                      {record.allowedRoleCodes.length === 0
                        ? copy.featured.table.allRoles
                        : record.allowedRoleCodes.join(', ')}
                    </td>
                    <td>
                      <div className="flex gap-2">
                        <button
                          type="button"
                          className="admin-button admin-button--secondary"
                          onClick={() => openEdit(record)}
                        >
                          {copy.featured.table.edit}
                        </button>
                        <button
                          type="button"
                          className="admin-button admin-button--danger"
                          onClick={() => setDeleteTarget(record)}
                        >
                          {copy.featured.table.delete}
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>

      <SurfaceDrawer
        open={drawerOpen}
        title={
          editingCode
            ? copy.featured.editDrawer.title(editingCode)
            : copy.featured.createDrawer.title
        }
        description={copy.featured.createDrawer.description}
        onClose={closeDrawer}
        footer={
          <div className="flex items-center justify-end gap-2">
            <button
              type="button"
              className={SECONDARY_BUTTON_CLASS}
              onClick={closeDrawer}
              disabled={saving}
            >
              {copy.featured.createDrawer.cancel}
            </button>
            <button
              type="submit"
              form="skills-featured-form"
              className={PRIMARY_BUTTON_CLASS}
              disabled={saving}
            >
              {editingCode
                ? saving
                  ? copy.featured.editDrawer.saving
                  : copy.featured.editDrawer.save
                : saving
                  ? copy.featured.createDrawer.submitting
                  : copy.featured.createDrawer.submit}
            </button>
          </div>
        }
      >
        <form id="skills-featured-form" onSubmit={onSubmit} className="grid gap-4">
          {error ? (
            <div role="alert" className={ALERT_CLASS}>
              {error}
            </div>
          ) : null}
          <Field label={copy.featured.createDrawer.shelfCode} hint={copy.featured.createDrawer.shelfCodeHint}>
            <input
              className={INPUT_CLASS}
              value={draft.shelfCode}
              onChange={(event) => setDraft({ ...draft, shelfCode: event.target.value })}
              placeholder={copy.featured.createDrawer.shelfCodePlaceholder}
              disabled={saving || editingCode !== null}
              required
            />
          </Field>
          <Field label={copy.featured.createDrawer.kind}>
            <select
              className={INPUT_CLASS}
              value={draft.kind}
              onChange={(event) => changeKind(event.target.value as FeaturedKind)}
              disabled={saving}
            >
              {KIND_OPTIONS.map((kind) => (
                <option key={kind} value={kind}>
                  {copy.featured.kind[kind]}
                </option>
              ))}
            </select>
          </Field>
          <Field label={copy.featured.createDrawer.titleLabel}>
            <input
              className={INPUT_CLASS}
              value={draft.title}
              onChange={(event) => setDraft({ ...draft, title: event.target.value })}
              placeholder={copy.featured.createDrawer.titlePlaceholder}
              disabled={saving}
              required
            />
          </Field>
          <Field label={copy.featured.createDrawer.descriptionLabel}>
            <textarea
              className={`${INPUT_CLASS} min-h-20`}
              value={draft.description}
              onChange={(event) => setDraft({ ...draft, description: event.target.value })}
              placeholder={copy.featured.createDrawer.descriptionPlaceholder}
              disabled={saving}
              rows={3}
            />
          </Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label={copy.featured.createDrawer.artworkUrl}>
              <input
                className={INPUT_CLASS}
                value={draft.artworkUrl}
                onChange={(event) => setDraft({ ...draft, artworkUrl: event.target.value })}
                placeholder={copy.featured.createDrawer.artworkUrlPlaceholder}
                disabled={saving}
              />
            </Field>
            <Field label={copy.featured.createDrawer.sortOrder} hint={copy.featured.createDrawer.sortOrderHint}>
              <input
                type="number"
                className={INPUT_CLASS}
                value={draft.sortOrder}
                onChange={(event) =>
                  setDraft({ ...draft, sortOrder: Number(event.target.value) || 0 })
                }
                disabled={saving}
              />
            </Field>
          </div>
          <Field label={copy.admin.visibility.label} hint={copy.admin.visibility.hint}>
            <select
              className={INPUT_CLASS}
              value={draft.visibility}
              onChange={(event) =>
                setDraft({ ...draft, visibility: event.target.value as FeaturedVisibility })
              }
              disabled={saving}
            >
              {VISIBILITY_OPTIONS.map((visibility) => (
                <option key={visibility} value={visibility}>
                  {copy.admin.visibility.options[visibility]}
                </option>
              ))}
            </select>
          </Field>
          <RoleMultiSelect
            value={draft.allowedRoleCodes}
            onChange={(allowedRoleCodes) => setDraft({ ...draft, allowedRoleCodes })}
            disabled={saving}
          />

          <div className="grid gap-2">
            <SelectionField
              label={copy.featured.createDrawer.members}
              placeholder={copy.featured.createDrawer.memberEmpty}
              selected={selectedChips}
              onOpen={() => setMemberPickerOpen(true)}
              disabled={saving}
              expanded={memberPickerOpen}
              tone="blue"
            />
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                className={SECONDARY_BUTTON_CLASS}
                onClick={() => setMemberPickerOpen(true)}
                disabled={saving}
              >
                {draft.members.length === 0
                  ? copy.featured.createDrawer.addMember
                  : copy.featured.createDrawer.changeMembers}
              </button>
            </div>
            {draft.members.length === 0 ? (
              <p className="text-xs text-zinc-500">{copy.featured.createDrawer.memberEmpty}</p>
            ) : (
              <div className="grid gap-3">
                {draft.members.map((member, index) => (
                  <div
                    key={member.itemKey}
                    className="grid gap-2 rounded-md border border-zinc-700/70 bg-zinc-800/40 p-3"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <code className="font-mono text-xs text-zinc-300">{member.itemKey}</code>
                      <div className="flex flex-wrap gap-1.5">
                        <button
                          type="button"
                          className={SECONDARY_BUTTON_CLASS}
                          onClick={() => moveMember(index, -1)}
                          disabled={saving || index === 0}
                          aria-label={copy.featured.createDrawer.moveUp}
                          title={copy.featured.createDrawer.moveUp}
                        >
                          ↑
                        </button>
                        <button
                          type="button"
                          className={SECONDARY_BUTTON_CLASS}
                          onClick={() => moveMember(index, 1)}
                          disabled={saving || index === draft.members.length - 1}
                          aria-label={copy.featured.createDrawer.moveDown}
                          title={copy.featured.createDrawer.moveDown}
                        >
                          ↓
                        </button>
                        <button
                          type="button"
                          className={DANGER_BUTTON_CLASS}
                          onClick={() => removeMember(index)}
                          disabled={saving}
                          aria-label={copy.featured.createDrawer.removeMember}
                          title={copy.featured.createDrawer.removeMember}
                        >
                          ×
                        </button>
                      </div>
                    </div>
                    <div className="grid gap-2 sm:grid-cols-2">
                      <input
                        className={INPUT_CLASS}
                        value={member.displayName}
                        onChange={(event) =>
                          updateMember(index, { displayName: event.target.value })
                        }
                        placeholder={copy.featured.createDrawer.overrideNamePlaceholder}
                        aria-label={copy.featured.createDrawer.overrideName}
                        disabled={saving}
                      />
                      <input
                        className={INPUT_CLASS}
                        value={member.displayDescription}
                        onChange={(event) =>
                          updateMember(index, { displayDescription: event.target.value })
                        }
                        placeholder={copy.featured.createDrawer.overrideDescriptionPlaceholder}
                        aria-label={copy.featured.createDrawer.overrideDescription}
                        disabled={saving}
                      />
                    </div>
                    <label className="flex items-center gap-2 text-xs text-zinc-400">
                      <input
                        type="checkbox"
                        checked={member.installWithCollection}
                        onChange={(event) =>
                          updateMember(index, { installWithCollection: event.target.checked })
                        }
                        disabled={saving}
                      />
                      <span>{copy.featured.createDrawer.installWithCollection}</span>
                    </label>
                  </div>
                ))}
              </div>
            )}
          </div>
        </form>
      </SurfaceDrawer>

      <SelectionModal
        open={memberPickerOpen}
        title={copy.featured.createDrawer.memberPickerTitle}
        description={copy.featured.createDrawer.memberPickerDescription}
        options={packageOptions}
        value={draft.members.map((member) => member.itemKey)}
        onConfirm={(next) => {
          setMemberPickerOpen(false);
          applyMembers(next);
        }}
        onCancel={() => setMemberPickerOpen(false)}
        searchPlaceholder={copy.selection.searchPlaceholder}
        noMatchLabel={copy.selection.noMatch}
        selectedCountLabel={copy.selection.selectedCount}
        cancelLabel={copy.selection.cancel}
        confirmLabel={copy.selection.confirm}
        clearLabel={copy.selection.clear}
        closeLabel={copy.overlay.close}
      />

      <ConfirmModal
        open={deleteTarget != null}
        title={copy.featured.deleteConfirm.title}
        description={copy.featured.deleteConfirm.description(deleteTarget?.title ?? '')}
        confirmLabel={copy.featured.deleteConfirm.confirm}
        cancelLabel={copy.featured.deleteConfirm.cancel}
        busy={deleting}
        onCancel={() => setDeleteTarget(null)}
        onConfirm={() => {
          void confirmDelete();
        }}
      />
    </>
  );
  if (embedded) return content;
  return <section className="embedded-fill-page">{content}</section>;
}
