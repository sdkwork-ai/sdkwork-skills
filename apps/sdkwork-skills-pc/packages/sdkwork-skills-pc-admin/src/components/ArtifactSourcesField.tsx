import { useRef, useState } from 'react';

import { trim } from '@sdkwork/utils';
import type {
  SkillArtifactDriveDirectorySource,
  SkillArtifactDriveFileSource,
  SkillArtifactGitSource,
  SkillArtifactSource,
  SkillsClients,
} from '@sdkwork/skills-pc-core';

import { useSkillsAdminCopy } from '../copy/skillsAdminCopy';
import { uploadSkillPackageArchive } from '../services/skillPackageUploadService';
import {
  DriveFolderPicker,
  type DriveFolderSelection,
} from './DriveFolderPicker';
import { orderArtifactSources } from './artifactSourceOrder';

type SourceKind = SkillArtifactSource['kind'];
type MultipleSourceKind = 'drive_file' | 'git' | 'drive_directory';

interface GitDraft {
  repositoryUrl: string;
  repositoryPath: string;
  gitRef: string;
}

const TAB_ORDER: readonly MultipleSourceKind[] = ['drive_file', 'git', 'drive_directory'];
const SECONDARY_BUTTON_CLASS =
  'rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-700/60 disabled:opacity-60';
const FIELD_CLASS =
  'w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60';

function isValidGitRepositoryUrl(value: string): boolean {
  return /^https:\/\/[A-Za-z0-9][A-Za-z0-9.-]*(?::[0-9]{1,5})?\/[^\s]+$/.test(value);
}

function normalizeRepositoryPath(value: string): string {
  const trimmed = trim(value).replace(/\/+$/, '');
  if (trimmed === '' || trimmed === '.') return trimmed;
  return trimmed.replace(/^\.\/+/, '');
}

function isValidRepositoryPath(value: string): boolean {
  if (value === '.') return true;
  if (value === '' || value.startsWith('/') || value.includes('\\')) return false;
  return value.split('/').every((segment) => segment !== '' && segment !== '.' && segment !== '..');
}

function isValidGitRef(value: string): boolean {
  if (value === '') return true;
  return (
    /^[A-Za-z0-9._/-]+$/.test(value) &&
    value !== '@' &&
    !value.includes('..') &&
    !value.startsWith('/') &&
    !value.endsWith('/') &&
    !value.includes('//')
  );
}

function gitSourceFromDraft(draft: GitDraft): SkillArtifactGitSource | null {
  const repositoryUrl = trim(draft.repositoryUrl);
  const repositoryPath = normalizeRepositoryPath(draft.repositoryPath);
  const gitRef = trim(draft.gitRef);
  if (!isValidGitRepositoryUrl(repositoryUrl)) return null;
  if (!isValidRepositoryPath(repositoryPath)) return null;
  if (!isValidGitRef(gitRef)) return null;
  return {
    kind: 'git',
    repositoryUrl,
    repositoryPath,
    ...(gitRef ? { gitRef } : {}),
  };
}

function initialGitDraft(value: SkillArtifactSource | null | undefined): GitDraft {
  if (value?.kind !== 'git') {
    return { repositoryUrl: '', repositoryPath: '', gitRef: '' };
  }
  return {
    repositoryUrl: value.repositoryUrl,
    repositoryPath: value.repositoryPath,
    gitRef: value.gitRef ?? '',
  };
}

function kindLabel(
  kind: MultipleSourceKind,
  copy: ReturnType<typeof useSkillsAdminCopy>,
): string {
  if (kind === 'drive_file') return copy.artifactSource.mode.driveFile;
  if (kind === 'git') return copy.artifactSource.mode.git;
  return copy.artifactSource.mode.driveDirectory;
}

export interface ArtifactSourcesFieldProps {
  driveClient: SkillsClients['drive'];
  /** Committed sources; any number of the three supported kinds. */
  value: readonly SkillArtifactSource[];
  onChange: (sources: SkillArtifactSource[]) => void;
  disabled?: boolean;
}

