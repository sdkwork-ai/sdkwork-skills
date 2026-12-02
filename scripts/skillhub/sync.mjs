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
import { existsSync } from 'node:fs'
import { readdir, readFile, rm, stat, writeFile } from 'node:fs/promises'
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
  --catalog-bundle      the catalog lives in the release image module (no crawl)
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
// SDKWORK_SKILLS_CATALOG_STATE_DIR moves the run ledger next to a writable volume when the catalog itself is baked into a read-only image module.
const stateDir = process.env.SDKMORK_SKILLS_CATALOG_STATE_DIR ?? out
const statePath = join(stateDir, 'state.json')
const countsPath = join(out, 'counts.json')
const node = process.execPath
const cargo = process.platform === 'win32' ? 'cargo.exe' : 'cargo'
// A release image ships the compiled loader (`bin/sdkwork-skills-catalog-sync`)
// because it has no Rust toolchain; a source checkout builds it on demand.
const bundledLoader = process.env.SDKMORK_SKILLS_LOADER
  ?? (existsSync(join(repo, 'bin', 'sdkwork-skills-catalog-sync'))
    ? join(repo, 'bin', 'sdkwork-skills-catalog-sync')
    : undefined)
const syncArgs = bundledLoader === undefined
  ? [cargo, 'run', '-q', '-p', 'sdkwork-skills-catalog-sync', '--', ...databaseArgs]
  : [bundledLoader, ...databaseArgs]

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

async function exists(path) {
  try {
    await stat(path)
    return true
  } catch {
    return false
  }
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
  const stdout = run('database counts', syncArgs[0], [...syncArgs.slice(1), 'counts'], { capture: true })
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
  const counts = await readJson(countsPath, undefined)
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
  const verdict = summarize({ staged, db, upstreamTotal: undefined, tolerance: options.tolerance })
  let live
  if (options.live) {
    try {
      live = await upstreamTotal()
    } catch (error) {
      log(`upstream unreachable: ${error instanceof Error ? error.message : String(error)}`)
    }
  }
  // `--remote-url <url>` reports the deployed gateway's own view of the mirror
  // (auth-protected in production, so the cookie/token comes from env). This is
  // what `/admin/skill` renders; comparing it with the database separates "not
  // written" from "written but not visible".
  let remote
  if (options.remoteUrl !== undefined) {
    remote = await remoteCounts(options.remoteUrl, process.env.SDKMORK_GATEWAY_TOKEN ?? process.env.SDKWORK_GATEWAY_TOKEN ?? '')
    if (remote.database !== undefined && !verdictAlignedWith(remote.database, db)) {
      report({ aligned: false, problems: [`remote gateway reports ${JSON.stringify(remote.database)} but the database holds ${JSON.stringify(db)}`], lines: [] })
    }
  }
  Object.assign(verdict, summarize({ staged, db, upstreamTotal: live, tolerance: options.tolerance }))
  if (options.json) {
    process.stdout.write(`${JSON.stringify({ ...verdict, remote, state }, null, 2)}\n`)
  } else {
    process.stdout.write(`last update  ${state.updatedAt ?? 'never'}${state.pass === undefined ? '' : ` (pass ${state.pass}, ${state.mode ?? 'full'})`}\n`)
    report(verdict)
    if (remote !== undefined) {
      for (const line of remote.lines) process.stdout.write(`${line}\n`)
    }
  }
  await writeState({ staged, db, upstreamTotal: live ?? state.upstreamTotal, lastCheckedAt: new Date().toISOString() })
  return verdict.aligned ? 0 : 2
}

/** Compare two database count objects field by field. */
function verdictAlignedWith(remote, db) {
  return ['packages', 'skills', 'artifacts', 'bindings'].every(name => remote[name] === undefined || remote[name] === db[name])
}

/**
 * Ask a deployed gateway what the admin/list routes return.
 * @param {string} baseUrl - gateway origin, e.g. https://api.birdcoder.com.
 * @param {string} token - bearer token or cookie value for the owner/admin.
 * @returns {Promise<{database?: object, lines: string[]}>} the remote view.
 */
async function remoteCounts(baseUrl, token) {
  const routes = [
    '/skills/api/v1/skills?page=1&pageSize=1',
    '/skills/api/skillPackages?page=1&pageSize=1',
    '/api/skills/v1/skills?page=1&pageSize=1',
  ]
  const headers = token === '' ? {} : { authorization: `Bearer ${token}`, cookie: `session=${token}` }
  for (const route of routes) {
    try {
      const response = await fetch(new URL(route, baseUrl), { headers, signal: AbortSignal.timeout(20_000) })
      const text = await response.text()
      if (response.status === 401 || response.status === 403) continue
      const payload = JSON.parse(text)
      const total = Number(payload?.data?.totalCount ?? payload?.data?.total ?? payload?.totalCount ?? payload?.total)
      const lines = [`remote     ${route} -> HTTP ${response.status}, total=${Number.isFinite(total) ? total : 'unknown'}`]
      return { database: { packages: Number.isFinite(total) ? total : undefined }, lines }
    } catch (error) {
      log(`remote ${route}: ${error instanceof Error ? error.message : String(error)}`)
    }
  }
  return { lines: [`remote     ${baseUrl} not readable (auth or route missing); supply SDKMORK_GATEWAY_TOKEN`] }
}

async function update() {
  const passes = await passNames()
  const newest = [...passes].sort((left, right) => passRank(right) - passRank(left))[0]
  const pass = options.pass ?? (options.fetch ? nextPassName(passes) : (newest ?? 'staged'))
  // A full load of a sharded catalog bundle also re-seeds; the seeds are
  // idempotent upserts, and that is what makes a fresh database complete.
  // The bundle is either flattened (files/ directly) or the raw stage (seeds at\n  // database/seeds/common); the seed profile is the same pair of places the\n  // image packages.
  const bundleSeeds = (await exists(join(out, 'files', 'seeds'))) ? join(out, 'files', 'seeds') : join(out, 'database', 'seeds', 'common')
  const partial = options.pages > 0
  // A release image has no crawler and no staged passes: the shard is baked
  // into the module, the baseline ships beside it, and the run is always a
  // full upsert (prune included) so the mirror matches the shipped catalog.
  const imageMode = options.catalogBundle === true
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
    run('migrate schema and load the mirror', syncArgs[0], [
      ...syncArgs.slice(1), 'load', '--dir', out, '--migrate', ...(options.reset ? ['--reset'] : []), ...(partial ? [] : ['--prune']),
      ...(partial ? [] : ['--seeds', bundleSeeds]),
      ...(imageMode ? ['--baseline', join(out, 'database', 'ddl', 'baseline', 'postgres', '0001_skills_baseline.sql')] : []),
    ])
  }
  if (options.check && !partial) {
    run('audit datasets', syncArgs[0], [...syncArgs.slice(1), 'check', '--dir', out])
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
  run('initialize schema, seeds and mirror', syncArgs[0], [...syncArgs.slice(1), 'init', '--dir', out])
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
