import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { classifyUpstream, parseCheckArgs, recordSnapshot } from '../scripts/skillhub/check-upstream.mjs'

test('parseCheckArgs defaults to the staged catalog and rejects bad flags', () => {
  const options = parseCheckArgs([])
  assert.equal(options.tolerance, 400)
  assert.equal(options.record, false)
  assert.equal(parseCheckArgs(['--record', '--json']).record, true)
  assert.equal(parseCheckArgs(['--tolerance', '0']).tolerance, 0)
  assert.throws(() => parseCheckArgs(['--tolerance', '-1']), /integer/)
  assert.throws(() => parseCheckArgs(['--bogus']), /unknown flag/)
})

test('classifyUpstream calls a total inside the tolerance unchanged', () => {
  const counts = { recordsWritten: 1000, apiTotal: 1010 }
  assert.equal(classifyUpstream({ counts, upstreamTotal: 1400 }).state, 'unchanged')
  assert.equal(classifyUpstream({ counts, upstreamTotal: 1410 }).state, 'drifted')
})

test('classifyUpstream reports growth and shrinkage with the size', () => {
  const counts = { recordsWritten: 1000, apiTotal: 1000 }
  const grew = classifyUpstream({ counts, upstreamTotal: 1500, tolerance: 10 })
  assert.equal(grew.state, 'drifted')
  assert.equal(grew.delta, 500)
  assert.match(grew.reason, /grew by 500/)
  const shrank = classifyUpstream({ counts, upstreamTotal: 500, tolerance: 10 })
  assert.match(shrank.reason, /shrank by 500/)
})

test('a flat total with new revisions still counts as drift', () => {
  // The crawl saw 1000 of 1200 reported rows; upstream now reports 1050, which is
  // inside the crawl's own gap but 50 rows beyond what was staged.
  const counts = { recordsWritten: 1000, apiTotal: 1200 }
  const verdict = classifyUpstream({ counts, upstreamTotal: 1050, tolerance: 400 })
  assert.equal(verdict.state, 'unchanged')
  assert.equal(classifyUpstream({ counts, upstreamTotal: 1050, tolerance: 10 }).state, 'drifted')
})

test('recordSnapshot appends, bounds, and writes atomically', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'check-upstream-'))
  try {
    const path = join(dir, 'history.json')
    for (let index = 0; index < 205; index += 1) {
      await recordSnapshot(path, { at: new Date().toISOString(), upstreamTotal: index, state: 'unchanged' })
    }
    const history = JSON.parse(await readFile(path, 'utf8'))
    assert.equal(history.version, 1)
    assert.equal(history.snapshots.length, 200)
    assert.equal(history.snapshots.at(-1).upstreamTotal, 204)
  } finally {
    await rm(dir, { recursive: true, force: true })
  }
})

test('recordSnapshot tolerates a missing history file', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'check-upstream-'))
  try {
    const path = join(dir, 'history.json')
    await writeFile(path, 'not json', 'utf8')
    await recordSnapshot(path, { upstreamTotal: 1, state: 'unchanged' })
    assert.equal(JSON.parse(await readFile(path, 'utf8')).snapshots.length, 1)
  } finally {
    await rm(dir, { recursive: true, force: true })
  }
})
