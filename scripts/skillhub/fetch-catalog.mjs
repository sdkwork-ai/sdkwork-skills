#!/usr/bin/env node
/**
 * SkillHub catalog fetch: stage 1 of the SDKWork Skills catalog mirror.
 *
 * Pulls the complete SkillHub marketplace catalog — the category table plus
 * every published skill — and stages it as newline-delimited JSON that
 * `sdkwork-skills-catalog-sync load` turns into `skills_category`,
 * `skills_package`, `skills_definition` and their category bindings. The
 * upstream API is documented in the DSH skill-market plugin's
 * `docs/skillhub-api.md`; the browser cannot call it directly (no CORS), which
 * is why the mirror is built server-side.
 *
 * Upstream rate-limits bursts (429 with `Retry-After`), so pages are fetched at
 * a paced rate and staged **one file per page** under `raw-pages/`. A re-run
 * skips pages already staged, which makes the crawl resumable across throttling,
 * restarts and long runs; `--refresh` starts it over.
 *
 * Stages:
 *   1. fetch  → `<out>/raw-pages/page-000001.ndjson` … + `<out>/raw-meta.json`
 *   2. build  → `<out>/categories.json`, `<out>/skills.ndjson`,
 *               `<out>/counts.json`
 *
 * Usage:
 *   node scripts/skillhub/fetch-catalog.mjs --out var/skillhub-catalog
 *   node scripts/skillhub/fetch-catalog.mjs --out var/skillhub-catalog --rps 2
 *   node scripts/skillhub/fetch-catalog.mjs --out var/skillhub-catalog --refresh
 *   node scripts/skillhub/fetch-catalog.mjs --out var/skillhub-catalog --verify-live
 */
import { createHash } from 'node:crypto'
import { createWriteStream } from 'node:fs'
import { mkdir, open, readFile, readdir, rename, rm, stat, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

const API_BASE = 'https://api.skillhub.cn'
const DEFAULT_PAGE_SIZE = 100
const DEFAULT_CONCURRENCY = 3
/** Requests per second across the whole crawl; SkillHub answers bursts with 429. */
const DEFAULT_RPS = 3
/** Skills per featured batch on the DSH page; four batches keep "another batch" useful. */
const FEATURED_LIMIT = 24
/** Deterministic ids live in a range that cannot collide with the seeds (9.1e12–9.4e12) or Snowflake ids. */
const ID_BASE = 4_000_000_000_000_000n
const ID_SPAN = 900_000_000_000_000n

function parseArgs(argv) {
  const options = {
    out: 'var/skillhub-catalog',
    concurrency: DEFAULT_CONCURRENCY,
    rps: DEFAULT_RPS,
    pageSize: DEFAULT_PAGE_SIZE,
    limitPages: 0,
    refresh: false,
    verifyLive: false,
    base: API_BASE,
    pass: 'p1',
    tolerance: 400,
  }
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index]
    const next = () => {
      index += 1
      if (index >= argv.length) throw new Error(`${arg} expects a value`)
      return argv[index]
    }
    switch (arg) {
      case '--out': options.out = next(); break
      case '--concurrency': options.concurrency = Number(next()); break
      case '--rps': options.rps = Number(next()); break
      case '--page-size': options.pageSize = Number(next()); break
      case '--limit-pages': options.limitPages = Number(next()); break
      case '--base': options.base = next(); break
      case '--refresh': options.refresh = true; break
      case '--verify-live': options.verifyLive = true; break
      case '--pass': options.pass = next(); break
      case '--tolerance': options.tolerance = Number(next()); break
      case '--help': options.help = true; break
      default: throw new Error(`unknown argument: ${arg}`)
    }
  }
  return options
}

function log(message) {
  process.stderr.write(`[skillhub] ${message}\n`)
}

async function exists(path) {
  try {
    await stat(path)
    return true
  } catch {
    return false
  }
}

const sleep = (ms) => new Promise(resolveDelay => setTimeout(resolveDelay, ms))

