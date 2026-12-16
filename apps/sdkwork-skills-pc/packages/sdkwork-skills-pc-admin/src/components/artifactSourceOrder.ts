/**
 * Order artifact sources for package creation.
 *
 * ZIP-backed sources lead Git, which leads a Drive folder — the same order the
 * installer uses when it tries each published artifact. The first ordered
 * source becomes the package's initial artifact; the rest are attached right
 * after creation.
 */
export interface ArtifactSourceLike {
  readonly kind: string;
}

const SOURCE_ORDER = ['drive_file', 'git', 'drive_directory'] as const;

export function orderArtifactSources<T extends ArtifactSourceLike>(
  sources: readonly T[],
): T[] {
  const ordered: T[] = [];
  for (const kind of SOURCE_ORDER) {
    for (const source of sources) {
      if (source.kind === kind) ordered.push(source);
    }
  }
  return ordered;
}
