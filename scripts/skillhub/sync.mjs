#!/usr/bin/env node
/**
 * SkillHub catalog sync tool.
 *
 * `status` answers "is the mirror aligned with the staged crawl and the live
 * catalog?" in one call (one upstream request), `update` refreshes the staged
 * catalog into a new crawl pass, migrates and loads it, audits it, and records
 * the run in `state.json`, and `init` builds a database from scratch (baseline,
 * migrations, seeds, mirror, audit).
 *
 * Run it whenever the upstream market changes:
 *
 *   node scripts/skillhub/sync.mjs status            # cheap drift report
 *   node scripts/skillhub/sync.mjs update            # full refresh + load + audit
 *   node scripts/skillhub/sync.mjs update --pages 50 # fast top-of-list refresh
 *   node scripts/skillhub/sync.mjs init              # fresh database
 *
 * `status` exits 0 when aligned and 2 when the mirror drifted, so a deploy or a
 * schedule can gate on it. Every write is an idempotent upsert keyed by the
 * upstream identity, so calling `update` at any time is safe.
 */
import { spawnSync } from 'node:child_process'
import { readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { nextPassName, parseSyncArgs, passRank, summarize } from './sync-plan.mjs'

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..')
const { command, options } = parseSyncArgs(process.argv.slice(2))

if (options.help === true) {
  process.stdout.write(`usage: node scripts/skillhub/sync.mjs <status|update|init|bootstrap> [options]

  status    report staged / database / upstream drift (exit 2 when drifted)
  update    crawl a new pass, migrate the schema, load the mirror, audit it
  init      build the database: baseline, migrations, seeds, mirror, audit
  bootstrap make the database complete: init when empty, else load staged rows

options
  --dir <path>          staged catalog directory (default var/skillhub-catalog)
  --database-url <url>  overrides SDKWORK_DATABASE_URL
  --schema <name>       overrides SDKWORK_DATABASE_SCHEMA
  --rps <n>             upstream requests per second (default 2)
  --pages <n>           refresh only the first n pages (partial; skips the audit gate)
  --pass <name>         crawl pass directory (default: next unused pass)
  --keep-passes <n>     keep the newest n passes after a successful load (default 2)
  --tolerance <n>       allowed upstream drift (default 400)
  --skip-fetch          reuse staged pages
  --skip-load           fetch only
  --skip-check          skip the dataset audit
  --no-live             status without the upstream request
  --json                machine-readable status
  --reset               replace mirror rows instead of upserting
  --help                this text
`)
  process.exit(0)
}

const out = resolve(repo, options.dir)
const databaseArgs = []
if (options.databaseUrl !== undefined) databaseArgs.push('--database-url', options.databaseUrl)
if (options.schema !== undefined) databaseArgs.push('--schema', options.schema)
const statePath = join(out, 'state.json')
const node = process.execPath
const cargo = process.platform === 'win32' ? 'cargo.exe' : 'cargo'
const syncArgs = ['run', '-q', '-p', 'sdkwork-skills-catalog-sync', '--', ...databaseArgs]

function log(message) {
  process.stderr.write(`[skillhub] ${message}\n`)
}

function run(label, executable, args, { capture = false } = {}) {
  process.stderr.write(`[skillhub] ${label}\n`)
  const result = spawnSync(executable, args, {
    cwd: repo,
    env: process.env,
    stdio: capture ? ['inherit', 'pipe', 'inherit'] : 'inherit',
    encoding: 'utf8',
  })
  if (result.error !== undefined) throw result.error
  if (result.status !== 0) {
    if (capture && typeof result.stdout === 'string' && result.stdout.trim() !== '') process.stdout.write(result.stdout)
    throw new Error(`${label} failed with exit code ${result.status}`)
  }
  return result.stdout ?? ''
}

async function readJson(path, fallback) {
  try {
    return JSON.parse(await readFile(path, 'utf8'))
  } catch {
    return fallback
  }
}

/** Read the mirror's row counts from the loader (one JSON line). */
function databaseCounts() {
  const stdout = run('database counts', cargo, [...syncArgs, 'counts'], { capture: true })
  const line = stdout.trim().split('\n').filter(entry => entry.trim().startsWith('{')).pop()
  if (line === undefined) throw new Error('database counts returned no JSON line')
  return JSON.parse(line)
}

/** The live catalog total: one request, page size 1. */
async function upstreamTotal() {
  const url = new URL('/api/skills', options.baseUrl)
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

async function stagedCounts() {
  const counts = await readJson(join(out, 'counts.json'), undefined)
  if (counts === undefined) throw new Error(`no staged catalog at ${out}; run update first`)
  return counts
}

async function passNames() {
  try {
    const entries = await readdir(join(out, 'raw-pages'), { withFileTypes: true })
    return entries.filter(entry => entry.isDirectory() && /^p\d+$/.test(entry.name)).map(entry => entry.name)
  } catch {
    return []
  }
}

async function writeState(patch) {
  const previous = await readJson(statePath, {})
  const state = { version: 1, ...previous, ...patch }
  await writeFile(statePath, `${JSON.stringify(state, null, 2)}\n`, 'utf8')
  return state
}

/** Print and gate one verdict. Returns the process exit code. */
function report(verdict, extraLines = []) {
  for (const line of extraLines) process.stdout.write(`${line}\n`)
  for (const line of verdict.lines) process.stdout.write(`${line}\n`)
  for (const problem of verdict.problems) process.stderr.write(`[skillhub] ${problem}\n`)
  return verdict.aligned ? 0 : 2
}

async function status() {
  const staged = await stagedCounts()
  let db
  try {
    db = databaseCounts()
  } catch (error) {
    log(`database unavailable: ${error instanceof Error ? error.message : String(error)}`)
    return 1
  }
  const state = await readJson(statePath, {})
  let live
  if (options.live) {
    try {
      live = await upstreamTotal()
    } catch (error) {
      log(`upstream unreachable: ${error instanceof Error ? error.message : String(error)}`)
    }
  }
  const verdict = summarize({ staged, db, upstreamTotal: live, tolerance: options.tolerance })
  if (options.json) {
    process.stdout.write(`${JSON.stringify({ ...verdict, state }, null, 2)}\n`)
  } else {
    process.stdout.write(`last update  ${state.updatedAt ?? 'never'}${state.pass === undefined ? '' : ` (pass ${state.pass}, ${state.mode ?? 'full'})`}\n`)
    report(verdict)
  }
  await writeState({ staged, db, upstreamTotal: live ?? state.upstreamTotal, lastCheckedAt: new Date().toISOString() })
  return verdict.aligned ? 0 : 2
}

async function update() {
  const passes = await passNames()
  const newest = [...passes].sort((left, right) => passRank(right) - passRank(left))[0]
  const pass = options.pass ?? (options.fetch ? nextPassName(passes) : (newest ?? 'staged'))
  const partial = options.pages > 0
  if (partial) {
    log(`partial refresh: first ${options.pages} page(s) only; run a full update for completeness`)
  }
  if (options.fetch) {
    const fetchArgs = [
      join(repo, 'scripts', 'skillhub', 'fetch-catalog.mjs'),
      '--out', out,
      '--pass', pass,
      '--rps', String(options.rps),
      ...(partial ? ['--limit-pages', String(options.pages)] : []),
    ]
    run(`crawl ${pass}`, node, fetchArgs)
  }
  if (options.load) {
    run('migrate schema and load the mirror', cargo, [
      ...syncArgs, 'load', '--dir', out, '--migrate', ...(options.reset ? ['--reset'] : []), ...(partial ? [] : ['--prune']),
    ])
  }
  if (options.check && !partial) {
    run('audit datasets', cargo, [...syncArgs, 'check', '--dir', out])
  }

  // Keep the newest passes only: each holds ~250 MB of raw pages and older
  // passes are superseded once the merged stage loaded successfully. A partial
  // refresh never prunes, because the older passes still carry its missing rows.
  if (options.load && !partial) {
    const kept = (await passNames()).sort((left, right) => passRank(right) - passRank(left)).slice(0, options.keepPasses)
    for (const name of await passNames()) {
      if (kept.includes(name)) continue
      await rm(join(out, 'raw-pages', name), { recursive: true, force: true })
      log(`dropped superseded pass ${name}`)
    }
  }

  const staged = await stagedCounts()
  let db
  try {
    db = databaseCounts()
  } catch {
    db = { categories: 0, packages: 0, skills: 0, bindings: 0, artifacts: 0 }
  }
  await writeState({ updatedAt: new Date().toISOString(), pass, mode: partial ? 'partial' : 'full', staged, db })
  const verdict = summarize({ staged, db, upstreamTotal: staged.apiTotal, tolerance: options.tolerance })
  const lines = [
    `pass        ${pass} (${partial ? `first ${options.pages} page(s)` : 'full'})`,
  ]
  const code = report(verdict, lines)
  return partial ? 0 : code
}

async function init() {
  const started = Date.now()
  run('initialize schema, seeds and mirror', cargo, [...syncArgs, 'init', '--dir', out])
  const staged = await stagedCounts()
  const db = databaseCounts()
  await writeState({ updatedAt: new Date().toISOString(), pass: 'init', mode: 'full', staged, db })
  const verdict = summarize({ staged, db, upstreamTotal: staged.apiTotal, tolerance: options.tolerance })
  const code = report(verdict, [`initialized in ${Math.round((Date.now() - started) / 1000)}s`])
  return code
}

/**
 * Bring a database to the complete mirror, whatever state it is in.
 *
 * This is the "did initialization actually build the market?" command: it is
 * safe on an empty database (runs `init`), on a database whose tables exist but
 * whose mirror is missing (loads the staged catalog), and on an aligned
 * database (no-op). It never starts a crawl unless there is no staged catalog
 * at all, so it is cheap enough to call after every `db:init` or deploy.
 */
async function bootstrap() {
  let db
  try {
    db = databaseCounts()
  } catch (error) {
    log(`database has no catalog tables (${error instanceof Error ? error.message : String(error)}); initializing`)
    return init()
  }
  let staged
  try {
    staged = await stagedCounts()
  } catch {
    log('no staged catalog; running a full update')
    return update()
  }
  const verdict = summarize({ staged, db, upstreamTotal: undefined, tolerance: options.tolerance })
  if (verdict.aligned) {
    log('mirror already aligned; nothing to do')
    return report(verdict, ['bootstrap  no-op (already complete)'])
  }
  log('staged catalog differs from the database; loading it')
  // Loading the staged pages is enough here; a crawl is a separate decision.
  options.fetch = false
  return update()
}

const commands = { status, update, init, bootstrap }
try {
  const code = await commands[command]()
  process.exitCode = code
} catch (error) {
  log(`error: ${error instanceof Error ? error.message : String(error)}`)
  process.exitCode = 1
}