/**
 * Paces requests so the crawl stays below the upstream burst limit. A 429 halves
 * the rate for the rest of the run: the limit is enforced per window, so the
 * crawl that just tripped it must slow down rather than keep probing.
 */
function createPacer(rps) {
  let interval = rps > 0 ? 1000 / rps : 0
  let nextAt = 0
  return {
    async wait() {
      if (interval === 0) return
      const now = Date.now()
      const wait = Math.max(0, nextAt - now)
      nextAt = Math.max(now, nextAt) + interval
      if (wait > 0) await sleep(wait)
    },
    slowDown() {
      interval = Math.min(Math.max(interval * 2, 500), 5_000)
      log(`upstream rate limit: pacing at ${(1000 / interval).toFixed(2)} req/s`)
    },
  }
}

let retryAfterMs = 0

async function fetchJson(url, pace, attempt = 1) {
  const maxAttempts = 10
  await pace.wait()
  if (retryAfterMs > 0) {
    await sleep(retryAfterMs)
    retryAfterMs = 0
  }
  try {
    const response = await fetch(url, {
      headers: { accept: 'application/json', 'user-agent': 'sdkwork-skills-catalog-sync/1.0' },
      signal: AbortSignal.timeout(40_000),
    })
    if (response.status === 429) {
      const header = Number(response.headers.get('retry-after'))
      const wait = Number.isFinite(header) && header > 0 ? header * 1000 : 5_000 * attempt
      retryAfterMs = Math.min(wait, 60_000)
      pace.slowDown()
      throw new Error(`HTTP 429 (retry in ${Math.round(retryAfterMs / 1000)}s)`)
    }
    if (response.status >= 500) throw new Error(`HTTP ${response.status}`)
    if (!response.ok) throw new Error(`HTTP ${response.status} for ${url}`)
    return await response.json()
  } catch (error) {
    if (attempt >= maxAttempts) throw error
    const delay = Math.min(30_000, 500 * 2 ** (attempt - 1))
    log(`retry ${attempt}/${maxAttempts - 1} after ${delay}ms: ${error.message}`)
    await sleep(delay)
    return fetchJson(url, pace, attempt + 1)
  }
}

/** Deterministic positive 63-bit id for one natural key. */
function idFor(kind, key) {
  const digest = createHash('sha256').update(`${kind}:${key}`).digest()
  return (ID_BASE + (digest.readBigUInt64BE(0) % ID_SPAN)).toString()
}

/** One lowercase token segment, safe for `skill_key` and every slug column. */
function segment(value, max = 64) {
  const cleaned = String(value ?? '')
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/-{2,}/g, '-')
    .replace(/^[-_]+|[-_]+$/g, '')
  return (cleaned || 'unnamed').slice(0, max)
}

function shortHash(value) {
  return createHash('sha256').update(value).digest('hex').slice(0, 6)
}

/** Collision-safe uuid body: 64 bits of the identity hash. */
function hash16(value) {
  return createHash('sha256').update(value).digest('hex').slice(0, 16)
}

async function runPool(items, concurrency, worker) {
  let cursor = 0
  const workers = Array.from({ length: Math.max(1, concurrency) }, async () => {
    for (;;) {
      const index = cursor
      cursor += 1
      if (index >= items.length) return
      await worker(items[index], index)
    }
  })
  await Promise.all(workers)
}

/**
 * Iterate one page file's records.
 *
 * Read the page and split on `\n` only: `readline` also splits on U+2028 and
 * U+2029, which are legal characters inside a JSON string and appear in a few
 * upstream skill descriptions — splitting there corrupts otherwise valid
 * records.
 */
async function readLines(path, onLine) {
  const text = await readFile(path, 'utf8')
  for (const line of text.split('\n')) {
    if (line.trim() === '') continue
    await onLine(line)
  }
}

async function listPages(dir) {
  if (!await exists(dir)) return []
  const entries = await readdir(dir)
  return entries
    .filter(name => /^page-\d{6}\.ndjson$/.test(name))
    .sort()
}

