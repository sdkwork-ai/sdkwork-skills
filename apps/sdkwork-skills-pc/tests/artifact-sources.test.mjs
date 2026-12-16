/**
 * The package-create artifact source ordering.
 *
 * The component keeps one source per tab; this ordering decides which source is
 * the initial artifact and in which order the remaining artifacts are attached.
 * The module is TypeScript with no runtime imports, so Node can load it
 * directly through its built-in type stripping.
 */
import test from 'node:test';
import assert from 'node:assert/strict';
import { orderArtifactSources } from '../packages/sdkwork-skills-pc-admin/src/components/artifactSourceOrder.ts';

test('orders ZIP-backed sources before Git and a Drive directory', () => {
  const ordered = orderArtifactSources([
    { kind: 'drive_directory', driveUri: 'drive://spaces/s/nodes/folder' },
    { kind: 'git', repositoryUrl: 'https://example.test/skills.git', repositoryPath: 'skills/a' },
    { kind: 'drive_file', driveUri: 'drive://spaces/s/nodes/zip', checksumSha256: 'a'.repeat(64) },
  ]);
  assert.deepEqual(ordered.map((source) => source.kind), ['drive_file', 'git', 'drive_directory']);
});

test('keeps only the supported source kinds and preserves one per kind', () => {
  const ordered = orderArtifactSources([
    { kind: 'drive_directory', driveUri: 'drive://spaces/s/nodes/folder' },
    { kind: 'unknown', value: 1 },
  ]);
  assert.deepEqual(ordered.map((source) => source.kind), ['drive_directory']);
});