/**
 * Multi-source artifact editor for one skill package.
 *
 * The three source kinds live behind tabs: ZIP archive (uploaded through
 * sdkwork-drive), Git repository path, and an existing sdkwork-drive
 * directory. Every completed tab contributes one artifact, so a package may
 * carry several sources at once. Switching tabs never discards another tab's
 * draft, which keeps the sources non-mutually-exclusive.
 */
export function ArtifactSourcesField({
  driveClient,
  value,
  onChange,
  disabled = false,
}: ArtifactSourcesFieldProps) {
  const copy = useSkillsAdminCopy();
  const fileInputRef = useRef<HTMLInputElement>(null);
  const initialFile = value.find((source): source is SkillArtifactDriveFileSource =>
    source.kind === 'drive_file') ?? null;
  const initialDirectory = value.find((source): source is SkillArtifactDriveDirectorySource =>
    source.kind === 'drive_directory') ?? null;
  const initialGit = value.find((source): source is SkillArtifactGitSource =>
    source.kind === 'git');
  const [activeTab, setActiveTab] = useState<MultipleSourceKind>(
    initialGit ? 'git' : initialDirectory ? 'drive_directory' : 'drive_file',
  );
  const [fileSource, setFileSource] = useState<SkillArtifactDriveFileSource | null>(initialFile);
  const [fileName, setFileName] = useState<string | null>(
    initialFile?.driveUri ? copy.artifactSource.included : null,
  );
  const [directorySource, setDirectorySource] =
    useState<SkillArtifactDriveDirectorySource | null>(initialDirectory);
  const [directoryPath, setDirectoryPath] = useState<string | null>(
    initialDirectory?.driveUri ?? null,
  );
  const [gitDraft, setGitDraft] = useState<GitDraft>(() => initialGitDraft(initialGit));
  const [pickerOpen, setPickerOpen] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function emitAll(overrides: {
    file?: SkillArtifactDriveFileSource | null;
    directory?: SkillArtifactDriveDirectorySource | null;
    git?: GitDraft;
  } = {}): void {
    const file = 'file' in overrides ? overrides.file : fileSource;
    const directory = 'directory' in overrides ? overrides.directory : directorySource;
    const git = gitSourceFromDraft(overrides.git ?? gitDraft);
    const next: SkillArtifactSource[] = [];
    if (file) next.push(file);
    if (git) next.push(git);
    if (directory) next.push(directory);
    onChange(orderArtifactSources(next));
  }

  async function uploadArchive() {
    const file = fileInputRef.current?.files?.[0];
    if (!file) {
      setError(copy.artifactSource.driveFile.missingFile);
      return;
    }
    setUploading(true);
    setError(null);
    const previousSource = fileSource;
    onChange(value.filter((source) => source.kind !== 'drive_file'));
    try {
      const artifact = await uploadSkillPackageArchive(driveClient, file);
      const next: SkillArtifactDriveFileSource = {
        kind: 'drive_file',
        driveUri: artifact.artifactRef,
        checksumSha256: artifact.checksumSha256,
        sizeBytes: artifact.sizeBytes,
      };
      setFileSource(next);
      setFileName(file.name);
      emitAll({ file: next });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setFileSource(previousSource);
      emitAll({ file: previousSource });
    } finally {
      setUploading(false);
    }
  }

  function selectDirectory(selection: DriveFolderSelection) {
    const next: SkillArtifactDriveDirectorySource = {
      kind: 'drive_directory',
      driveUri: selection.driveUri,
    };
    setDirectorySource(next);
    setDirectoryPath(selection.path);
    setPickerOpen(false);
    setError(null);
    emitAll({ directory: next });
  }

  function updateGitDraft(patch: Partial<GitDraft>) {
    const next = { ...gitDraft, ...patch };
    setGitDraft(next);
    emitAll({ git: next });
  }

  function removeSource(kind: MultipleSourceKind) {
    setError(null);
    if (kind === 'drive_file') {
      setFileSource(null);
      setFileName(null);
      if (fileInputRef.current) fileInputRef.current.value = '';
      emitAll({ file: null });
      return;
    }
    if (kind === 'drive_directory') {
      setDirectorySource(null);
      setDirectoryPath(null);
      emitAll({ directory: null });
      return;
    }
    const cleared: GitDraft = { repositoryUrl: '', repositoryPath: '', gitRef: '' };
    setGitDraft(cleared);
    emitAll({ git: cleared });
  }

  const repositoryUrl = trim(gitDraft.repositoryUrl);
  const repositoryPath = normalizeRepositoryPath(gitDraft.repositoryPath);
  const gitUrlInvalid = repositoryUrl !== '' && !isValidGitRepositoryUrl(repositoryUrl);
  const gitPathInvalid = repositoryPath !== '' && !isValidRepositoryPath(repositoryPath);
  const gitRefInvalid = trim(gitDraft.gitRef) !== '' && !isValidGitRef(trim(gitDraft.gitRef));
  const busy = disabled || uploading;
  const included: Record<MultipleSourceKind, boolean> = {
    drive_file: fileSource !== null,
    git: gitSourceFromDraft(gitDraft) !== null,
    drive_directory: directorySource !== null,
  };
  const includedCount = TAB_ORDER.filter((kind) => included[kind]).length;

  return (
    <>
      <fieldset className="grid gap-3 rounded-lg border border-zinc-700 bg-zinc-800/40 p-3">
        <legend className="px-1 text-xs font-medium uppercase tracking-wide text-zinc-400">
          {copy.artifactSource.legend}
        </legend>
        <p className="text-xs text-zinc-500">{copy.artifactSource.multipleHint}</p>

        <div
          className="flex flex-wrap gap-1 rounded-md border border-zinc-700 bg-zinc-900/50 p-1"
          role="tablist"
          aria-label={copy.artifactSource.tabsLabel}
        >
          {TAB_ORDER.map((kind) => (
            <button
              key={kind}
              type="button"
              role="tab"
              id={`artifact-source-tab-${kind}`}
              aria-selected={activeTab === kind}
              aria-controls={`artifact-source-panel-${kind}`}
              className={`flex items-center gap-2 rounded px-3 py-1.5 text-sm font-medium transition-colors ${
                activeTab === kind
                  ? 'bg-blue-600 text-white'
                  : 'text-zinc-300 hover:bg-zinc-700/60'
              } focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-blue-500 disabled:opacity-60`}
              onClick={() => {
                setActiveTab(kind);
                setError(null);
              }}
              disabled={busy}
            >
              <span>{kindLabel(kind, copy)}</span>
              <span
                className={`rounded-full px-1.5 py-0.5 text-[10px] font-semibold leading-none ${
                  included[kind]
                    ? activeTab === kind
                      ? 'bg-white/25 text-white'
                      : 'bg-emerald-500/20 text-emerald-300'
                    : 'bg-zinc-700/70 text-zinc-400'
                }`}
              >
                {included[kind] ? copy.artifactSource.tabIncluded : copy.artifactSource.tabPending}
              </span>
            </button>
          ))}
        </div>

        {error ? (
          <p role="alert" className="text-sm text-red-400">
            {error}
          </p>
        ) : null}

        <div
          id="artifact-source-panel-drive_file"
          role="tabpanel"
          aria-labelledby="artifact-source-tab-drive_file"
          hidden={activeTab !== 'drive_file'}
          className="grid gap-2"
        >
          <input
            ref={fileInputRef}
            type="file"
            accept=".zip,.tar,.gz,.tgz,.skillpkg,application/zip"
            className="block w-full text-sm text-zinc-300 file:mr-3 file:rounded-md file:border-0 file:bg-zinc-700 file:px-3 file:py-1.5 file:text-sm file:text-zinc-200 hover:file:bg-zinc-600"
            disabled={busy}
            aria-label={copy.artifactSource.driveFile.archive}
          />
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              className={SECONDARY_BUTTON_CLASS}
              onClick={uploadArchive}
              disabled={busy}
            >
              {uploading
                ? copy.artifactSource.driveFile.uploading
                : copy.artifactSource.driveFile.upload}
            </button>
            {fileName ? (
              <span className="text-xs text-emerald-400">
                {fileName === copy.artifactSource.included
                  ? copy.artifactSource.included
                  : copy.artifactSource.driveFile.uploaded(fileName)}
              </span>
            ) : null}
          </div>
          <p className="text-xs text-zinc-500">{copy.artifactSource.driveFile.chooseHint}</p>
          {fileSource ? (
            <p className="break-all font-mono text-xs text-zinc-400">{fileSource.driveUri}</p>
          ) : null}
        </div>

        <div
          id="artifact-source-panel-git"
          role="tabpanel"
          aria-labelledby="artifact-source-tab-git"
          hidden={activeTab !== 'git'}
          className="grid gap-3"
        >
          <label className="grid gap-1.5 text-sm">
            <span className="text-xs font-medium text-zinc-400">
              {copy.artifactSource.git.repositoryUrl}
            </span>
            <input
              className={FIELD_CLASS}
              value={gitDraft.repositoryUrl}
              onChange={(event) => updateGitDraft({ repositoryUrl: event.target.value })}
              placeholder={copy.artifactSource.git.repositoryUrlPlaceholder}
              required={included.drive_file || included.drive_directory ? false : true}
              disabled={busy}
              aria-invalid={gitUrlInvalid}
            />
            {gitUrlInvalid ? (
              <span className="text-xs text-amber-400">
                {copy.artifactSource.git.invalidUrl}
              </span>
            ) : null}
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className="text-xs font-medium text-zinc-400">
              {copy.artifactSource.git.repositoryPath}
            </span>
            <input
              className={FIELD_CLASS}
              value={gitDraft.repositoryPath}
              onChange={(event) => updateGitDraft({ repositoryPath: event.target.value })}
              placeholder={copy.artifactSource.git.repositoryPathPlaceholder}
              disabled={busy}
              aria-invalid={gitPathInvalid}
            />
            {gitPathInvalid ? (
              <span className="text-xs text-amber-400">
                {copy.artifactSource.git.invalidPath}
              </span>
            ) : null}
          </label>
          <label className="grid gap-1.5 text-sm">
            <span className="text-xs font-medium text-zinc-400">
              {copy.artifactSource.git.gitRef}
            </span>
            <input
              className={FIELD_CLASS}
              value={gitDraft.gitRef}
              onChange={(event) => updateGitDraft({ gitRef: event.target.value })}
              placeholder={copy.artifactSource.git.gitRefPlaceholder}
              disabled={busy}
              aria-invalid={gitRefInvalid}
            />
            {gitRefInvalid ? (
              <span className="text-xs text-amber-400">
                {copy.artifactSource.git.invalidRef}
              </span>
            ) : null}
          </label>
          <p className="text-xs text-zinc-500">{copy.artifactSource.git.hint}</p>
        </div>

        <div
          id="artifact-source-panel-drive_directory"
          role="tabpanel"
          aria-labelledby="artifact-source-tab-drive_directory"
          hidden={activeTab !== 'drive_directory'}
          className="grid gap-2"
        >
          <button
            type="button"
            className="flex w-full items-center justify-between gap-3 rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-left text-sm text-zinc-100 hover:border-zinc-600 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60"
            onClick={() => setPickerOpen(true)}
            disabled={busy}
            aria-haspopup="dialog"
          >
            <span className="min-w-0 truncate">
              {directoryPath ?? copy.artifactSource.driveDirectory.placeholder}
            </span>
            <span aria-hidden="true" className="shrink-0 text-zinc-500">
              ▸
            </span>
          </button>
          {directorySource ? (
            <>
              <p className="text-xs text-emerald-400">
                {copy.artifactSource.driveDirectory.selected(directoryPath ?? '')}
              </p>
              <p className="break-all font-mono text-xs text-zinc-400">
                {directorySource.driveUri}
              </p>
            </>
          ) : null}
        </div>

        <div className="grid gap-2 rounded-lg border border-zinc-700/80 bg-zinc-900/40 p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-xs font-medium text-zinc-300">
              {copy.artifactSource.summaryTitle}
            </span>
            <span className="text-xs text-zinc-400" data-artifact-source-count={includedCount}>
              {copy.artifactSource.summaryCount(includedCount)}
            </span>
          </div>
          {includedCount === 0 ? (
            <p className="text-xs text-zinc-500">{copy.artifactSource.emptySummary}</p>
          ) : (
            <ul className="flex flex-wrap gap-2">
              {TAB_ORDER.filter((kind) => included[kind]).map((kind) => (
                <li
                  key={kind}
                  className="flex items-center gap-2 rounded-md border border-zinc-700 bg-zinc-800/80 px-2 py-1 text-xs text-zinc-200"
                >
                  <span>{kindLabel(kind, copy)}</span>
                  <button
                    type="button"
                    className="rounded px-1 text-zinc-400 hover:bg-zinc-700/70 hover:text-zinc-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-blue-500 disabled:opacity-60"
                    aria-label={copy.artifactSource.removeSource(kindLabel(kind, copy))}
                    onClick={() => removeSource(kind)}
                    disabled={busy}
                  >
                    ×
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </fieldset>

      <DriveFolderPicker
        open={pickerOpen}
        driveClient={driveClient}
        onCancel={() => setPickerOpen(false)}
        onSelect={selectDirectory}
      />
    </>
  );
}

export interface ArtifactSourceFieldProps {
  driveClient: SkillsClients['drive'];
  /** Committed source. `null` means the operator has not supplied a valid source yet. */
  value: SkillArtifactSource | null;
  onChange: (source: SkillArtifactSource | null) => void;
  disabled?: boolean;
}

/**
 * Single-source artifact editor kept for the add-artifact drawer and for
 * consumers that attach exactly one artifact. Its mode buttons are the same
 * three sources the multi-source create flow offers; switching modes emits
 * only the selected mode's completed source.
 */
export function ArtifactSourceField({
  driveClient,
  value,
  onChange,
  disabled = false,
}: ArtifactSourceFieldProps) {
  const copy = useSkillsAdminCopy();
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [mode, setMode] = useState<SourceKind>(value?.kind ?? 'drive_file');
  const [fileSource, setFileSource] = useState<SkillArtifactDriveFileSource | null>(
    value?.kind === 'drive_file' ? value : null,
  );
  const [fileName, setFileName] = useState<string | null>(null);
  const [directorySource, setDirectorySource] =
    useState<SkillArtifactDriveDirectorySource | null>(
      value?.kind === 'drive_directory' ? value : null,
    );
  const [directoryPath, setDirectoryPath] = useState<string | null>(
    value?.kind === 'drive_directory' ? value.driveUri : null,
  );
  const [gitDraft, setGitDraft] = useState<GitDraft>(() => initialGitDraft(value));
  const [pickerOpen, setPickerOpen] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function sourceForMode(next: SourceKind): SkillArtifactSource | null {
    if (next === 'drive_file') return fileSource;
    if (next === 'drive_directory') return directorySource;
    return gitSourceFromDraft(gitDraft);
  }

  function changeMode(next: SourceKind) {
    setMode(next);
    setError(null);
    onChange(sourceForMode(next));
  }

  async function uploadArchive() {
    const file = fileInputRef.current?.files?.[0];
    if (!file) {
      setError(copy.artifactSource.driveFile.missingFile);
      return;
    }
    setUploading(true);
    setError(null);
    const previousSource = fileSource;
    onChange(null);
    try {
      const artifact = await uploadSkillPackageArchive(driveClient, file);
      const next: SkillArtifactDriveFileSource = {
        kind: 'drive_file',
        driveUri: artifact.artifactRef,
        checksumSha256: artifact.checksumSha256,
        sizeBytes: artifact.sizeBytes,
      };
      setFileSource(next);
      setFileName(file.name);
      if (mode === 'drive_file') onChange(next);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      if (previousSource) onChange(previousSource);
    } finally {
      setUploading(false);
    }
  }

  function selectDirectory(selection: DriveFolderSelection) {
    const next: SkillArtifactDriveDirectorySource = {
      kind: 'drive_directory',
      driveUri: selection.driveUri,
    };
    setDirectorySource(next);
    setDirectoryPath(selection.path);
    setPickerOpen(false);
    setError(null);
    if (mode === 'drive_directory') onChange(next);
  }

  function updateGitDraft(patch: Partial<GitDraft>) {
    const next = { ...gitDraft, ...patch };
    setGitDraft(next);
    if (mode === 'git') onChange(gitSourceFromDraft(next));
  }

  const repositoryUrl = trim(gitDraft.repositoryUrl);
  const repositoryPath = normalizeRepositoryPath(gitDraft.repositoryPath);
  const gitUrlInvalid =
    repositoryUrl !== '' && !isValidGitRepositoryUrl(repositoryUrl);
  const gitPathInvalid =
    repositoryPath !== '' && !isValidRepositoryPath(repositoryPath);
  const gitRefInvalid =
    trim(gitDraft.gitRef) !== '' && !isValidGitRef(trim(gitDraft.gitRef));
  const busy = disabled || uploading;

  return (
    <>
      <fieldset className="grid gap-3 rounded-lg border border-zinc-700 bg-zinc-800/40 p-3">
        <legend className="px-1 text-xs font-medium uppercase tracking-wide text-zinc-400">
          {copy.artifactSource.legend}
        </legend>
        <p className="text-xs text-zinc-500">{copy.artifactSource.hint}</p>

        <div
          className="flex flex-wrap gap-1 rounded-md border border-zinc-700 bg-zinc-800/40 p-1"
          role="group"
          aria-label={copy.artifactSource.legend}
        >
          {(
            [
              ['drive_file', copy.artifactSource.mode.driveFile],
              ['git', copy.artifactSource.mode.git],
              ['drive_directory', copy.artifactSource.mode.driveDirectory],
            ] as const
          ).map(([kind, label]) => (
            <button
              key={kind}
              type="button"
              className={`rounded px-3 py-1.5 text-sm font-medium ${
                mode === kind
                  ? 'bg-blue-600 text-white'
                  : 'text-zinc-300 hover:bg-zinc-700/60'
              } disabled:opacity-60`}
              onClick={() => changeMode(kind)}
              aria-pressed={mode === kind}
              disabled={busy}
            >
              {label}
            </button>
          ))}
        </div>

        {error ? (
          <p role="alert" className="text-sm text-red-400">
            {error}
          </p>
        ) : null}

        {mode === 'drive_file' ? (
          <div className="grid gap-2">
            <input
              ref={fileInputRef}
              type="file"
              accept=".zip,.tar,.gz,.tgz,.skillpkg,application/zip"
              className="block w-full text-sm text-zinc-300 file:mr-3 file:rounded-md file:border-0 file:bg-zinc-700 file:px-3 file:py-1.5 file:text-sm file:text-zinc-200 hover:file:bg-zinc-600"
              disabled={busy}
              aria-label={copy.artifactSource.driveFile.archive}
            />
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className={SECONDARY_BUTTON_CLASS}
                onClick={uploadArchive}
                disabled={busy}
              >
                {uploading
                  ? copy.artifactSource.driveFile.uploading
                  : copy.artifactSource.driveFile.upload}
              </button>
              {fileName ? (
                <span className="text-xs text-emerald-400">
                  {copy.artifactSource.driveFile.uploaded(fileName)}
                </span>
              ) : null}
            </div>
            <p className="text-xs text-zinc-500">{copy.artifactSource.driveFile.chooseHint}</p>
            {fileSource ? (
              <p className="break-all font-mono text-xs text-zinc-400">
                {fileSource.driveUri}
              </p>
            ) : null}
          </div>
        ) : null}

        {mode === 'drive_directory' ? (
          <div className="grid gap-2">
            <button
              type="button"
              className="flex w-full items-center justify-between gap-3 rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-left text-sm text-zinc-100 hover:border-zinc-600 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-60"
              onClick={() => setPickerOpen(true)}
              disabled={busy}
              aria-haspopup="dialog"
            >
              <span className="min-w-0 truncate">
                {directoryPath ?? copy.artifactSource.driveDirectory.placeholder}
              </span>
              <span aria-hidden="true" className="shrink-0 text-zinc-500">
                ▸
              </span>
            </button>
            {directorySource ? (
              <>
                <p className="text-xs text-emerald-400">
                  {copy.artifactSource.driveDirectory.selected(directoryPath ?? '')}
                </p>
                <p className="break-all font-mono text-xs text-zinc-400">
                  {directorySource.driveUri}
                </p>
              </>
            ) : null}
          </div>
        ) : null}

        {mode === 'git' ? (
          <div className="grid gap-3">
            <label className="grid gap-1.5 text-sm">
              <span className="text-xs font-medium text-zinc-400">
                {copy.artifactSource.git.repositoryUrl}
              </span>
              <input
                className={FIELD_CLASS}
                value={gitDraft.repositoryUrl}
                onChange={(event) => updateGitDraft({ repositoryUrl: event.target.value })}
                placeholder={copy.artifactSource.git.repositoryUrlPlaceholder}
                required
                disabled={busy}
                aria-invalid={gitUrlInvalid}
              />
              {gitUrlInvalid ? (
                <span className="text-xs text-amber-400">
                  {copy.artifactSource.git.invalidUrl}
                </span>
              ) : null}
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className="text-xs font-medium text-zinc-400">
                {copy.artifactSource.git.repositoryPath}
              </span>
              <input
                className={FIELD_CLASS}
                value={gitDraft.repositoryPath}
                onChange={(event) => updateGitDraft({ repositoryPath: event.target.value })}
                placeholder={copy.artifactSource.git.repositoryPathPlaceholder}
                required
                disabled={busy}
                aria-invalid={gitPathInvalid}
              />
              {gitPathInvalid ? (
                <span className="text-xs text-amber-400">
                  {copy.artifactSource.git.invalidPath}
                </span>
              ) : null}
            </label>
            <label className="grid gap-1.5 text-sm">
              <span className="text-xs font-medium text-zinc-400">
                {copy.artifactSource.git.gitRef}
              </span>
              <input
                className={FIELD_CLASS}
                value={gitDraft.gitRef}
                onChange={(event) => updateGitDraft({ gitRef: event.target.value })}
                placeholder={copy.artifactSource.git.gitRefPlaceholder}
                disabled={busy}
                aria-invalid={gitRefInvalid}
              />
              {gitRefInvalid ? (
                <span className="text-xs text-amber-400">
                  {copy.artifactSource.git.invalidRef}
                </span>
              ) : null}
            </label>
            <p className="text-xs text-zinc-500">{copy.artifactSource.git.hint}</p>
          </div>
        ) : null}
      </fieldset>

      <DriveFolderPicker
        open={pickerOpen}
        driveClient={driveClient}
        onCancel={() => setPickerOpen(false)}
        onSelect={selectDirectory}
      />
    </>
  );
}