/**
 * Numeric rank of a crawl pass name (`p1` → 1, `p12` → 12), or 0 for a page
 * file that sits directly under `raw-pages` (the legacy single-pass layout).
 * @param {string} name - pass directory name or a page file name.
 * @returns {number} Sortable rank.
 */
function passRank(name) {
  const match = /^p(\d+)$/.exec(name)
  return match === null ? 0 : Number(match[1])
}

/**
 * Every staged page across all crawl passes, newest pass first.
 *
 * Records move between pages as the upstream list re-ranks, so a later pass is
 * the authoritative read of a record. The transform dedupes first-wins, which
 * with this order means the newest pass overrides older ones and a refreshed
 * pass updates records instead of leaving stale copies.
 * @param {string} dir - `raw-pages` directory.
 * @returns {Promise<string[]>} Page paths relative to `dir`, newest pass first.
 */
async function listAllPages(dir) {
  const collected = []
  if (!await exists(dir)) return collected
  const entries = await readdir(dir, { withFileTypes: true })
  const passes = entries
    .filter(entry => entry.isDirectory())
    .map(entry => entry.name)
    .sort((left, right) => passRank(right) - passRank(left))
  for (const pass of passes) {
    for (const name of await listPages(join(dir, pass))) collected.push(`${pass}/${name}`)
  }
  for (const entry of entries) {
    if (!entry.isDirectory() && /^page-\d{6}\.ndjson$/.test(entry.name)) collected.push(entry.name)
  }
  return collected
}

function pagePath(dir, page) {
  return join(dir, `page-${String(page).padStart(6, '0')}.ndjson`)
}

/** Atomic page write: a crash never leaves a half page for the resume to trust. */
async function writePage(dir, page, lines) {
  const target = pagePath(dir, page)
  const temporary = `${target}.${process.pid}.${Math.random().toString(16).slice(2)}.tmp`
  const handle = await open(temporary, 'w')
  try {
    await handle.writeFile(lines.join(''), 'utf8')
  } finally {
    await handle.close()
  }
  await rename(temporary, target)
}

async function fetchCategories(base, pace) {
  const payload = await fetchJson(`${base}/api/v1/categories`, pace)
  const items = Array.isArray(payload.items) ? payload.items : []
  if (items.length === 0) throw new Error('SkillHub returned no categories')
  return items
    .map(item => ({
      key: String(item.key ?? '').trim(),
      name: String(item.name ?? '').trim(),
      nameEn: String(item.nameEn ?? '').trim(),
      sortOrder: Number.isFinite(item.sortOrder) ? Number(item.sortOrder) : 0,
      active: item.active !== false,
      level: Number(item.level) || 1,
    }))
    .filter(item => item.key !== '')
}

async function readTotal(base, pace, category) {
  const query = new URLSearchParams({ page: '1', pageSize: '1', sortBy: 'score', order: 'desc' })
  if (category !== undefined) query.set('category', category)
  const payload = await fetchJson(`${base}/api/skills?${query.toString()}`, pace)
  const total = payload?.data?.total
  if (!Number.isFinite(total)) throw new Error(`SkillHub returned no total for ${category ?? 'all'}`)
  return Number(total)
}

