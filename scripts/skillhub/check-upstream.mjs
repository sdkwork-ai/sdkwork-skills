#!/usr/bin/env node
/**
 * Detect whether the upstream SkillHub catalog moved, and by how much.
 *
 * One upstream request (`pageSize=1`) yields the published total. Every snapshot
 * this repository took records what it saw in `counts.json`, and the staging
 * directory keeps a `history.json` so a scheduled sync can tell "the market
 * changed" from "nothing to do" without crawling:
 *
 *   unchanged   upstream total equals the last snapshot's, inside the tolerance
 *   drifted     the totals differ beyond the tolerance, or revisions appeared while
 *               the total stayed flat (skills get updated without being added)
 *   crawled     the last snapshot and the live total agree, so there is nothing new
 *
 * The stage-2 mirror owns the same 1,109-page granularity, so a "drifted" answer
 * is the cue to run `update` or a partial `update --pages N`, and the loader
 * records `skills_package.updated_at` for every row it rewrites.
 *
 * @module scripts/skillhub/check-upstream
 */
import { readFile, rename, writeFile } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

/** Allowed difference between the live total and the staged rows. */
export const DEFAULT_TOLERANCE = 400

/**
 * Parse this tool's arguments.
 * @param {string[]} argv - arguments after the script name.
 * @returns {{dir: string, baseUrl: string, tolerance: number, json: boolean, record: boolean}} options.
 * @throws {Error} on an unknown flag or a bad number.
 */
export function parseCheckArgs(argv) {
  const options = { dir: process.env.SDKWORK_SKILLS_CATALOG_DIR ?? 'var/skillhub-catalog', baseUrl: 'https://api.skillhub.cn', tolerance: DEFAULT_TOLERANCE, json: false, record: false }
  const rest = [...argv]
  while (rest.length > 0) {
    const flag = rest.shift()
    const value = () => {
      const next = rest.shift()
      if (next === undefined) throw new Error(`${flag} expects a value`)
      return next
    }
    switch (flag) {
      case '--dir': options.dir = value(); break
      case '--base-url': options.baseUrl = value(); break
      case '--tolerance': {
        const tolerance = Number(value())
        if (!Number.isInteger(tolerance) || tolerance < 0) throw new Error('--tolerance expects an integer >= 0')
        options.tolerance = tolerance
        break
      }
      case '--json': options.json = true; break
      case '--record': options.record = true; break
      case '--help': options.help = true; break
      default: throw new Error(`unknown flag "${flag}"`)
    }
  }
  return options
}

/**
 * Read the live upstream total (one request, page size 1).
 * @param {string} baseUrl - upstream origin.
 * @returns {Promise<number>} the published total.
 */
export async function fetchUpstreamTotal(baseUrl) {
  const url = new URL('/api/skills', baseUrl)
  url.searchParams.set('page', '1')
  url.searchParams.set('pageSize', '1')
  url.searchParams.set('sortBy', 'score')
  url.searchParams.set('order', 'desc')
  const response = await fetch(url, { signal: AbortSignal.timeout(15_000), headers: { accept: 'application/json' } })
  if (!response.ok) throw new Error(`upstream answered HTTP ${response.status}`)
  const payload = await response.json()
  const total = Number(payload?.data?.total ?? payload?.total)
  if (!Number.isFinite(total)) throw new Error('upstream payload has no total')
  return total
}

/**
 * Compare one snapshot with the live total.
 * @param {object} input - the snapshot's counts and the live total.
 * @returns {{state: string, delta: number, reason: string}} the verdict.
 */
export function classifyUpstream({ counts, upstreamTotal, tolerance = DEFAULT_TOLERANCE }) {
  const staged = Number(counts?.recordsWritten ?? 0)
  const delta = upstreamTotal - staged
  if (Math.abs(delta) <= tolerance) {
    return { state: 'unchanged', delta, reason: `upstream ${upstreamTotal} matches the snapshot within ${tolerance}` }
  }
  const reported = Number(counts?.apiTotal ?? staged)
  const revisions = Math.abs(upstreamTotal - reported)
  return {
    state: 'drifted',
    delta,
    reason: upstreamTotal > staged
      ? `upstream grew by ${delta} since the snapshot (snapshot saw ${staged})`
      : `upstream shrank by ${-delta} since the snapshot; ${revisions} revision(s) beyond the crawl's own report`,
  }
}

/** Read the staging history, or an empty history. */
async function readHistory(path) {
  try {
    const history = JSON.parse(await readFile(path, 'utf8'))
    return Array.isArray(history.snapshots) ? history : { version: 1, snapshots: [] }
  } catch {
    return { version: 1, snapshots: [] }
  }
}

/**
 * Append one observation to the history (bounded), writing atomically.
 * @param {string} path - history file.
 * @param {object} snapshot - the counts and the verdict.
 */
export async function recordSnapshot(path, snapshot) {
  const history = await readHistory(path)
  history.snapshots.push(snapshot)
  history.snapshots = history.snapshots.slice(-200)
  const temporary = `${path}.tmp`
  await writeFile(temporary, `${JSON.stringify(history, null, 2)}\n`, 'utf8')
  await rename(temporary, path)
}

/**
 * Run the check and return the verdict.
 * @param {object} options - parsed options.
 * @returns {Promise<object>} the verdict with the counts it was based on.
 */
export async function checkUpstream(options) {
  const dir = resolve(options.dir)
  const counts = JSON.parse(await readFile(join(dir, 'counts.json'), 'utf8'))
  const upstreamTotal = await fetchUpstreamTotal(options.baseUrl)
  const verdict = classifyUpstream({ counts, upstreamTotal, tolerance: options.tolerance })
  const historyPath = join(dir, 'history.json')
  if (options.record) {
    await recordSnapshot(historyPath, { at: new Date().toISOString(), upstreamTotal, snapshotRows: counts.recordsWritten, ...verdict })
  }
  const history = await readHistory(historyPath)
  return {
    ...verdict,
    upstreamTotal,
    snapshotRows: counts.recordsWritten,
    snapshotApiTotal: counts.apiTotal,
    historyCount: history.snapshots.length,
    previous: history.snapshots.length > 1 ? history.snapshots[history.snapshots.length - 2] : undefined,
  }
}

if (process.argv[1] !== undefined && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  try {
    const options = parseCheckArgs(process.argv.slice(2))
    if (options.help === true) {
      process.stdout.write('usage: check-upstream.mjs [--dir <path>] [--base-url <url>] [--tolerance <n>] [--json] [--record]\n')
    } else {
      const verdict = await checkUpstream(options)
      if (options.json) {
        process.stdout.write(`${JSON.stringify(verdict, null, 2)}\n`)
      } else {
        process.stdout.write(`upstream  ${verdict.upstreamTotal}\nsnapshot  ${verdict.snapshotRows} (reported ${verdict.snapshotApiTotal})\nverdict   ${verdict.state.toUpperCase()} — ${verdict.reason}\n`)
      }
      process.exitCode = verdict.state === 'drifted' ? 2 : 0
    }
  } catch (error) {
    process.stderr.write(`[check-upstream] error: ${error instanceof Error ? error.message : String(error)}\n`)
    process.exitCode = 1
  }
}
