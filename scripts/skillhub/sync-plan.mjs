/**
 * Pure helpers for the SkillHub catalog sync tool: argument parsing, pass
 * naming, and the staged-vs-database-vs-upstream verdict. Kept free of I/O so
 * the CLI's decisions are testable without a network or a database.
 * @module scripts/skillhub/sync-plan
 */

/** Allowed drift between the live upstream total and the staged rows. */
export const DEFAULT_TOLERANCE = 400

/** Commands the tool understands. */
export const COMMANDS = ['status', 'update', 'init', 'bootstrap']

/**
 * Parse the tool's argv.
 * @param {string[]} argv - arguments after the script name.
 * @returns {{command: string, options: object}} parsed command and options.
 * @throws {Error} on an unknown command, unknown flag, or bad numeric value.
 */
export function parseSyncArgs(argv) {
  const options = {
    dir: 'var/skillhub-catalog',
    databaseUrl: undefined,
    schema: undefined,
    rps: 2,
    pages: 0,
    pass: undefined,
    tolerance: DEFAULT_TOLERANCE,
    json: false,
    remoteUrl: undefined,
    catalogBundle: false,
    live: true,
    fetch: true,
    load: true,
    check: true,
    baseUrl: 'https://api.skillhub.cn',
    reset: false,
    keepPasses: 2,
  }
  const rest = [...argv]
  let command = 'update'
  if (rest[0] !== undefined && !rest[0].startsWith('-')) {
    command = rest.shift()
    if (!COMMANDS.includes(command)) throw new Error(`unknown command "${command}" (expected ${COMMANDS.join(' | ')})`)
  }
  const numeric = (flag, value, minimum) => {
    const parsed = Number(value)
    if (!Number.isInteger(parsed) || parsed < minimum) throw new Error(`${flag} expects an integer >= ${minimum}`)
    return parsed
  }
  while (rest.length > 0) {
    const flag = rest.shift()
    const value = () => {
      const next = rest.shift()
      if (next === undefined) throw new Error(`${flag} expects a value`)
      return next
    }
    switch (flag) {
      case '--dir': options.dir = value(); break
      case '--database-url': options.databaseUrl = value(); break
      case '--schema': options.schema = value(); break
      case '--rps': options.rps = numeric(flag, value(), 1); break
      case '--pages': options.pages = numeric(flag, value(), 1); break
      case '--pass': options.pass = value(); break
      case '--tolerance': options.tolerance = numeric(flag, value(), 0); break
      case '--json': options.json = true; break
      case '--no-live': options.live = false; break
      case '--catalog-bundle': options.catalogBundle = true; break
      case '--remote-url': options.remoteUrl = value(); break
      case '--skip-fetch': options.fetch = false; break
      case '--skip-load': options.load = false; break
      case '--skip-check': options.check = false; break
      case '--base-url': options.baseUrl = value(); break
      case '--reset': options.reset = true; break
      // pnpm forwards the argument separator it was given; it is not an option.
      case '--': break
      case '--keep-passes': options.keepPasses = numeric(flag, value(), 1); break
      case '--help': options.help = true; break
      default: throw new Error(`unknown flag "${flag}"`)
    }
  }
  return { command, options }
}

/**
 * Numeric rank of a pass name (`p3` → 3); 0 for anything unrecognised.
 * @param {string} name - pass directory name.
 * @returns {number} rank.
 */
export function passRank(name) {
  const match = /^p(\d+)$/.exec(String(name ?? ''))
  return match === null ? 0 : Number(match[1])
}

/**
 * Name of the next crawl pass: one past the highest existing pass.
 * @param {Iterable<string>} names - existing pass directory names.
 * @returns {string} the next pass name.
 */
export function nextPassName(names) {
  let highest = 0
  for (const name of names) highest = Math.max(highest, passRank(name))
  return `p${highest + 1}`
}

/**
 * Compare the staged crawl, the database, and (optionally) the live upstream
 * total, and decide whether the mirror is aligned.
 *
 * The staged rows are the load contract; the upstream total may exceed them by
 * the drift window (records without a slug, and the list moving while a crawl
 * runs), so it never fails the verdict on its own.
 * @param {object} input - staged counts, database counts, live total.
 * @returns {{aligned: boolean, problems: string[], lines: string[], staged: object, db: object}} the verdict.
 */
export function summarize({ staged, db, upstreamTotal, tolerance = DEFAULT_TOLERANCE }) {
  const problems = []
  const expect = (equals, name, wanted, actual) => {
    if (wanted !== actual) problems.push(`${name}: staged ${wanted} / database ${actual}`)
    return equals
  }
  expect(true, 'packages', staged.recordsWritten, db.packages)
  expect(true, 'skills', staged.recordsWritten, db.skills)
  expect(true, 'release artifacts', staged.installable, db.artifacts)
  expect(true, 'category bindings', staged.categoryLinks, db.bindings)
  if (staged.apiTotal - staged.recordsWritten > tolerance) {
    problems.push(`crawl shortfall: staged ${staged.recordsWritten} of ${staged.apiTotal} reported (tolerance ${tolerance})`)
  }
  if (typeof upstreamTotal === 'number' && upstreamTotal - staged.recordsWritten > tolerance) {
    problems.push(`upstream moved: ${upstreamTotal} published, staged ${staged.recordsWritten} (tolerance ${tolerance})`)
  }
  const lines = [
    `upstream   ${upstreamTotal === undefined ? 'unknown (offline)' : upstreamTotal}`,
    `staged     ${staged.recordsWritten} unique of ${staged.apiTotal} reported`
      + ` (${staged.installable} installable, ${staged.categoryLinks} bindings, ${staged.categoryCount} categories)`,
    `database   ${db.packages} packages / ${db.skills} skills / ${db.artifacts} artifacts`
      + ` / ${db.bindings} bindings / ${db.categories} categories`,
    `verdict    ${problems.length === 0 ? 'ALIGNED' : `DRIFT — ${problems.length} issue(s)`}`,
  ]
  return { aligned: problems.length === 0, problems, lines, staged, db }
}