/** Stage 1: page the whole marketplace into per-page NDJSON files. */
async function fetchRaw(options, outDir) {
  const startedAt = Date.now()
  const pace = createPacer(options.rps)
  const pagesDir = join(outDir, 'raw-pages', options.pass)
  await mkdir(pagesDir, { recursive: true })
  if (options.refresh) {
    for (const name of await listPages(pagesDir)) await rename(pagePath(pagesDir, Number(name.slice(5, 11))), join(pagesDir, `${name}.stale`))
  }

  const categories = await fetchCategories(options.base, pace)
  const total = await readTotal(options.base, pace)
  const byCategory = {}
  await runPool(categories, 2, async (category) => {
    byCategory[category.key] = await readTotal(options.base, pace, category.key)
  })
  const pages = options.limitPages > 0
    ? Math.min(options.limitPages, Math.ceil(total / options.pageSize))
    : Math.ceil(total / options.pageSize)
  log(`categories=${categories.length} total=${total} pages=${pages} rps=${options.rps}`)

  const staged = new Set((await listPages(pagesDir)).map(name => Number(name.slice(5, 11))))
  const missing = []
  for (let page = 1; page <= pages; page += 1) if (!staged.has(page)) missing.push(page)
  log(`pages already staged: ${staged.size}; to fetch: ${missing.length}`)

  let written = 0
  let failed = 0
  let completed = 0
  await runPool(missing, options.concurrency, async (page) => {
    const query = new URLSearchParams({
      page: String(page),
      pageSize: String(options.pageSize),
      sortBy: 'score',
      order: 'desc',
    })
    try {
      const payload = await fetchJson(`${options.base}/api/skills?${query.toString()}`, pace)
      const skills = Array.isArray(payload?.data?.skills) ? payload.data.skills : []
      await writePage(pagesDir, page, skills.map(skill => `${JSON.stringify(skill)}\n`))
      written += skills.length
      completed += 1
      if (completed % 50 === 0) log(`staged ${completed}/${missing.length} pages (${staged.size + completed}/${pages} total), ${written} new records`)
    } catch (error) {
      failed += 1
      log(`page ${page} failed: ${error.message}`)
    }
  })

  const apiTotalEnd = await readTotal(options.base, pace).catch(() => total)
  const meta = {
    pass: options.pass,
    apiBase: options.base,
    fetchedAt: new Date().toISOString(),
    elapsedMs: Date.now() - startedAt,
    pageSize: options.pageSize,
    pagesRequested: pages,
    pagesStaged: (await listPages(pagesDir)).length,
    failedPages: failed,
    apiTotal: total,
    apiTotalEnd,
    recordsFetched: written,
    categories,
    byCategory,
  }
  await writeFile(join(outDir, 'raw-meta.json'), `${JSON.stringify(meta, null, 2)}\n`, 'utf8')
  log(`stage 1 done: new records=${written} failedPages=${failed} elapsed=${meta.elapsedMs}ms`)
  return meta
}

