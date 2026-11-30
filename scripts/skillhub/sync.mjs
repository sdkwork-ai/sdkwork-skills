#!/usr/bin/env node
/**
 * One-command catalog synchronization: fetch → load → dataset audit.
 *
 * `--init` additionally applies the database baseline and the repository seed
 * profile first, which is the regression path for "a fresh database holds the
 * aligned SkillHub datasets". The staged catalog under `var/skillhub-catalog`
 * is reused, so `--skip-fetch` re-runs the load and audit without the network.
 *
 * Usage:
 *   node scripts/skillhub/sync.mjs                 # fetch + load + check
 *   node scripts/skillhub/sync.mjs --init          # baseline + seeds + load + check
 *   node scripts/skillhub/sync.mjs --skip-fetch    # load + check from the stage
 *   node scripts/skillhub/sync.mjs --reset         # replace the mirror rows
 */
import { spawnSync } from 'node:child_process'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..')
const args = process.argv.slice(2)
const option = (name, fallback) => {
  const index = args.indexOf(name)
  return index >= 0 && args[index + 1] !== undefined ? args[index + 1] : fallback
}
const flag = name => args.includes(name)

const out = resolve(option('--dir', join(repo, 'var', 'skillhub-catalog')))
const rps = option('--rps', '2')
const pass = option('--pass', 'p1')
const reset = flag('--reset')
const init = flag('--init')
const deploy = flag('--deploy')
const skipFetch = flag('--skip-fetch')
const databaseArgs = []
for (const name of ['--schema', '--database-url']) {
  const value = option(name, undefined)
  if (value !== undefined) databaseArgs.push(name, value)
}

function run(label, command, commandArgs) {
  process.stderr.write(`[catalog] ${label}\n`)
  const result = spawnSync(command, commandArgs, { cwd: repo, stdio: 'inherit', env: process.env })
  if (result.error !== undefined) throw result.error
  if (result.status !== 0) {
    process.stderr.write(`[catalog] ${label} failed with exit code ${result.status}\n`)
    process.exit(result.status ?? 1)
  }
}

const node = process.execPath
const cargo = process.platform === 'win32' ? 'cargo.exe' : 'cargo'

if (!skipFetch) {
  run('fetch SkillHub catalog', node, [join(repo, 'scripts', 'skillhub', 'fetch-catalog.mjs'), '--out', out, '--pass', pass, '--rps', rps, ...(flag('--refresh') ? ['--refresh'] : [])])
}

const syncArgs = ['run', '-q', '-p', 'sdkwork-skills-catalog-sync', '--', ...databaseArgs]
if (init) {
  run('initialize schema, seeds and mirror', cargo, [...syncArgs, 'init', '--dir', out, ...(reset ? ['--reset'] : [])])
} else {
  // `--migrate` upgrades a database created from an older baseline before the
  // load writes the market snapshot columns and the release artifacts.
  run('migrate schema and load mirror', cargo, [...syncArgs, 'load', '--dir', out, '--migrate', ...(reset ? ['--reset'] : [])])
  run('audit datasets', cargo, [...syncArgs, 'check', '--dir', out])
  if (deploy) run('report admin visibility', cargo, [...syncArgs, 'probe'])
}
process.stderr.write('[catalog] catalog synchronization complete\n')
