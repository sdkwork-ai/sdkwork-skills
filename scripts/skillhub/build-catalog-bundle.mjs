#!/usr/bin/env node
/**
 * Build the portable skills catalog bundle.
 *
 * The bundle is what a gateway release ships so a deploy can initialize the
 * marketplace completely: the schema baseline, the deterministic seed profile,
 * and the mirrored SkillHub catalog as one gzipped NDJSON shard. A database that
 * only ran migrations and seeds holds nine packages; the shard is what makes
 * `/admin/skill` show the whole market.
 *
 *   node scripts/skillhub/build-catalog-bundle.mjs [--out <dir>] [--source <dir>] [--no-shard]
 *
 * Output layout:
 *   <out>/files/index.json                 build manifest (rows, bytes, sha256)
 *   <out>/files/skills.ndjson.gz           the catalog shard
 *   <out>/files/categories.json, counts.json
 *   <out>/files/0001_skills_baseline.sql
 *   <out>/files/database.manifest.json
 *   <out>/files/seeds/*.sql
 *   <out>/catalog.manifest.json            bundle manifest
 */
import { createHash } from 'node:crypto'
import { createReadStream, createWriteStream } from 'node:fs'
import { copyFile, mkdir, readFile, readdir, rm, stat, writeFile } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { fileURLToPath } from 'node:url'
import { createGzip } from 'node:zlib'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..')

/**
 * Parse the options this script understands.
 * @param {string[]} argv - arguments after the script name.
 * @returns {{out: string, source: string, shard: boolean}} resolved options.
 */
export function parseBundleArgs(argv) {
  const options = {
    out: join(root, 'dist', 'skills-catalog'),
    source: process.env.SDKMORK_SKILLS_CATALOG_SOURCE ?? join(root, 'var', 'skillhub-catalog'),
    shard: true,
  }
  const rest = [...argv]
  while (rest.length > 0) {
    const flag = rest.shift()
    const value = () => {
      const next = rest.shift()
      if (next === undefined) throw new Error(`${flag} expects a value`)
      return next
    }
    switch (flag) {
      case '--out': options.out = resolve(value()); break
      case '--source': options.source = resolve(value()); break
      case '--no-shard': options.shard = false; break
      case '--help': options.help = true; break
      default: throw new Error(`unknown flag "${flag}"`)
    }
  }
  return options
}

/** Copy one file, naming the source in a failure. */
async function copy(from, to) {
  try {
    await copyFile(from, to)
  } catch (error) {
    throw new Error(`cannot stage ${from}: ${error instanceof Error ? error.message : String(error)}`)
  }
}

/** Count rows in an NDJSON file without loading it. */
async function countRows(path) {
  let lines = 0
  let trailingNewline = true
  await pipeline(
    createReadStream(path, { encoding: 'utf8' }),
    async function* (source) {
      for await (const chunk of source) {
        lines += (chunk.match(/\n/g) ?? []).length
        trailingNewline = chunk.endsWith('\n')
      }
    },
  )
  return trailingNewline ? lines : lines + 1
}

/** SHA-256 of a file, streamed. */
async function sha256(path) {
  const hash = createHash('sha256')
  await pipeline(createReadStream(path), async function* (source) {
    for await (const chunk of source) hash.update(chunk)
  })
  return hash.digest('hex')
}

/**
 * Build the bundle.
 * @param {{out: string, source: string, shard: boolean}} options - parsed options.
 * @returns {Promise<object>} the bundle manifest.
 */
export async function buildBundle(options) {
  const log = message => process.stderr.write(`[skills-catalog] ${message}\n`)
  await rm(options.out, { recursive: true, force: true })
  await mkdir(join(options.out, 'files', 'seeds'), { recursive: true })

  await copy(join(root, 'database', 'ddl', 'baseline', 'postgres', '0001_skills_baseline.sql'), join(options.out, 'files', '0001_skills_baseline.sql'))
  await copy(join(root, 'database', 'manifest.json'), join(options.out, 'files', 'database.manifest.json'))
  const seeds = (await readdir(join(root, 'database', 'seeds', 'common'))).filter(name => name.endsWith('.sql')).sort()
  for (const seed of seeds) {
    await copy(join(root, 'database', 'seeds', 'common', seed), join(options.out, 'files', 'seeds', seed))
  }

  const catalogPath = join(options.source, 'skills.ndjson')
  let shard
  if (options.shard) {
    log(`sharding ${catalogPath}`)
    const compressed = join(options.out, 'files', 'skills.ndjson.gz')
    await pipeline(createReadStream(catalogPath), createGzip({ level: 9 }), createWriteStream(compressed))
    const rows = await countRows(catalogPath)
    const rawBytes = (await stat(catalogPath)).size
    const digest = await sha256(compressed)
    shard = { path: 'skills.ndjson.gz', compression: 'gzip', encoding: 'ndjson', rows, bytes: rawBytes, sha256: digest }
    log(`shard: ${rows} rows, ${rawBytes} bytes raw`)
  }
  for (const name of ['categories.json', 'counts.json']) {
    await copy(join(options.source, name), join(options.out, 'files', name))
  }
  // The catalog's newest schema migration travels with the shard: a release
  // image re-registers it so an older deployment gains the market columns.
  // The packaged migrations are LF, and the module records their content hash;
  // a CRLF checkout would fail the boot checksum gate, so normalize the copy.
  const migration = await readFile(
    join(root, 'database', 'migrations', 'postgres', '0006_skills_market_snapshot.up.sql'),
    'utf8',
  )
  await writeFile(
    join(options.out, 'files', '0006_skills_market_snapshot.up.sql'),
    migration.replace(/\r\n/g, '\n'),
  )

  const module = JSON.parse(await readFile(join(root, 'database', 'manifest.json'), 'utf8'))
  await writeFile(join(options.out, 'files', 'index.json'), `${JSON.stringify({
    kind: 'sdkwork.skills-catalog',
    version: 1,
    shards: shard === undefined ? [] : [shard],
  }, null, 2)}\n`)
  const manifest = {
    kind: 'sdkwork.skills-catalog-bundle',
    contractVersion: module.contractVersion,
    rows: shard?.rows ?? 0,
    compressedBytes: shard === undefined ? 0 : (await stat(join(options.out, 'files', 'skills.ndjson.gz'))).size,
    rawBytes: shard?.bytes ?? 0,
    sha256: shard?.sha256 ?? '',
    builtAt: new Date().toISOString(),
  }
  await writeFile(join(options.out, 'catalog.manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`)
  log(`bundle ready at ${options.out}`)
  return manifest
}

if (process.argv[1] !== undefined && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const options = parseBundleArgs(process.argv.slice(2))
  if (options.help === true) {
    process.stdout.write('usage: build-catalog-bundle.mjs [--out <dir>] [--source <dir>] [--no-shard]\n')
  } else {
    try {
      const manifest = await buildBundle(options)
      process.stdout.write(`${JSON.stringify(manifest, null, 2)}\n`)
    } catch (error) {
      process.stderr.write(`[skills-catalog] error: ${error instanceof Error ? error.message : String(error)}\n`)
      process.exitCode = 1
    }
  }
}