/** Stage 2: transform the staged pages into deterministic database rows. */
async function buildRows(outDir, meta) {
  const startedAt = Date.now()
  const pagesDir = join(outDir, 'raw-pages')
  const pageFiles = await listAllPages(pagesDir)
  if (pageFiles.length === 0) throw new Error('no staged pages; run the fetch stage first')

  const identities = new Map()
  const subCategories = new Map()
  const ranked = []
  const seen = new Set()
  let readRecords = 0
  let duplicates = 0
  let skipped = 0
  let skippedNoSlug = 0

  const visit = async (dedupe, onSkill) => {
    for (const name of pageFiles) {
      await readLines(join(pagesDir, name), async (line) => {
        let skill
        try {
          skill = JSON.parse(line)
        } catch {
          skipped += 1
          return
        }
        // A record without a namespace is a real catalog entry (the list returned
        // it); it is mirrored under the reserved `_` namespace and is not
        // installable, because a slug-only upstream lookup resolves to an
        // arbitrary owner's skill with the same slug.
        const handle = String(skill?.namespace?.handle ?? '').trim() || '_'
        const slug = String(skill?.slug ?? '').trim()
        if (slug === '') {
          skipped += 1
          skippedNoSlug += 1
          return
        }
        if (onSkill === undefined) readRecords += 1
        const identityKey = `${handle.toLowerCase()}/${slug.toLowerCase()}`
        if (dedupe.has(identityKey)) {
          duplicates += 1
          return
        }
        dedupe.add(identityKey)
        const baseKey = `${handle === '_' ? 'community' : segment(handle, 40)}.${segment(slug, 64)}`
        const group = identities.get(baseKey)
        if (group === undefined) identities.set(baseKey, [identityKey])
        else if (!group.includes(identityKey)) group.push(identityKey)

        const categoryKey = String(skill?.category ?? '').trim()
        for (const sub of Array.isArray(skill?.subCategories) ? skill.subCategories : []) {
          const key = String(sub?.key ?? '').trim()
          const subName = String(sub?.name ?? '').trim()
          if (key === '' || subName === '' || categoryKey === '') continue
          const scope = `${categoryKey}/${key}`
          if (!subCategories.has(scope)) subCategories.set(scope, { key, name: subName, parentKey: categoryKey })
        }
        ranked.push({ identityKey, downloads: Number(skill?.downloads) || 0 })
        if (onSkill !== undefined) await onSkill(skill, identityKey)
      })
    }
  }

  await visit(seen, undefined)

  // A sanitized key shared by two distinct upstream identities gets a suffix on
  // every member of the group, so the decision cannot depend on page order.
  const collided = new Set()
  for (const [baseKey, group] of identities) {
    if (group.length > 1) for (const identityKey of group) collided.add(`${baseKey}|${identityKey}`)
  }

  ranked.sort((left, right) => right.downloads - left.downloads)
  const featured = new Set(ranked.slice(0, FEATURED_LIMIT).map(entry => entry.identityKey))

  const categories = []
  const categoryKeys = new Set()
  for (const category of meta.categories) {
    const key = segment(category.key, 96)
    if (categoryKeys.has(key)) continue
    categoryKeys.add(key)
    categories.push({
      id: idFor('category', key),
      uuid: `cat.sh.${hash16(`category:${key}`)}`,
      code: key,
      name: category.name || category.nameEn || key,
      description: category.nameEn || category.name,
      sortWeight: category.sortOrder,
      visible: category.active ? 1 : 0,
      status: category.active ? 1 : 2,
      parentKey: null,
      level: 1,
    })
  }
  for (const entry of subCategories.values()) {
    const parentKey = segment(entry.parentKey, 96)
    const key = segment(entry.key, 96)
    if (!categoryKeys.has(parentKey) || categoryKeys.has(key)) continue
    categoryKeys.add(key)
    categories.push({
      id: idFor('category', `${parentKey}/${key}`),
      uuid: `cat.sh.${hash16(`category:${parentKey}/${key}`)}`,
      code: key,
      name: entry.name,
      description: entry.name,
      sortWeight: 1000,
      visible: 1,
      status: 1,
      parentKey,
      level: 2,
    })
  }

  const byCategory = {}
  for (const category of meta.categories) byCategory[category.key] = 0
  const skillsPath = join(outDir, 'skills.ndjson')
  const stream = createWriteStream(skillsPath, { encoding: 'utf8' })
  let buffer = []
  let written = 0
  let installableRows = 0
  let links = 0
  let uncategorized = 0
  const flush = async () => {
    if (buffer.length === 0) return
    const chunk = buffer.join('')
    buffer = []
    if (!stream.write(chunk)) await new Promise(resolveDrain => stream.once('drain', resolveDrain))
  }

  await visit(new Set(), async (skill, identityKey) => {
    const handle = String(skill?.namespace?.handle ?? '').trim() || '_'
    const slug = String(skill?.slug ?? '').trim()
    const rawBase = `${handle === '_' ? 'community' : segment(handle, 40)}.${segment(slug, 64)}`
    const baseKey = collided.has(`${rawBase}|${identityKey}`) ? `${rawBase}-${shortHash(identityKey)}` : rawBase
    // The package key doubles as the upstream install coordinate: the Host
    // installer reads `<handle>/<slug>` back out of it to fetch that skill's
    // files. Upstream restricts handles and slugs to `[A-Za-z0-9._-]`, so the
    // exact identity is kept whenever it fits; an identity that would need
    // sanitising (or a collision suffix) is staged as the sanitised key plus a
    // hash and is not installable, which the installer reports instead of
    // guessing a wrong skill. The reserved `_` namespace marks a record whose
    // upstream listing carried no owner at all: mirrored, never installable.
    const upstreamIdentity = `${handle}.${slug}`
    const installable = handle !== '_'
      && /^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(handle)
      && /^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(slug)
      && upstreamIdentity.length <= 110
    if (installable) installableRows += 1
    const packageBase = installable ? `${handle}/${slug}` : baseKey
    // PostgreSQL text cannot hold NUL; upstream descriptions occasionally do.
    const text = (value) => String(value ?? '').replaceAll('\u0000', '').trim()
    const name = text(skill?.name) || slug
    const summary = text(skill?.description)
    const description = text(skill?.description_zh) || summary
    const downloads = Number(skill?.downloads) || 0
    const upstreamTags = Array.isArray(skill?.tags)
      ? skill.tags.filter(tag => typeof tag === 'string').map(text).filter(tag => tag !== '').slice(0, 31)
      : []
    // The Skills API record carries no package key, so the mirror publishes its
    // upstream install coordinate as one internal tag (skillhub:<handle>/<slug>);
    // the Skills page reads it back to install the record locally.
    const tags = installable ? [...upstreamTags, `skillhub:${handle}/${slug}`] : upstreamTags
    const subKeys = (Array.isArray(skill?.subCategories) ? skill.subCategories : [])
      .map(sub => segment(String(sub?.key ?? ''), 96))
      .filter(key => categoryKeys.has(key))
    const topKeyRaw = String(skill?.category ?? '').trim()
    const topKey = segment(topKeyRaw, 96)
    const categoryCodes = [...new Set([...(categoryKeys.has(topKey) ? [topKey] : []), ...subKeys])]
    links += categoryCodes.length
    if (categoryCodes.length === 0) uncategorized += 1
    if (Object.hasOwn(byCategory, topKeyRaw)) byCategory[topKeyRaw] += 1

    const labels = Object.entries(skill?.labels ?? {})
      .map(([key, value]) => `${key}=${String(value)}`)
      .slice(0, 16)
    const row = {
      packageId: idFor('package', identityKey),
      packageUuid: `pkg.sh.${hash16(`package:${identityKey}`)}`,
      packageKey: `skillhub.${packageBase}`.slice(0, 128),
      code: `skillhub.${packageBase}`.slice(0, 128),
      displayName: name.slice(0, 255),
      summary: summary.slice(0, 4000),
      description: description.slice(0, 8000),
      tags,
      iconUrl: text(skill?.iconUrl).slice(0, 512) || undefined,
      homepageUrl: text(skill?.homepage).slice(0, 512) || undefined,
      publisherHandle: text(skill?.namespace?.handle).slice(0, 128) || undefined,
      publisherName: text(skill?.publisher?.name).slice(0, 255) || undefined,
      publisherVerified: skill?.publisher?.verified === true ? 1 : 0,
      upstreamVerified: skill?.verified === true ? 1 : 0,
      serviceized: skill?.isServiceized === true ? 1 : 0,
      labels,
      skillId: idFor('skill', identityKey),
      skillUuid: `skl.sh.${hash16(`skill:${identityKey}`)}`,
      skillKey: `skill.${baseKey}`.slice(0, 128),
      installCount: Math.max(0, Math.min(downloads, 9_000_000_000_000)),
      ratingCount: Math.max(0, Math.min(Number(skill?.stars) || 0, 9_000_000_000_000)),
      recommendWeight: Math.max(0, Math.min(downloads, 2_000_000_000)),
      featured: featured.has(identityKey) ? 1 : 0,
      source: String(skill?.source ?? '').trim().slice(0, 32),
      verified: skill?.verified === true,
      // The published release becomes one immutable skills_artifact row keyed by
      // this label; the upstream coordinate travels in its source descriptor.
      artifactId: installable ? idFor('artifact', `${identityKey}@${String(skill?.version ?? '').trim()}`) : undefined,
      artifactUuid: installable ? `art.sh.${hash16(`artifact:${identityKey}@${String(skill?.version ?? '').trim()}`)}` : undefined,
      upstreamVersion: String(skill?.version ?? '').trim().slice(0, 128),
      upstreamUpdatedAt: new Date(Number(skill?.updated_at) || Date.now()).toISOString(),
      upstreamCreatedAt: new Date(Number(skill?.created_at) || Date.now()).toISOString(),
      categories: categoryCodes,
    }
    buffer.push(`${JSON.stringify(row)}\n`)
    written += 1
    if (buffer.length >= 200) await flush()
  })
  await flush()
  await new Promise(resolveEnd => stream.end(resolveEnd))

  const counts = {
    apiTotal: meta.apiTotal,
    recordsFetched: meta.recordsFetched,
    recordsRead: readRecords,
    recordsWritten: written,
    installable: installableRows,
    categoryLinks: links,
    uncategorized,
    duplicates,
    skipped,
    skippedNoSlug,
    byCategory,
    categoryCodes: categories.map(category => category.code),
    categoryCount: categories.length,
    level1Count: categories.filter(category => category.level === 1).length,
    level2Count: categories.filter(category => category.level === 2).length,
    collidedKeys: collided.size,
    featured: featured.size,
    builtAt: new Date().toISOString(),
    elapsedMs: Date.now() - startedAt,
  }
  await writeFile(join(outDir, 'categories.json'), `${JSON.stringify(categories, null, 2)}\n`, 'utf8')
  await writeFile(join(outDir, 'counts.json'), `${JSON.stringify(counts, null, 2)}\n`, 'utf8')
  log(`stage 2 done: rows=${written} categories=${categories.length} elapsed=${counts.elapsedMs}ms`)
  return counts
}

