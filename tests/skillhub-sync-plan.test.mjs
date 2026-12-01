import test from 'node:test'
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { nextPassName, parseSyncArgs, passRank, summarize } from '../scripts/skillhub/sync-plan.mjs'
import { parseBundleArgs } from '../scripts/skillhub/build-catalog-bundle.mjs'

test('parseBundleArgs defaults to the dist bundle and rejects unknown flags', () => {
  const options = parseBundleArgs([])
  assert.ok(options.out.endsWith('skills-catalog'))
  assert.equal(options.shard, true)
  assert.equal(parseBundleArgs(['--no-shard']).shard, false)
  assert.equal(parseBundleArgs(['--out', 'x', '--source', 'y']).source, resolve(process.cwd(), 'y'))
  assert.throws(() => parseBundleArgs(['--bogus']), /unknown flag/)
})

test('parseSyncArgs defaults to a full update', () => {
  const { command, options } = parseSyncArgs([])
  assert.equal(command, 'update')
  assert.equal(options.dir, 'var/skillhub-catalog')
  assert.equal(options.pages, 0)
  assert.equal(options.keepPasses, 2)
  assert.equal(options.check, true)
})

test('parseSyncArgs reads a command and typed flags', () => {
  const { command, options } = parseSyncArgs([
    'status', '--json', '--no-live', '--tolerance', '12', '--schema', 's1', '--keep-passes', '3',
  ])
  assert.equal(command, 'status')
  assert.equal(options.json, true)
  assert.equal(options.live, false)
  assert.equal(options.tolerance, 12)
  assert.equal(options.schema, 's1')
  assert.equal(options.keepPasses, 3)
})

test('parseSyncArgs ignores the pnpm argument separator', () => {
  const { command, options } = parseSyncArgs(['status', '--', '--no-live'])
  assert.equal(command, 'status')
  assert.equal(options.live, false)
})

test('bootstrap is a command with the same options as update', () => {
  const { command, options } = parseSyncArgs(['bootstrap', '--tolerance', '0'])
  assert.equal(command, 'bootstrap')
  assert.equal(options.tolerance, 0)
})

test('parseSyncArgs accepts the remote gateway probe', () => {
  const { options } = parseSyncArgs(['status', '--remote-url', 'https://api.example', '--no-live'])
  assert.equal(options.remoteUrl, 'https://api.example')
  assert.equal(options.live, false)
})

test('parseSyncArgs rejects an unknown command, flag, and bad numbers', () => {
  assert.throws(() => parseSyncArgs(['deploy']), /unknown command/)
  assert.throws(() => parseSyncArgs(['status', '--nope']), /unknown flag/)
  assert.throws(() => parseSyncArgs(['update', '--pages', 'zero']), /integer/)
  assert.throws(() => parseSyncArgs(['update', '--rps']), /expects a value/)
})

test('passes are ranked numerically and the next name goes past the highest', () => {
  assert.equal(passRank('p1'), 1)
  assert.equal(passRank('p12'), 12)
  assert.equal(passRank('junk'), 0)
  assert.equal(nextPassName([]), 'p1')
  assert.equal(nextPassName(['p1', 'p2']), 'p3')
  // A lexicographic max would have answered p9 here.
  assert.equal(nextPassName(['p2', 'p10']), 'p11')
})

const staged = { recordsWritten: 100, installable: 90, categoryLinks: 120, categoryCount: 9, apiTotal: 105 }
const db = { packages: 100, skills: 100, artifacts: 90, bindings: 120, categories: 9 }

test('summarize reports alignment when the database holds the staged rows', () => {
  const verdict = summarize({ staged, db, upstreamTotal: 120 })
  assert.equal(verdict.aligned, true)
  assert.deepEqual(verdict.problems, [])
  assert.match(verdict.lines.join('\n'), /ALIGNED/)
})

test('summarize names every dataset that disagrees', () => {
  const verdict = summarize({
    staged,
    db: { ...db, artifacts: 0, bindings: 1 },
    upstreamTotal: 120,
  })
  assert.equal(verdict.aligned, false)
  assert.ok(verdict.problems.some(problem => problem.startsWith('release artifacts')))
  assert.ok(verdict.problems.some(problem => problem.startsWith('category bindings')))
})

test('summarize allows drift inside the window and fails beyond it', () => {
  const inside = summarize({ staged, db, upstreamTotal: 100 + 400 })
  assert.equal(inside.aligned, true)
  const outside = summarize({ staged, db, upstreamTotal: 100 + 401 })
  assert.equal(outside.aligned, false)
  assert.ok(outside.problems.some(problem => problem.startsWith('upstream moved')))
  // A crawl that read fewer rows than the list reported is a shortfall too.
  const shortfall = summarize({ ...{ staged: { ...staged, apiTotal: 1_000 }, db, upstreamTotal: undefined } })
  assert.equal(shortfall.aligned, false)
  assert.ok(shortfall.problems.some(problem => problem.startsWith('crawl shortfall')))
})