async function verifyLive(options, outDir) {
  const counts = JSON.parse(await readFile(join(outDir, 'counts.json'), 'utf8'))
  const pace = createPacer(Math.max(1, Math.floor(options.rps / 2)))
  const total = await readTotal(options.base, pace)
  const problems = []
  if (total !== counts.apiTotal) problems.push(`total ${counts.apiTotal} -> ${total}`)
  for (const [key, expected] of Object.entries(counts.byCategory)) {
    const actual = await readTotal(options.base, pace, key)
    if (actual !== expected) problems.push(`${key} ${expected} -> ${actual}`)
  }
  if (problems.length > 0) {
    log(`live catalog changed since the last fetch:\n  ${problems.join('\n  ')}`)
    process.exitCode = 2
    return
  }
  log(`live catalog matches the staged snapshot (total=${total})`)
}

async function main() {
  const options = parseArgs(process.argv.slice(2))
  if (options.help) {
    log('usage: fetch-catalog.mjs [--out <dir>] [--refresh] [--verify-live] [--concurrency N] [--rps N] [--page-size N] [--limit-pages N]')
    return
  }
  const outDir = resolve(options.out)
  await mkdir(outDir, { recursive: true })

  if (options.verifyLive) {
    await verifyLive(options, outDir)
    return
  }
  const meta = await fetchRaw(options, outDir)
  if (meta.failedPages > 0 && options.limitPages === 0) {
    log(`refusing to build from an incomplete fetch (${meta.failedPages} failed pages); re-run to fill them`)
    process.exitCode = 1
    return
  }
  const counts = await buildRows(outDir, meta)
  if (options.limitPages === 0) {
    // The upstream list is sorted by a live score and grows while a crawl runs,
    // so exact equality is not reachable; the gate is the drift window. A
    // shortfall beyond it means pages were missed and another pass is needed.
    const floor = counts.apiTotal - options.tolerance
    if (counts.recordsWritten < floor) {
      log(`staged ${counts.recordsWritten} unique rows; the API reported ${counts.apiTotal} and the drift window is ±${options.tolerance}. Run another pass (--pass p2) to close the gap.`)
      process.exitCode = 1
    } else {
      log(`staged ${counts.recordsWritten} unique rows against an API total of ${counts.apiTotal} (drift window ±${options.tolerance})`)
    }
  }
}

main().catch((error) => {
  log(`fatal: ${error.stack ?? error.message}`)
  process.exitCode = 1
})
