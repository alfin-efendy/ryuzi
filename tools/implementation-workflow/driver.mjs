#!/usr/bin/env node
// Drive one stretch of an initialized implementation run. Only workers use AI.
import { execFile } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { cp, rm } from 'node:fs/promises'
import { dirname, isAbsolute, resolve } from 'node:path'
import { parseArgs, promisify } from 'node:util'
import { setTimeout as wait } from 'node:timers/promises'

const { values } = parseArgs({ options: {
  config: { type: 'string' }, once: { type: 'boolean' }, again: { type: 'boolean' }, 'dry-run': { type: 'boolean' },
} })
if (!values.config) throw new Error('Usage: node driver.mjs --config file.json [--dry-run] [--once] [--again]')
const read = file => readFileSync(file, 'utf8')
const slash = path => path.replaceAll('\\', '/')
const A = JSON.parse(read(values.config).replace(/^\uFEFF/, ''))
const log = message => console.error(new Date().toISOString(), message)
const claudeModel = 'claude-opus-5-5'
const positive = n => Number.isSafeInteger(n) && n > 0

const text = value => typeof value === 'string' && value.trim() !== ''
// A path lands inside double quotes in a shell command and in a brief.
const plainPath = value => text(value) && !/["`$\r\n]/.test(value) && !/\\$/.test(value) && /^([\\/]|[A-Za-z]:[\\/])/.test(value)
const numbers = value => value === undefined || (Array.isArray(value) && value.every(nn => /^\d{2,}$/.test(String(nn))))
for (const key of ['repo', 'skillDir', 'worktrees', 'targets', 'buildSeed', 'testRoots', 'stock', 'reference']) {
  if (!plainPath(A[key]) || !isAbsolute(A[key])) throw new Error('Expected absolute path for ' + key)
  A[key] = slash(resolve(A[key]))
}
if (A.run !== undefined && !/^[a-z0-9][a-z0-9-]*$/.test(A.run)) throw new Error('Invalid run')
if (![A.onlyTickets, A.top, A.ui].every(numbers)) throw new Error('Expected ticket numbers like "02"')
if (!text(A.standards) || !text(A.testCommand) || !A.testCommand.includes('{base}') || /[\r\n]/.test(A.testCommand)) {
  throw new Error('Provide standards and a single ticket testCommand with {base}')
}
if (![A.writers ?? 8, A.cap ?? 8, ...['implementer', 'verifier', 'decider'].map(k => A.minutes?.[k] ?? 60)].every(positive)) {
  throw new Error('Expected positive integer cap, writers and minutes per role')
}
// What a writer's brief names as off limits: checkouts it never writes or runs git in, and private folders it never reads.
const FORBIDDEN = { git: A.forbidden?.git ?? [], read: A.forbidden?.read ?? [] }
if ((A.forbidden !== undefined && (A.forbidden === null || typeof A.forbidden !== 'object' || Array.isArray(A.forbidden) || !Object.keys(A.forbidden).every(key => key in FORBIDDEN))) ||
    !Object.values(FORBIDDEN).every(list => Array.isArray(list) && list.every(item => text(item) && !/[\r\n]/.test(item)))) {
  throw new Error('Expected forbidden.git and forbidden.read as lists of paths')
}

// ---- pass selection ---------------------------------------------------------
const DEFAULTS = {
  low: {
    implementer: { backend: 'ryuzi', model: 'anthropic::claude-opus-5-5', effort: 'medium' },
    verifier: { backend: 'codex', model: 'gpt-6.2-sol', effort: 'high' },
  },
  medium: {
    implementer: { backend: 'codex', model: 'gpt-6.2-sol', effort: 'high' },
    verifier: { backend: 'claude', model: claudeModel, effort: 'high' },
  },
  high: {
    implementer: { backend: 'claude', model: claudeModel, effort: 'high' },
    verifier: { backend: 'codex', model: 'gpt-6.3-astra', effort: 'high' },
  },
}
const ROWS = Object.keys(DEFAULTS)
const ROLES = ['implementer', 'verifier']
const TOP = (A.top || []).map(String)
const rowOf = nn => (A.rowByTicket || {})[nn] || (TOP.includes(nn) ? 'high' : facts(nn).risk || 'medium')
const passFor = (row, role) => {
  const base = DEFAULTS[row][role]
  const custom = ((A.passes || {})[row] || {})[role] || {}
  // A backend-only override needs a model that belongs to the new backend.
  const backend = custom.backend || base.backend
  const model = backend === base.backend ? base.model
    : backend === 'claude' ? claudeModel
    : backend === 'ryuzi' ? DEFAULTS.low.implementer.model : DEFAULTS.medium.implementer.model
  return { ...base, model, ...custom }
}
const selected = (nn, role) => passFor(rowOf(nn), role)

const object = value => value !== null && typeof value === 'object' && !Array.isArray(value)
const keysOnly = (value, keys) => object(value) && Object.keys(value).every(key => keys.includes(key))
if ((A.passes !== undefined && !keysOnly(A.passes, ROWS)) ||
    (A.rowByTicket !== undefined && (!object(A.rowByTicket) ||
      !Object.entries(A.rowByTicket).every(([nn, row]) => /^\d{2,}$/.test(nn) && ROWS.includes(row))))) {
  throw new Error('driver: passes uses low, medium and high rows; rowByTicket maps ticket numbers like "06" to those rows')
}
const allBackends = []
for (const row of ROWS) {
  const config = (A.passes || {})[row]
  if (config !== undefined && !keysOnly(config, ROLES)) throw new Error(`driver: passes.${row} takes implementer and verifier`)
  for (const role of ROLES) {
    const custom = config && config[role]
    const { backend, model, effort } = passFor(row, role)
    if ((custom !== undefined && !keysOnly(custom, ['backend', 'model', 'effort'])) ||
        !['claude', 'ryuzi', 'codex'].includes(backend) || !text(model) || !text(effort) ||
        !(backend === 'claude' ? /^\S{1,100}$/ : /^[A-Za-z0-9][A-Za-z0-9_.:/@+-]{0,149}$/).test(model) ||
        !/^[a-z][a-z0-9-]{0,19}$/.test(effort)) {
      throw new Error(`driver: invalid backend, model or effort for passes.${row}.${role}`)
    }
    allBackends.push(backend)
  }
  const backend = passFor(row, 'implementer').backend
  if (backend === passFor(row, 'verifier').backend) {
    throw new Error(`driver: passes.${row} uses ${backend} for both passes; implementer and verifier must use different backends`)
  }
}
for (const name of new Set([...allBackends, 'claude'])) {
  const prefix = A.launchers?.[name]
  if (!Array.isArray(prefix) || !prefix.length || !prefix.every(text)) throw new Error('Expected command array for ' + name)
}
if (allBackends.includes('ryuzi') && !/^[A-Za-z0-9._@-]{1,64}$/.test(A.ryuziAccount || '')) throw new Error('Invalid ryuziAccount')
const { skillDir: SKILL_DIR, reference: REFERENCE, worktrees: WORKTREES } = A
const SKILLS_DIR = slash(dirname(SKILL_DIR))
const harnessRoot = slash(dirname(A.stock))
const cli = [process.execPath, SKILL_DIR + '/scripts/run.mjs', '-C', A.repo, ...(A.run ? ['--run', A.run] : [])]

const fullSha = value => typeof value === 'string' && /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(value)
// drive supplies the worktree base only during implementation. The integration
// tip can advance while we work and must never replace that base in a review.
const bases = new Map()
const reportedHeads = new Map()
const baseOf = t => t.base || bases.get(t.nn)
const ticketTest = t => A.testCommand.replaceAll('{base}', baseOf(t))
const leaf = path => path.replace(/[\\/]+$/, '').split(/[\\/]/).pop()
const target = path => `${A.targets}/${leaf(path)}`
// The ticket test (tmp/run-ticket-test.ps1) uses the same short root: <first word>-<NN>.
const shortLeaf = name => { const m = /^([a-z0-9]+)-.*-(\d{2,})$/.exec(name); return m ? `${m[1]}-${m[2]}` : name }
const testRoot = t => `${A.testRoots}/${shortLeaf(leaf(t.worktree))}`
const caseDir = t => `${A.stock}/${P.spec_id.split('-')[0]}-${t.nn}`
const worktreeFor = nn => `${WORKTREES}/${P.spec_id}-${nn}`
// Before the first open line the plan is unknown (a status line taken while
// recovering from an unread open has none): no worktree is matched then.
const atWorktree = t => Boolean(P) && Boolean(t.worktree) && t.worktree.replace(/\\/g, '/') === worktreeFor(t.nn)
const STANDARDS = A.standards.replace(/\s+/g, ' ').trim().slice(0, 600)
const UI = (A.ui || []).map(String)
const ATTEMPTS = 2

// ---- what the script keeps for its result ----------------------------------

const count = { implementers: 0, verifiers: 0, deciders: 0 }
const left = new Map()  // tickets this run leaves to the orchestrator, with why
const decided = []      // each decision on a question: {nn, action, ruling | reason}
const unsaved = []      // documents returned inline, to be saved under their path
const carried = new Map() // the same documents by ticket, for the next brief
const tries = new Map()
let halted = null
let S = null            // the run as the last line had it
let P = null            // what stays the same: paths, names, the test command

const clip = (value, most = 600) => {
  const line = String(value || '').replace(/\s+/g, ' ').trim()
  return line.length > most ? `${line.slice(0, most - 3)}...` : line
}
const halt = (reason, said) => {
  if (halted) return
  halted = { reason, said: said || [] }
  log(`stopping: ${reason}`)
}
const again = key => {
  const n = (tries.get(key) || 0) + 1
  tries.set(key, n)
  return n < ATTEMPTS
}
const leave = (nn, why, more) => {
  if (left.has(nn)) return
  log(nn + ': ' + why)
  left.set(nn, { why, ...more })
}

// ---- briefs ------------------------------------------------------------------
// The lines of SKILL.md's two templates, filled in. Pointers, not content.

const q = path => (/\s/.test(path) ? `"${path}"` : path)
const absolute = path => slash(isAbsolute(path) ? path : A.repo + '/' + path)
const runFolder = () => absolute(P.run)
const facts = nn => P.tickets.find(ticket => ticket.nn === nn) || { nn, file: '', covers: [], risk: '' }
const isUi = ticket => UI.includes(ticket.nn) || ticket.covers.some(id => /^S\d/i.test(String(id)))
const brief = (lines, more) => [lines.filter(line => line !== '').join('\n'), ...more.filter(part => part !== '')].join('\n\n')

// A, B or C, as a brief lists them.
const listed = items => items.length > 1 ? items.slice(0, -1).join(', ') + ' or ' + items.at(-1) : items[0]
const writerBounds = (t, verifier) => [
  'These limits override any conflicting instructions in the referenced files.',
  `Write only in ${absolute(t.worktree)}, ${target(t.worktree)}, ${testRoot(t)}, ${harnessRoot}/build and ${harnessRoot}/fx-target/docs-check` +
    (verifier ? `, plus ${runFolder()}/reviews for your verdict.` : '.'),
  records.has(t.nn)
    ? `This ticket records the comparator. You may also write in ${caseDir(t)}. Read ${A.stock}/TASK-HEADER.md and run cases with ${harness(t)} ...`
    : 'This ticket does not record the comparator.',
  `Run git only in this worktree on its current ticket branch ${P.branch}--${t.nn}. Never switch or change another branch, push, use git stash, reset, amend or rewrite history.`,
  `Never write or run git in ${FORBIDDEN.git.length ? listed(FORBIDDEN.git) : 'another checkout'}. ` +
    `Never read credential files${FORBIDDEN.read.length ? ', ' + listed(FORBIDDEN.read) : ' or private worker profiles'}.`,
  `Read the comparator only in single files under ${REFERENCE}. Never search the whole folder. Use forward slashes in shell paths.`,
  'Stop only processes you started. Open no window.',
  'Run the entire test command below from this worktree with a timeout of at least 30 minutes (1800000 ms). If a foreground call is capped sooner, run it in the background and poll until it ends. Wait for completion.',
].join('\n')

// Why this implementer is not the first in the worktree, and what it reads.
const takeOver = (t, first) => {
  const round = `round ${t.round}`
  const held = carried.get(t.nn)
  const report = held && held.report ? 'the report under "Report" below'
    : q(t.report ? `${runFolder()}/${t.report}` : `${absolute(t.worktree)}/.agent-work/report.md`)
  const why = []
  if (t.after === 'merge-conflict' || t.after === 'merge-red') {
    const problem = t.after === 'merge-red'
      ? `red merge (see ${q(`${runFolder()}/${t.log}`)}), reproduce the failure with a failing test before fixing it`
      : 'merge conflict, resolve it and test the resolution'
    why.push(`You are the verifier repairing a ${problem}. Run git merge --no-edit ${S.tip} in your ticket worktree. Resolve conflicts, run the ticket tests, commit with ${P.spec_id}/${t.nn} in the body and report the new head for scoped verification.`)
  }
  if (t.after === 'replanned') why.push(`${round}, the ticket was approved again with a new text: read it anew`)
  if (!why.length && first) return ''
  if (!why.length) return `${report}, if it exists; the implementer before you did not finish: look at what the worktree holds before you go on`
  return `${report}; ${why.join('; ')}`
}

const implementerBrief = (t, first) => {
  const ticket = facts(t.nn)
  const over = takeOver(t, first)
  const held = carried.get(t.nn)
  return brief([
    `You implement ticket ${t.nn} of ${P.spec_id}. You have a fresh context: this brief and the files it names are all you get.`,
    writerBounds(t, false),
    'Scope: this brief and the files it names are your whole task; do the work yourself, and read no workflow skill the brief does not name.',
    `Read ${q(`${SKILL_DIR}/references/implementer.md`)} first and follow it.`,
    `Test first: ${q(`${SKILLS_DIR}/test-driven-development/SKILL.md`)}, for every criterion.`,
    `Root cause: ${q(`${SKILLS_DIR}/root-cause-analysis/SKILL.md`)}, when a check fails for a reason you cannot explain.`,
    `Ticket: ${q(`${P.dir}/${ticket.file}`)}   Spec: ${q(P.spec)} (ids: ${ticket.covers.join(', ') || 'none'})   Binding constraints: ${q(`${P.dir}/${P.epic}`)}`,
    P.notes ? `Notes: ${q(`${runFolder()}/notes.md`)}` : '',
    isUi(ticket) ? `UI: ${q(`${SKILLS_DIR}/frontend-slicing/SKILL.md`)}, pictures to .agent-work/screens/ in your worktree` : '',
    `Worktree: ${q(absolute(t.worktree))}`,
    `Start commit: ${baseOf(t)}. For the integration merge in implementer.md, run git merge --no-edit ${S.tip} on your ticket branch.`,
    over ? `Take over: ${over}` : '',
    `Test command: ${ticketTest(t)}`,
    `Commit your changes yourself with ${P.spec_id}/${t.nn} in the commit body. Report the full final git rev-parse HEAD from a clean worktree.`,
    'Report: follow implementer.md for the report file and reply, including when the host refuses the file.',
  ], [
    // A ruling is the orchestrator's, or its decider's (marked [decider]): on
    // a question an implementer here stopped with, or made before the ticket began.
    t.ruling ? `Ruling (the orchestrator, or its decider where marked [decider], decided this for the ticket; follow it as you follow the ticket): ${t.ruling}` : '',
    outsideBrief('implementer'),
    over && held && held.report ? `Report (the file tool of the implementer before you refused its file):\n\n${held.report}` : '',
    over && held && held.verdict && !t.earlier ? `Verdict (the reviewer's file tool refused its file):\n\n${held.verdict}` : '',
  ])
}

const verdictPath = (nn, head) => `${runFolder()}/reviews/${nn}-${head.slice(0, 7)}-verdict.md`
const verifierBrief = (t, retry) => {
  const ticket = facts(t.nn)
  const held = carried.get(t.nn) || {}
  const earlier = t.earlier ? q(`${runFolder()}/${t.earlier}`) : held.verdict ? 'the verdict below' : ''
  return brief([
    `You verify ticket ${t.nn} of ${P.spec_id} in a fresh context. Work in the ticket worktree ${q(absolute(t.worktree))} on its current branch. No sub-agents.`,
    writerBounds(t, true),
    'This brief and the files it names are your whole task. Do the work yourself.',
    `First review using ${q(`${SKILLS_DIR}/reviewing-changes/SKILL.md`)} and ${q(`${SKILL_DIR}/references/ticket-review.md`)}. Their read-only and no-suite rules apply to this inspection only. This brief governs fixes, testing, verdict and reply.`,
    retry ? `Resume after a ruling. Read the earlier verdict and .agent-work/report.md, check HEAD against ${t.head} and inspect the ticket diff from ${baseOf(t)} to HEAD.`
      : `Review package: ${q(`${runFolder()}/${t.package}`)}. Check that git rev-parse HEAD is ${t.head} before starting.`,
    `Ticket: ${q(`${P.dir}/${ticket.file}`)}   Spec: ${q(P.spec)}   Binding constraints: ${q(`${P.dir}/${P.epic}`)}`,
    `Standards: ${STANDARDS}`,
    P.notes ? `Notes: ${q(`${runFolder()}/notes.md`)}` : '',
    isUi(ticket) ? `UI: ${q(`${SKILLS_DIR}/frontend-slicing/references/review.md`)}` : '',
    earlier ? `Scoped re-review of: ${earlier}. Check the resolution and any breakage it introduces.` : '',
    t.ruling ? `Binding ruling from the orchestrator (or its decider, where marked [decider]): ${t.ruling}` : '',
    `Then fix every finding yourself or reject it with evidence. For each fix first write and run a test that fails on the defect, then fix and rerun it. Follow ${q(`${SKILLS_DIR}/test-driven-development/SKILL.md`)}.`,
    `Run the ticket test command: ${ticketTest(t)}`,
    `Commit changes with ${P.spec_id}/${t.nn} in the commit body. Leave a clean tree. Check your final diff and git rev-parse HEAD.`,
    'Approve only when the suite passes and nothing remains unresolved. For a red suite, a decision or anything unsettled, return changes needed. Do not guess.',
    `Write ${q(verdictPath(t.nn, '<head7>'))} replacing <head7> with the first seven characters of your FINAL head.`,
    'Choose one verdict and fill in remaining issue counts in these opening lines:',
    'Verdict: approved|changes needed (<n> breaks, <n> gaps, <n> polish)',
    `Ticket: ${t.nn} at <full final commit sha>`,
    'Then ## Found and fixed (each finding, fix and failing then passing test), ## Rejected (each reason), ## Left (open findings, decisions and failures). Include criterion evidence and suite result.',
    'Append the final head, tests and verdict path to .agent-work/report.md in the worktree, including the question if blocked. Keep the original report and never commit .agent-work.',
  ], [
    outsideBrief('verifier'),
    held.report ? `Previous report:\n\n${held.report}` : '',
    earlier && !t.earlier ? `Earlier verdict:\n\n${held.verdict}` : '',
  ])
}

// ---- outside workers -----------------------------------------------------------
const outsideBrief = role => {
  const reply = role === 'implementer'
    ? 'Reply with the five lines of implementer.md, followed by the whole report only if writing it was refused.'
    : 'Reply with the first two verdict lines, then "Changed: yes" if you committed changes or "Changed: no", then "File: <absolute verdict path>". If writing was refused, use "File: none" and append the whole verdict after these four lines.'
  return `${reply} Use the full commit id. This TASK.md is ignored. Never commit it.`
}
// At most one decider ruling per ticket in a stretch, and two in the run:
// past that, a ticket asking again is the orchestrator's.
const DECIDER_STRETCH = 1
const DECIDER_RUN = 2
const ruledHere = new Map()

const deciderBrief = (t, stop) => {
  const ticket = facts(t.nn)
  const wt = absolute(t.worktree)
  const verifier = stop.role === 'verifier'
  const paper = verifier ? 'Verdict' : 'Report'
  const reader = verifier ? 'the verifier does in its one extra pass' : 'the next implementer in this worktree does'
  return brief([
    `You decide one open question of ticket ${t.nn} of ${P.spec_id}, in a fresh context: this prompt and the files it names are all you get.`,
    'Read only: change no file, run no build, no test and no git command that writes, and start no agent.',
    verifier ? 'What stopped: its verifier returned changes needed and cannot go on without a decision. Its verdict says what is open under ## Left.'
      : `What stopped: its implementer replied ${stop.outcome}. Its words: ${clip(stop.question, 600) || 'none'}`,
    stop.file ? `${paper}: ${q(stop.file)}` : '',
    verifier ? `The verifier's notes: ${q(`${wt}/.agent-work/report.md`)}` : '',
    `Ticket: ${q(absolute(`${P.dir}/${ticket.file}`))}   Spec: ${q(absolute(P.spec))}   Epic (binding constraints): ${q(absolute(`${P.dir}/${P.epic}`))}`,
    `Ledger of the run (its ruling lines are the run's earlier rulings): ${q(`${runFolder()}/ledger.md`)}`,
    P.notes ? `Notes of the run: ${q(`${runFolder()}/notes.md`)}` : '',
    `Decision records: ${q(absolute('docs/adr'))}   Recordings: ${q(absolute('tests/fixtures'))}`,
    `The ticket's worktree, to read: ${q(wt)}`,
    `The comparator's source, to read: ${q(REFERENCE)}. Search single files there, never the whole folder: a search over the whole folder never ends.`,
    'Your authority:',
    '- Ryuzi is a one-to-one rewrite of the comparator, Claude Code build 2.1.337. The only intended difference is access through any Provider. Open behaviour follows the comparator.',
    '- Accepted ADRs and the recordings in tests/fixtures bind.',
    "- Escalate any decision about another spec's ticket. These escalation rules take priority even when a source suggests an answer.",
    '- Rule only when the answer follows from the spec, the epic, an accepted ADR, a recording, the comparator\'s source or an earlier ruling of this run.',
    '- Escalate when the answer needs a new or amended ADR, a new deliberate difference from the comparator, a change to the approved spec or tickets (a new ticket, moved scope, a changed acceptance criterion beyond reading it), anything about pushing, credentials, accounts or quota, or evidence nobody has and the ticket cannot record itself.',
    '- An environment failure (a tool or permission refused, a missing folder, a test red at the start commit for a reason outside the ticket) is never yours to rule: escalate and name the cause.' +
      (stop.outcome === 'cannot-build' ? ' This stop is cannot-build: judge its stated cause first, and rule only when the cause is a question about what the ticket asks.' : ''),
    '- Where these sources do not settle it, escalate. Do not guess.',
  ], [
    stop.text ? `${paper} (its writer's file tool refused the file, so it is here):\n\n${stop.text}` : '',
    'Reply with exactly one JSON object with keys action, ruling, why, cost_if_wrong and escalate_reason. Use empty strings for unused fields. No Markdown.',
    `Reply with action "rule" or "escalate". To rule: ruling says what ${reader}, in words it can follow without this prompt (at most 350 characters); ` +
      'why names the source that settles it: file and section, ADR number, recording, comparator file and line, or the earlier ruling (at most 200 characters); ' +
      'cost_if_wrong says what is lost if the ruling is wrong (at most 150 characters). ' +
      'To escalate: escalate_reason says what the orchestrator must decide and why it is beyond the rules above (at most 300 characters).',
  ])
}

// What run.mjs keeps of a record's text: one line, without what reads as a
// credential in a URL (its withoutCredentials, here until nothing changes).
const credentialFree = line => {
  let before = null
  while (before !== line) {
    before = line
    line = line.replace(/\b((?:https?|ftps?):\/\/)[^\s/@]*@/gi, '$1')
      .replace(/\b([a-z][a-z0-9+.-]*:\/\/[^\s/@:]*):[^\s/@]*@/gi, '$1@')
      .replace(/(^|[\s/"'=(])[^\s/@:"'=(]+:[^\s/@"']+@/g, '$1')
  }
  return line.trim()
}
// Clip after redaction. A cut through a surrogate pair would otherwise
// change in transit to run.mjs and fail the echo check after a successful write.
const prose = (value, most) => {
  const line = credentialFree(value.replace(/[\u0000-\u001f\u007f]/g, ' ').replace(/'/g, '’'))
  return clip(line, most).replace(/[\uD800-\uDFFF]/gu, '')
}
const rulingLine = reply => {
  const ruling = prose(reply.ruling, 350)
  const why = prose(reply.why, 200)
  const cost = prose(reply.cost_if_wrong, 150)
  return ruling && why && cost ? `[decider] ${ruling} Why: ${why} Cost if wrong: ${cost}` : ''
}

const exec = promisify(execFile)
async function command([file, ...args], options = {}) {
  try {
    const { stdout, stderr } = await exec(file, args, { windowsHide: true, maxBuffer: 8 << 20, cwd: A.repo, ...options })
    return { exit: 0, stdout, stderr }
  } catch (error) {
    if (!Number.isInteger(error.code)) throw error
    return { exit: error.code, stdout: error.stdout, stderr: error.stderr }
  }
}

async function git(path, ...args) {
  const r = await command(['git', '-C', path, ...args])
  if (r.exit) throw new Error(r.stderr || r.stdout)
  return r.stdout.trim()
}

// The caller holds the ledger queue. A busy refusal precedes any writes.
async function ledger(...args) {
  log(args.join(' '))
  for (let attempt = 0; ; attempt++) {
    const r = await command([...cli, ...args])
    if (r.exit !== 1 || !/another run command is already running/.test(r.stdout + r.stderr)) return r
    if (attempt >= 12) throw new Error('Another run command still holds the ledger')
    log('ledger busy, retry ' + (attempt + 1))
    await wait(Math.min(250 * 2 ** attempt, 5000))
  }
}

// FNV-1a, 32 bits, as run.mjs closes its line.
const sum = line => {
  let hash = 0x811c9dc5
  for (let i = 0; i < line.length; i++) {
    hash ^= line.charCodeAt(i)
    hash = Math.imul(hash, 0x01000193)
  }
  return (hash >>> 0).toString(16).padStart(8, '0')
}

// Commands run one at a time, in the order they were asked for: the ledger
// has one writer, and merges are serial.
let turn = Promise.resolve()
const inTurn = work => {
  const mine = turn.then(work)
  turn = mine.then(() => {}, () => {})
  return mine
}

const at = (line, nn) => ((line && line.tickets) || []).find(t => t.nn === nn) || null

// Refusals a step answers itself: they stop nothing.
const SOFT = ['step', 'pending', 'head', 'verdict', 'no-verdict', 'open']

// A line that arrived whole is the run's state now. It is taken in the same
// step that calls what it stops: nobody reads a state that says "stop" before
// the stop was called with what the command said.
const take = line => {
  if (line.phase) S = line
  if (line.plan) P = line.plan
  for (const t of line.tickets || []) {
    if (atWorktree(t)) t.worktree = worktreeFor(t.nn)
    if (fullSha(t.base)) bases.set(t.nn, t.base)
    if (t.step === 'review' && fullSha(t.head)) reportedHeads.set(t.nn, t.head)
  }
  return line
}

// Whether a line stops the run. A conflict and a red merge are rounds. The
// command that met the stop says why in its own words: they go with it.
const stopAt = line => {
  const nn = take(line).nn || ''
  if (line.exit === 6) halt('git refused a write: the host does not allow it', line.said)
  else if (line.exit === 5) halt(`the suite is red after merging ${nn}, and that merge is already on a remote: its fix merges before anything else`, line.said)
  else if (line.halt) halt(line.halt, line.exit ? line.said : [])
  else if (line.exit === 0 || line.exit === 3 || line.exit === 4 || (line.exit === 1 && SOFT.includes(line.why))) return line
  else if (line.exit === 1 && line.why === 'busy') halt('another run command holds the ledger: an earlier command of this run that has not ended, or someone else at work on it', line.said)
  else halt(`"drive ${line.did}${nn ? ` ${nn}` : ''}" was refused (exit ${line.exit})`, line.said)
  return line
}

async function checked(action) {
  const words = action.split(' ')
  const result = await ledger('drive', ...words, '--seal', sum(action))
  try {
    const { sum: given, ...line } = JSON.parse(result.stdout)
    if (line.v === 1 && line.exit === result.exit && Array.isArray(line.said) &&
        line.did === words[0] && (!line.nn || line.nn === words[1]) && sum(JSON.stringify(line)) === given) {
      return stopAt(line)
    }
  } catch { /* Read the ledger to learn what ran. */ }
  log('No checked reply to drive ' + action + ': ' + clip(result.stderr))
  return null
}

async function state() {
  for (let i = 0; i < 3; i++) {
    const line = await checked('status')
    if (line?.phase) return line
  }
  throw new Error('Cannot read drive status')
}

const drive = action => inTurn(async () => {
  const line = await checked(action)
  if (line) return line
  const now = await state()
  return { ...now, reread: true }
})


// A step's own command. When its reply could not be read and the state read
// after it shows the ticket where it was, the command did not run: once more,
// rather than the agent's work again.
const record = async (action, nn, step) => {
  const line = await drive(action)
  const now = line.reread ? at(line, nn) : null
  return now && now.step === step && !now.interrupted ? drive(action) : line
}

// Where the ledger has a ticket after a command: in the line when it carries
// the run, in the last state read otherwise. Not there: merged, or parked.
const stands = (line, nn) => at(line && line.tickets ? line : S, nn)

// What a line means for its step, beyond the state it carries: true when the
// step did what it was for. What stops the run was called in the turn.
const taken = (line, nn) => {
  if (line.reread) return false
  if (line.exit === 0) return true
  if (line.exit === 3 || line.exit === 4) {
    log(`${nn}: ${line.exit === 3 ? 'a merge conflict' : 'a red merge'}; checking whether the verifier has its extra pass left`)
    return false
  }
  if (line.exit === 1 && line.why === 'step') {
    if (!again(`${nn}:stale`)) leave(nn, 'the ledger and this run disagreed twice about its step', { said: line.said })
  }
  // A merge that was cut off (`pending`): the run finishes it first, then
  // this step comes again.
  return false
}
const echoOf = event => {
  const at = event.indexOf(' -- ')
  return at < 0 ? event.replace(/--(head|agent) /g, '$1=') : `${event.slice(0, at).replace(/--(head|agent) /g, '$1=')}${event.slice(at)}`
}

const appendEvents = (nn, events) => inTurn(async () => {
  for (const event of events) {
    const split = event.indexOf(' -- ')
    const args = split < 0 ? event.split(' ') : [...event.slice(0, split).split(' '), '--', event.slice(split + 4)]
    const r = await ledger('record', nn, ...args)
    if (r.exit || !r.stdout.split(/\r?\n/).some(row => row.endsWith(' ' + nn + ' ' + echoOf(event)))) {
      halt('Could not confirm record for ' + nn + '. Check the ledger before resuming', [clip(r.stderr || r.stdout)])
      await state()
      return false
    }
  }
  return (await state()).exit === 0
})


// A process naming the ticket may be a writer left over from a prior stretch.
// Pass search terms through the environment, never in the query's command line.
async function checkBusy(t) {
  const names = [leaf(t.worktree), testRoot(t)].map(s => s.toLowerCase())
  let output
  if (process.platform === 'win32') {
    const query = `
      $ErrorActionPreference = 'Stop'
      $names = $env:DRIVER_PATHS -split ';'
      foreach ($p in Get-CimInstance Win32_Process) {
        if ($p.ProcessId -in @($PID, [int]$env:DRIVER_PID) -or !$p.CommandLine) { continue }
        $line = $p.CommandLine.Replace('\\','/').ToLowerInvariant()
        if ($line.Contains('window-watch.ps1')) { continue }
        foreach ($name in $names) {
          if ($line.Contains($name)) { "BUSY: $($p.ProcessId)"; break }
        }
      }`
    const r = await command(['pwsh', '-NoProfile', '-NonInteractive', '-Command', query],
      { env: { ...process.env, DRIVER_PID: String(process.pid), DRIVER_PATHS: names.join(';') } })
    if (r.exit) throw new Error('Cannot check busy processes: ' + r.stderr)
    output = r.stdout
  } else {
    const r = await command(['ps', '-axww', '-o', 'pid=,args='])
    if (r.exit) throw new Error('Cannot check busy processes: ' + r.stderr)
    output = r.stdout.split('\n').flatMap(line => {
      const pid = Number(line.trim().split(/\s+/)[0])
      return pid !== process.pid && !line.includes('window-watch.ps1') && names.some(s => line.toLowerCase().includes(s))
        ? ['BUSY: ' + pid] : []
    }).join('\n')
  }
  const busy = output.match(/^BUSY: \d+\s*$/m)
  if (busy) throw new Error('a process still names its worktree, build folder or test root (' + busy[0].trim() + ')')
}

const records = new Set()
const harness = t => 'pwsh -NoProfile -File ' + harnessRoot + '/tmp/stock-run.ps1 -Dir ' + caseDir(t)
const out = A.repo + '/.agent-work/workers'
async function prepare(t) {
  await checkBusy(t)
  const wt = t.worktree
  if (await git(wt, 'branch', '--show-current') !== P.branch + '--' + t.nn) throw new Error('Wrong ticket branch')
  if (await git(wt, 'ls-files', '--', 'TASK.md')) throw new Error('TASK.md is tracked')
  const exclude = await git(wt, 'rev-parse', '--path-format=absolute', '--git-path', 'info/exclude')
  mkdirSync(dirname(exclude), { recursive: true })
  if (!existsSync(exclude) || !/^\/TASK\.md$/m.test(read(exclude))) appendFileSync(exclude, '\n/TASK.md\n')
  for (const path of [testRoot(t), out, runFolder() + '/reports', runFolder() + '/reviews']) mkdirSync(path, { recursive: true })
  if (/recording|recorded|harness/i.test(read(absolute(P.dir) + '/' + facts(t.nn).file))) {
    records.add(t.nn)
    if (!existsSync(caseDir(t))) await cp(A.stock + '/template', caseDir(t), { recursive: true })
  }
  if (!existsSync(target(wt))) await cp(A.buildSeed, target(wt), { recursive: true, preserveTimestamps: true })
}

function launcher(role, pass, t, tag) {
  const { backend, model, effort } = pass
  const wt = t.worktree
  const args = [...A.launchers[backend], '-Dir', wt, '-Name', tag, '-Out', out, '-Model', model,
    '-Effort', effort, '-Minutes', String(A.minutes?.[role] ?? 60)]
  if (role === 'decider') return args
  args.push('-Target', target(wt), '-TestRoot', testRoot(t))
  if (backend === 'codex') args.push('-Cli', 'codex', '-Write')
  if (backend === 'ryuzi') {
    const reads = [runFolder(), SKILLS_DIR, absolute(P.dir), A.stock + '/template', REFERENCE]
    const writes = role === 'verifier' ? [wt, runFolder() + '/reviews'] : [wt]
    if (records.has(t.nn)) writes.push(caseDir(t))
    args.push('-Profile', 'default', '-Account', A.ryuziAccount, '-Yolo', '-ReadDirs', reads.join(';'),
      '-ReadFiles', absolute(P.spec) + ';' + A.stock + '/TASK-HEADER.md', '-AllowTools', 'Bash(' + harness(t) + ' *)',
      '-WriteDirs', writes.join(';'), '-TestCommand', ticketTest(t), '-GitWrite', '-MergeRefs', S.tip)
  }
  return args
}

// A model may put words before its reply, end lines with CRLF or blanks, put a
// commit id or a path in backticks, or fence its JSON. The reply's own lines
// are read where they begin; what they say is checked as strictly as before.
const unticked = value => value.replace(/^`([^`]*)`/, '$1')
function parseReply(role, nn, message) {
  if (role === 'decider') {
    try { return JSON.parse(message) } catch { /* The object inside a fence or after words. */ }
    const start = message.indexOf('{')
    if (start < 0) throw new Error('Invalid decider reply: no JSON object')
    return JSON.parse(message.slice(start, message.lastIndexOf('}') + 1))
  }
  const all = message.split(/\r?\n/).map(line => line.trimEnd())
  const opening = role === 'implementer' ? /^Outcome: (ready-for-review|needs-decision|cannot-build)$/
    : /^Verdict: (approved|changes needed) \((\d+) breaks, (\d+) gaps, (\d+) polish\)$/
  const lines = all.slice(Math.max(0, all.findIndex(line => opening.test(line))))
  const ticketHead = line => line?.match(new RegExp('^Ticket: ' + nn + ' at `?([a-f0-9]+)\\b'))?.[1]
  if (role === 'implementer') {
    const outcome = lines[0].match(opening)?.[1]
    const head = ticketHead(lines[1]) || lines[1]?.match(/^Head:\s*`?([a-f0-9]+)\b/)?.[1]
    if (!outcome || !/^(Head|Ticket):/.test(lines[1]) || !/^Checks:/.test(lines[2]) ||
        !/^Report:/.test(lines[3]) || !/^Concerns:/.test(lines[4]) || (outcome === 'ready-for-review' && !fullSha(head))) {
      throw new Error('Invalid implementer reply')
    }
    const report = lines.findIndex((line, i) => i >= 5 && /^# Report/.test(line))
    return { outcome, head, checks: lines[2].slice(7).trim(), report: unticked(lines[3].slice(7).trim()),
      concerns: lines[4].slice(9).trim(), report_text: report < 0 ? '' : lines.slice(report).join('\n') }
  }
  const verdict = lines[0].match(opening)
  const head = ticketHead(lines[1])
  if (!verdict || !fullSha(head) || !/^Changed: (yes|no)$/.test(lines[2]) || !/^File: .+/.test(lines[3])) {
    throw new Error('Invalid verifier reply')
  }
  const file = unticked(lines[3].slice(6).trim())
  return { verdict: verdict[1], head, breaks: Number(verdict[2]), gaps: Number(verdict[3]), polish: Number(verdict[4]),
    changed: lines[2] === 'Changed: yes', file: file === 'none' ? '' : file, text: lines.slice(4).join('\n') }
}

let serial = 0
async function launch(role, pass, t, task) {
  const tag = [P.spec_id, t.nn, role, Date.now(), process.pid, ++serial].join('-')
  const path = t.worktree + '/TASK.md'
  const file = out + '/' + tag
  log(t.nn + ': ' + role + ' on ' + pass.backend)
  if (existsSync(path)) unlinkSync(path)
  writeFileSync(path, task + '\n', { flag: 'wx' })
  count[role + 's']++
  try {
    const r = await command(launcher(role, pass, t, tag))
    writeFileSync(file + '.launcher.txt', r.stdout + r.stderr)
    const first = r.stdout.trim().split(/\r?\n/)[0]
    // As the script had it: a worker failed when its launcher did not run it, says TIMEOUT, STALLED or
    // "not started", or left no reply to read. The CLI's own exit code alone fails nothing.
    if (r.exit || !/\bexit \S/.test(first) || /TIMEOUT|STALLED|not started/i.test(first)) {
      throw new Error(clip(first || r.stderr || 'launcher failed'))
    }
    if (!/\bexit 0\b/.test(first)) log(t.nn + ': the ' + role + ' CLI ended with "' + clip(first, 200) + '"; its reply is read')
    const message = existsSync(file + '.md') && read(file + '.md').trim()
    if (!message) throw new Error('missing final message')
    return parseReply(role, t.nn, message)
  } finally {
    if (existsSync(path)) unlinkSync(path)
  }
}

async function worker(role, pass, t, brief, first, extra) {
  const wt = t.worktree
  try {
    await prepare(t)
    const initial = await git(wt, 'rev-parse', 'HEAD')
    if (role === 'verifier' && initial !== t.head) throw new Error('HEAD moved since the report')
    const clean = async () => !(await git(wt, 'status', '--porcelain'))
    const safe = !extra && await clean()
    for (let attempt = 0; ; attempt++) {
      if (halted) throw new Error('Run halted before dispatch')
      try {
        const reply = await launch(role, pass, t, brief(first && !attempt))
        if (reply.head && reply.head !== await git(wt, 'rev-parse', 'HEAD')) throw new Error('Worker reported the wrong HEAD')
        return reply
      } catch (error) {
        if (attempt || !safe || initial !== await git(wt, 'rev-parse', 'HEAD') || !await clean()) throw error
        log(t.nn + ': ' + clip(error.message) + ', retrying once')
        await prepare(t)
      }
    }
  } catch (error) {
    leave(t.nn, role + ': ' + clip(error.message) + '. Inspect the worktree before resuming')
  }
}

const ledgerLines = () => read(runFolder() + '/ledger.md').split(/\r?\n/)
const deciderRulings = nn => inTurn(() => {
  try {
    return ledgerLines().filter(line => /^- \S+ \d+ ruling -- \[decider\] /.test(line) && line.split(' ')[2] === nn).length
  } catch { return null }
})

// The question is in the ledger (an asked line). Returns {ruled: true} when a
// ruling was recorded and the ticket goes on, else {reason} for its left item.
const decide = async (t, stop) => {
  const nn = t.nn
  const escalate = reason => {
    decided.push({ nn, action: 'escalate', reason })
    log(`${nn}: ${stop.outcome} from its ${stop.role} escalated to the orchestrator: ${reason}`)
    return { reason }
  }
  if (halted) return escalate('the run stopped before the decider was asked')
  if ((ruledHere.get(nn) || 0) >= DECIDER_STRETCH) return escalate('the decider already ruled on this ticket in this stretch, and it asks again')
  const earlier = await deciderRulings(nn)
  if (earlier === null) return escalate('could not count the decider\'s earlier rulings on this ticket in the ledger')
  if (earlier >= DECIDER_RUN) return escalate(`the decider has ruled on this ticket ${earlier} times in this run, its most`)
  let reply
  try {
    reply = await launch('decider', { backend: 'claude', model: claudeModel, effort: 'high' }, t, deciderBrief(t, stop))
  } catch (error) { return escalate('the decider gave no usable reply: ' + clip(error.message)) }
  if (!reply || !['rule', 'escalate'].includes(reply.action)) return escalate('the decider gave no usable reply')
  if (reply.action === 'escalate') return escalate(`the decider escalated: ${clip(reply.escalate_reason, 400) || 'it gave no reason'}`)
  if (![reply.ruling, reply.why, reply.cost_if_wrong].every(text)) return escalate('the decider ruled without a ruling, a why and a cost if wrong')
  const ruling = rulingLine(reply)
  if (!ruling) return escalate('a required part of the ruling was empty after cleaning the text')
  if (!await appendEvents(nn, [`ruling -- ${ruling}`])) {
    decided.push({ nn, action: 'rule', ruling, recorded: false })
    log(`${nn}: the decider ruled, and the ruling was not confirmed in the ledger: ${clip(ruling, 300)}`)
    return { reason: `the decider ruled, and this run could not confirm the ruling in the ledger: look for it there, else record ${nn} ruling -- ${ruling}` }
  }
  ruledHere.set(nn, (ruledHere.get(nn) || 0) + 1)
  decided.push({ nn, action: 'rule', ruling })
  log(`${nn}: the decider ruled on the ${stop.outcome} of its ${stop.role}: ${clip(ruling, 300)}`)
  return { ruled: true }
}

// ---- the steps -----------------------------------------------------------------

const built = new Set()   // tickets that got an implementer from this run
const waiting = (nn, outcome) => `its implementer stopped with ${outcome}: rule on it (record ${nn} ruling -- <what, why, cost if wrong>) or park it, then start the workflow again`

// A verifier can consume a fix-round without spending the extra pass.
// Persist the distinction in started --agent. drive status omits the agent,
// so recover the starts of in-flight tickets on reopening the run.
const producers = new Map()
const usedExtra = nn => (producers.get(nn) || '').includes('-extra-')
const verifierId = (nn, kind) => `verifier-${selected(nn, 'verifier').backend}-${kind}`
// Who started each ticket in flight is read from the ledger as well. A ticket
// whose last start is another agent's (the orchestrator's own worker), with no
// report or question since, may have that writer at work in its worktree; so
// may one whose review of the current head another agent started. Neither gets
// a writer from this workflow: `handsOff` holds why, and stepOf leaves it.
// Ledger steps that start no writer (a merge, a round, a park) still go on.
const handsOff = new Map()
const ours = agent => agent === 'workflow' || /^verifier-(claude|ryuzi|codex)-[a-z-]+$/.test(agent)
const restoreProducers = tickets => {
  const active = tickets.filter(t => !t.main)
  if (!active.length) return
  const lines = ledgerLines()
  const kv = (line, key) => (line.match(new RegExp(` ${key}=(\\S+)`)) || [])[1] || ''
  for (const { nn, round, step, head: current } of active) {
    const events = lines.filter(line => line.startsWith('- ') && line.split(' ')[2] === nn)
    const named = name => events.filter(line => line.split(' ')[3] === name)
    const lastEvent = name => named(name).pop() || ''
    const base = kv(lastEvent('worktree-added'), 'base')
    const head = kv(lastEvent('reported'), 'head')
    if (fullSha(base) && !bases.has(nn)) bases.set(nn, base)
    if (fullSha(head) && !reportedHeads.has(nn)) reportedHeads.set(nn, head)
    const last = lastEvent('started')
    if (!last) return halt(`could not recover the recorded start of ticket ${nn}`)
    const starter = kv(last, 'agent')
    const answered = events.slice(events.indexOf(last) + 1).some(line => ['reported', 'asked'].includes(line.split(' ')[3]))
    if (!ours(starter) && !answered) {
      handsOff.set(nn, `it was started by ${starter || 'an agent the ledger does not name'}, not by this workflow, and has no report since: that writer may still be at work in its worktree`)
    }
    const reviewer = step === 'review' && current ? named('review-started').filter(line => kv(line, 'head') === current).pop() : ''
    if (reviewer && !ours(kv(reviewer, 'agent'))) {
      handsOff.set(nn, `its review of ${current.slice(0, 7)} was started by ${kv(reviewer, 'agent') || 'an agent the ledger does not name'}, not by this workflow: that reviewer may still be at work in its worktree`)
    }
    if (!round || !starter.startsWith('verifier-')) continue
    const match = starter.match(/^(verifier-(claude|ryuzi|codex)-(?:fix|extra-(?:ruling|merge|fix)))$/)
    if (!match || match[2] !== selected(nn, 'verifier').backend) {
      handsOff.set(nn, `its recorded verifier ${starter} does not match the configured verifier backend ${selected(nn, 'verifier').backend}`)
      continue
    }
    producers.set(nn, match[1])
  }
}

const park = async (t, reason) => {
  if (await appendEvents(t.nn, [`parked -- ${reason}`])) log(`${t.nn}: parked, ${reason}`)
}

const implement = async (t, repair = false) => {
  // The first in its worktree: the ticket was not under way when this run
  // opened, so this run started it, and no implementer of this run was there.
  const first = !before.active.has(t.nn) && !built.has(t.nn)
  built.add(t.nn)
  const pass = selected(t.nn, repair ? 'verifier' : 'implementer')
  const reply = await worker('implementer', pass, t, isFirst => implementerBrief(t, isFirst), first, repair)
  if (left.has(t.nn)) return
  if (repair && (!reply || reply.outcome !== 'ready-for-review' || !fullSha(reply.head))) {
    return park(t, 'extra merge repair did not produce a ready head')
  }
  if (reply.outcome !== 'ready-for-review') {
    const inline = text(reply.report_text) ? reply.report_text : ''
    if (inline) unsaved.push({ path: `${runFolder()}/reports/${t.nn}-${reply.outcome}.md`, text: inline })
    log(`${t.nn}: ${reply.outcome}`)
    // The ledger holds the question, so that no workflow starts an
    // implementer there before it is answered. Where it does not, the
    // result says so.
    const line = await record(`ask ${t.nn} ${reply.outcome}`, t.nn, 'implement')
    const now = stands(line, t.nn)
    // A question the ledger holds goes to the decider first. A ruling leaves
    // the ticket at implement with it, and the loop starts the next implementer.
    const decision = now && now.step === 'answer' ? await decide(t, {
      role: 'implementer', outcome: reply.outcome, question: reply.concerns, text: inline,
      file: inline ? '' : plainPath(reply.report) ? reply.report : `${absolute(t.worktree)}/.agent-work/report.md`,
    }) : null
    if (decision && decision.ruled) {
      // The next implementer takes over before the orchestrator can save
      // an inline report. Give it the same report the decider saw.
      if (inline) carried.set(t.nn, { ...carried.get(t.nn), report: inline })
      return
    }
    leave(t.nn, waiting(t.nn, reply.outcome), {
      outcome: reply.outcome, question: clip(reply.concerns), ...(text(reply.report) ? { report: clip(reply.report, 300) } : {}),
      ...(decision ? { decider: decision.reason } : {}),
    })
    log(`${t.nn}: ${reply.outcome}; it waits for the orchestrator`)
    if (now && now.step === 'implement' && left.get(t.nn).outcome) left.get(t.nn).unrecorded = 'question'
    return
  }
  const head = reply.head
  if (!fullSha(head)) return leave(t.nn, 'its implementer reported no full commit id', { reply: clip(head, 200) })
  const line = await record(`report ${t.nn} --head ${head}`, t.nn, 'implement')
  if (line.exit === 1 && line.why === 'head') {
    if (repair) return park(t, 'extra merge repair reported the wrong head')
    return leave(t.nn, 'HEAD moved before the report. Inspect the worktree before resuming', { head, said: line.said })
  }
  // The ledger says whether the report is in it, whatever became of the reply.
  const now = stands(line, t.nn)
  const there = Boolean(now && now.step !== 'implement' && now.head === head)
  // A report in the reply stands in for the file. Where run.mjs found the
  // file (its line says so), the file is the report.
  const report = text(reply.report_text) && line.report !== true ? reply.report_text : ''
  if (report) unsaved.push({ path: `${runFolder()}/reports/${t.nn}-${there ? now.head : head}.md`, text: report })
  if (there) {
    carried.set(t.nn, { ...(carried.get(t.nn) || {}), report })
    return
  }
  // It is not. The ledger moved on without this run: the step is read again.
  // Anything else is not for an agent to do again: the head goes back.
  if (line.exit === 1 && line.why === 'step') taken(line, t.nn)
  else leave(t.nn, `its implementer reported ${head}, and this run did not see that report reach the ledger: when status shows none at that head, record it as step 4.2 says; the next workflow has it reviewed`, { unrecorded: 'report', head })
}

const askVerifier = async t => {
  const file = t.earlier || t.lacks
  const why = `its verifier needs a decision: read the verdict, record ${t.nn} ruling -- <answer>, then restart for the one extra pass`
  const more = { outcome: 'needs-decision', ...(file ? { file: `${runFolder()}/${file}` } : {}) }
  // Asked in an earlier stretch: the orchestrator's.
  if (t.step === 'answer') return leave(t.nn, why, more)
  const line = await record(`ask ${t.nn} needs-decision`, t.nn, 'implement')
  const now = stands(line, t.nn)
  const asked = Boolean(now && now.step === 'answer')
  // A question the ledger holds goes to the decider first. A ruling leaves
  // the ticket at implement after its fix-round, and stepOf gives the verifier
  // its one extra pass. A verdict that came in a reply (lacks) is pasted.
  const decision = asked ? await decide(t, {
    role: 'verifier', outcome: 'needs-decision',
    file: t.earlier ? `${runFolder()}/${t.earlier}` : '', text: t.earlier ? '' : (carried.get(t.nn) || {}).verdict || '',
  }) : null
  if (decision && decision.ruled) return
  leave(t.nn, why, { ...more, ...(decision ? { decider: decision.reason } : {}) })
  if (!asked) left.get(t.nn).unrecorded = 'question'
}

// A changed head must replace the old report before its verdict can count.
// A ruled retry already has its findings, round and fresh start.
const reportVerified = async (t, head, retry) => {
  const nn = t.nn
  if (!retry) {
    // record refuses a sixth fix-round, and a refused record stops the run.
    if ((t.round || 0) >= P.rounds) {
      leave(nn, `its verifier committed fixes at ${head}, and the ticket has used its ${P.rounds} rounds: nothing was recorded; park it or rule on it`, { head, file: verdictPath(nn, head) })
      return false
    }
    const producer = verifierId(nn, usedExtra(nn) ? 'extra-fix' : 'fix')
    if (!await appendEvents(nn, [
      `review-findings --head ${t.head}`,
      `fix-round -- verifier fixes in reviews/${nn}-${head.slice(0, 7)}-verdict.md`,
      `started --agent ${producer}`,
    ])) return false
    producers.set(nn, producer)
  }
  const line = await record(`report ${nn} --head ${head}`, nn, 'implement')
  const now = stands(line, nn)
  if (!now || now.step !== 'review' || now.head !== head || !now.package) {
    leave(nn, 'could not confirm the verifier report and package at its final head', { unrecorded: 'report', head, file: verdictPath(nn, head) })
    return false
  }
  return true
}

const verify = async (t, retry = false) => {
  const nn = t.nn
  if (usedExtra(nn) && !t.earlier && !(carried.get(nn) || {}).verdict) {
    return leave(nn, 'the scoped verification needs the previous verdict; restore it before resuming')
  }
  if (!retry && !t.package) {
    const line = await drive(`review ${nn}`)
    if (!line.reread && !taken(line, nn)) return
    t = at(line, nn)
    if (!t || t.step !== 'review') return
    if (!t.package) {
      if (!again(`${nn}:package`)) leave(nn, 'its review package could not be made, twice', { head: t.head })
      return
    }
  }
  if (halted) return
  const pass = selected(nn, 'verifier')
  if (!fullSha(t.head)) return leave(nn, 'could not recover the verifier start head')
  const reply = await worker('verifier', pass, t, () => verifierBrief(t, retry), false, usedExtra(nn))
  if (left.has(nn)) return
  const invalid = why => usedExtra(nn) ? park(t, 'extra verifier pass gave no usable verdict') : leave(nn, why, { head: t.head })
  if (!reply || !['approved', 'changes needed'].includes(reply.verdict) || typeof reply.changed !== 'boolean' ||
      ![reply.breaks, reply.gaps, reply.polish].every(n => Number.isInteger(n) && n >= 0)) {
    return invalid('the verifier gave no usable verdict; inspect its worktree before resuming')
  }
  const head = reply.head
  const approved = reply.verdict === 'approved'
  if (!fullSha(head) ||
      reply.changed !== (head !== t.head) || (approved && (reply.breaks || reply.gaps))) {
    return invalid('the verifier head, change flag or verdict counts disagree')
  }
  const path = verdictPath(nn, head)
  const firstLine = `Verdict: ${reply.verdict} (${reply.breaks} breaks, ${reply.gaps} gaps, ${reply.polish} polish)`
  const inline = !text(reply.file) && text(reply.text) ? reply.text.trim() : ''
  if (inline) {
    const [first, second] = inline.split(/\r?\n/)
    if (first !== firstLine ||
        second !== `Ticket: ${nn} at ${head}`) return invalid('the inline verdict disagrees with the verifier reply')
    unsaved.push({ path, text: inline })
  } else if (!text(reply.file) || reply.file.replace(/\\/g, '/') !== path.replace(/\\/g, '/')) {
    return invalid(`the verifier did not name its final verdict file ${path}`)
  }
  carried.set(nn, { verdict: inline })
  if ((retry || reply.changed) && !await reportVerified(t, head, retry)) return
  // drive report records a generic review start. Attribute this review to the
  // actual verifier after the final report, before accepting the verdict.
  const id = producers.get(nn) || verifierId(nn, 'review')
  if (!await appendEvents(nn, [`review-started --head ${head} --agent ${id}`])) return
  const said = `verdict ${nn} ${approved ? 'approved' : 'changes'} --head ${head}` +
    (inline ? ' --inline' : '') + (approved && reply.polish ? ` --polish ${reply.polish}` : '')
  // Approval and merge are separate so the suite always runs alone.
  const line = await record(said + (approved ? ' --hold' : ''), nn, 'review')
  const now = stands(line, nn)
  if (now && now.step === 'review') {
    return leave(nn, 'could not confirm the final verdict in the ledger', { unrecorded: 'verdict', head, file: path, verdict: reply.verdict, said: line.said })
  }
  if (!approved && now && now.after === 'fix-round') {
    if (usedExtra(nn)) return park(now, `extra verifier pass still needs changes in reviews/${nn}-${head.slice(0, 7)}-verdict.md`)
    return askVerifier(now)
  }
}

const extraPass = async (t, repair) => {
  const nn = t.nn
  if (usedExtra(nn)) return park(t, `extra verifier pass already used before ${t.after}`)
  if (!repair && !reportedHeads.has(nn)) {
    return leave(nn, 'could not recover the last reported head for the verifier retry')
  }
  if (!t.earlier && !(carried.get(nn) || {}).verdict) {
    return leave(nn, 'save the earlier verdict before the extra pass', { lacks: t.lacks })
  }
  const id = verifierId(nn, repair ? 'extra-merge' : 'extra-ruling')
  if (!await appendEvents(nn, [`started --agent ${id}`])) return
  producers.set(nn, id)
  // Keep the pre-start state: started replaces the merge event in drive
  // status, including its log path. The repair is followed by scoped verify.
  if (repair) return implement(t, true)
  return verify({ ...t, head: reportedHeads.get(nn) }, true)
}

const removed = new Set()
// A command that twice gave no reply to read, while the ledger shows that it
// did nothing, is not sent a third time: the ticket waits for the orchestrator.
const unheard = (line, t, what, sentTwice) => {
  const now = line.reread ? at(line, t.nn) : null
  if (!now || now.step !== t.step || now.interrupted) return false
  if (sentTwice || !again(`${t.nn}:${t.step}:unheard`)) {
    leave(t.nn, `"drive ${what}" gave no reply that could be read, twice, and the ledger shows it did nothing`, now.head ? { head: now.head } : {})
  }
  return true
}

async function merge(t) {
  const { nn, worktree } = t
  const line = await drive('merge ' + nn)
  if (!S.merged.includes(nn)) {
    const cut = at(S, nn)?.interrupted
    if (cut && !again(nn + ':interrupted')) halt('Finish the interrupted merge of ' + nn + ' by hand')
    if (cut || !unheard(line, t, 'merge ' + nn, false)) taken(line, nn)
    return
  }
  log(nn + ': merged')
  if (!atWorktree(t)) return
  const kept = runFolder() + '/worktree-' + nn
  try {
    if (existsSync(worktree + '/.agent-work')) {
      await cp(worktree + '/.agent-work', kept, { recursive: true, force: false, errorOnExist: true })
    }
    await git(A.repo, 'worktree', 'remove', worktree)
    removed.add(nn)
    for (const path of [target(worktree), testRoot(t)]) {
      await rm(path, { recursive: true, force: true, maxRetries: 3 })
    }
  } catch (error) {
    leave(nn, 'Merged. Inspect retained files and finish cleanup by hand: ' + clip(error.message))
  }
}

// Record only the final external location. Never retry a half-completed move.
async function start(nn) {
  const wt = worktreeFor(nn)
  if (existsSync(wt)) return leave(nn, 'Inspect the existing worktree before starting ' + wt)
  mkdirSync(WORKTREES, { recursive: true })
  const added = await ledger('worktree', 'add', nn)
  const nested = added.stdout.match(/^worktree: (.+)$/m)?.[1].trim()
  if (added.exit === 1) return leave(nn, 'Check worktree registration: ' + clip(added.stderr || added.stdout))
  if (added.exit || !nested) throw new Error('Could not add worktree ' + nn + ': ' + added.stderr)
  await git(A.repo, 'worktree', 'move', nested, wt)
  const base = await git(wt, 'rev-parse', 'HEAD')
  const r = await ledger('record', nn, 'started', '--base', base, '--worktree', wt, '--agent', 'workflow')
  const now = at(await state(), nn)
  if (r.exit || !now || !atWorktree(now) || now.after !== 'started' || now.base !== base) {
    throw new Error('Check worktree and ledger for ' + nn + ': ' + r.stderr)
  }
}

// What this stretch did, and what it leaves to the orchestrator. `merged`
// and `parked` are those of this stretch; the ledger has the whole run.
let before = null
const result = () => {
  const now = S || { merged: [], parked: [], kept: [], phase: null, next: null }
  const since = before || now
  return {
    phase: now.phase,
    merged: now.merged.filter(nn => !since.merged.includes(nn)),
    parked: now.parked.filter(nn => !since.parked.includes(nn)),
    left: [...left].map(([nn, why]) => ({ nn, ...why })),
    // Each question this stretch put to the decider or its limits.
    decided,
    // The ledger keeps naming a worktree this workflow removed: run.mjs
    // records a removal only of its own.
    kept: (now.kept || []).filter(k => !removed.has(k.nn)).map(k => ({ nn: k.nn, worktree: absolute(k.worktree) })),
    unsaved,
    halted,
    next: now.next || null,
    counts: count,
  }
}

const stepOf = async t => {
  if (t.main) return leave(t.nn, 'it runs in the main checkout: build it with the loop of step 4')
  // Never a second writer beside the orchestrator's own (restoreProducers).
  if (['implement', 'review'].includes(t.step) && handsOff.has(t.nn)) {
    log(`${t.nn}: left to the orchestrator: ${handsOff.get(t.nn)}`)
    return leave(t.nn, `${handsOff.get(t.nn)}. This workflow started no writer there: settle it (its report, verdict or a fresh start recorded by hand), then start the workflow again`)
  }
  if (!t.worktree && t.step !== 'park') return leave(t.nn, 'the ledger names no worktree for it: it was not started by this workflow')
  if (['implement', 'review'].includes(t.step) && !atWorktree(t)) return leave(t.nn, `expected a ticket worktree at ${worktreeFor(t.nn)}. Reconcile its location with the ledger before resuming`)
  if (['implement', 'review'].includes(t.step) && !fullSha(baseOf(t))) return leave(t.nn, 'could not recover the ticket start commit for ticket tests')
  if (t.step === 'implement' && t.after === 'fix-round') {
    if (usedExtra(t.nn)) return park(t, 'extra verifier pass still needs changes')
    // A stop between verdict and ask must never turn into an automatic fix.
    if (!t.ruling) return askVerifier(t)
    return extraPass(t, false)
  }
  if (t.step === 'implement' && ['merge-conflict', 'merge-red'].includes(t.after)) {
    return extraPass(t, true)
  }
  const producer = producers.get(t.nn)
  if (producer && (t.after === 'started' || (t.step === 'review' && !producer.endsWith('-extra-merge')))) {
    return leave(t.nn, 'interrupted verifier handoff: reconcile its worktree, report and final verdict before continuing')
  }
  switch (t.step) {
    case 'implement': return implement(t)
    case 'review': return verify(t)
    case 'merge': return merge(t)
    case 'round': return plain(t, 'round')
    case 'park': return plain(t, 'park')
    case 'answer':
      if (t.after === 'fix-round') return askVerifier(t)
      return leave(t.nn, waiting(t.nn, t.asked), { outcome: t.asked })
    default: return leave(t.nn, `the step "${t.step}" is not one this workflow takes`)
  }
}

const allowed = nn => !A.onlyTickets || A.onlyTickets.map(String).includes(nn)
// record already sent the command a second time when the first reply was lost.
const plain = async (t, action) => {
  const line = await record(action + ' ' + t.nn, t.nn, t.step)
  if (!unheard(line, t, action + ' ' + t.nn, true)) taken(line, t.nn)
}

// Each ticket's step is a flight, up to `writers` at once, and a free slot
// takes the step that has waited longest. A merge runs alone: once one is
// due, nothing new starts until every flight has landed. A start takes its
// turn at the ledger beside the flights. Nothing leaves the loop while a
// flight is still out: a stop only ends the dispatching.
async function loop() {
  const once = values.once
  const done = new Set()
  const initial = new Set([...S.start, ...S.tickets].map(t => t.nn))
  const eligible = t => allowed(t.nn) && !left.has(t.nn) && (!once || (initial.has(t.nn) && !done.has(t.nn)))
  const cap = Math.min(A.cap ?? P.cap, P.cap)
  const writers = A.writers ?? 8
  const flights = new Map()
  const served = new Map()
  let turns = 0
  let ending = false
  const guarded = async (nn, work) => { try { await work() } catch (error) { halt(nn + ': ' + clip(error.message)) } }
  const fly = t => {
    done.add(t.nn)
    served.set(t.nn, ++turns)
    flights.set(t.nn, guarded(t.nn, () => stepOf(t)).then(() => t.nn))
  }
  for (let i = 0; ; i++) {
    if (!halted && !ending && S.phase === 'build') {
      const cut = S.tickets.find(t => t.interrupted)
      const merging = cut || S.tickets.find(t => t.step === 'merge' && eligible(t))
      if (i > 60 + 40 * P.tickets.length) halt('Too many steps. Check the ledger for a repeated step')
      else if (cut && !eligible(cut)) {
        leave(cut.nn, 'Finish the interrupted merge before continuing')
        ending = true
      } else if (merging) {
        if (!flights.size) {
          done.add(merging.nn)
          await guarded(merging.nn, () => stepOf(merging))
          continue
        }
      } else {
        const ready = S.start.find(t => !t.main && eligible(t))
        if (ready && S.tickets.length < cap) {
          await guarded(ready.nn, () => inTurn(() => start(ready.nn)))
          continue
        }
        for (const t of S.start) if (t.main && eligible(t)) leave(t.nn, 'Build this ticket in the main checkout by hand')
        const waiting = S.tickets.filter(t => eligible(t) && !flights.has(t.nn))
          .sort((a, b) => (served.get(a.nn) ?? 0) - (served.get(b.nn) ?? 0))
        for (const t of waiting.slice(0, Math.max(0, writers - flights.size))) fly(t)
      }
    }
    if (!flights.size) break
    flights.delete(await Promise.race(flights.values()))
  }
}

// The run.mjs lock lasts one command. Keep a separate live PID marker across
// the entire stretch, including the intervals spent waiting for workers. It
// names the stretch its driver opened, and stays when that stretch could not
// be closed: a stretch is dead when the driver that opened it is gone. One
// opened by anything else (a workflow, a person) is reopened only on --again.
async function run() {
  const marker = A.repo + '/.agent-work/implementation-driver.pid'
  let dead = null
  if (existsSync(marker)) {
    let owner = null
    try { owner = JSON.parse(read(marker)) } catch { /* Incomplete. */ }
    if (typeof owner === 'number') owner = { pid: owner }
    if (!positive(owner?.pid)) throw new Error('Check incomplete driver PID file ' + marker)
    try {
      process.kill(owner.pid, 0)
      throw new Error('Driver process ' + owner.pid + ' still owns the run')
    } catch (error) {
      if (error.code !== 'ESRCH') throw error
    }
    dead = owner.workflow || null
    unlinkSync(marker)
  }
  writeFileSync(marker, JSON.stringify({ pid: process.pid }), { flag: 'wx' })
  let owned = false
  let closed = false
  try {
    let opened = await drive('open')
    if (opened.reread && !opened.workflow) opened = await drive('open')
    if (opened.why === 'open') {
      if (!values.again && !(dead && opened.workflow === dead)) {
        return halt(`a stretch opened at ${opened.workflow} is still open, and no driver of this run that has ended opened it: ` +
          'when nothing else works on the run (a workflow, a person), start the driver again with --again', opened.said)
      }
      opened = await drive('open --again')
    }
    if (opened.exit || opened.reread || !opened.plan) return halt('Could not open the run', opened.said)
    owned = true
    writeFileSync(marker, JSON.stringify({ pid: process.pid, workflow: S.workflow }))
    before = { merged: S.merged, parked: S.parked, active: new Set(S.tickets.map(t => t.nn)) }
    if (!halted) restoreProducers(S.tickets)
    await loop()
  } finally {
    try {
      if (owned) {
        let line = await drive('close')
        if (line.reread && line.workflow) line = await drive('close')
        closed = !line.workflow
        if (!closed) halt('Could not close the stretch: the next driver reopens it with --again by itself')
      }
    } finally {
      // An open stretch keeps the marker of its dead driver.
      if (!owned || closed) unlinkSync(marker)
    }
  }
}

function preview() {
  const spec = A.run || '<spec>'
  P = { spec_id: spec, repo: A.repo, run: '.agent-work/' + spec + '/run', tickets: [], dir: '<tickets>', spec: '<spec.md>' }
  S = { tip: '<tip>' }
  const print = args => console.log(args.map(q).join(' '))
  const step = action => print([...cli, 'drive', ...action.split(' '), '--seal', sum(action)])
  console.log('# Conditional commands. The run ledger supplies the actual steps and commit IDs.')
  step('open')
  step('open --again')
  for (const nn of A.onlyTickets ?? ['<NN>']) {
    const wt = worktreeFor(nn)
    const t = { nn: String(nn), worktree: wt, base: '<base>' }
    print([...cli, 'worktree', 'add', nn])
    print(['git', '-C', A.repo, 'worktree', 'move', absolute('.agent-work/worktrees/' + leaf(wt)), wt])
    print(['git', '-C', wt, 'rev-parse', 'HEAD'])
    print([...cli, 'record', nn, 'started', '--base', '<base>', '--worktree', wt, '--agent', 'workflow'])
    step('status')
    console.log('# Check busy processes and prepare', target(wt), testRoot(t), 'and TASK.md')
    print(['git', '-C', wt, 'branch', '--show-current'])
    print(['git', '-C', wt, 'ls-files', '--', 'TASK.md'])
    print(['git', '-C', wt, 'rev-parse', '--path-format=absolute', '--git-path', 'info/exclude'])
    print(['git', '-C', wt, 'status', '--porcelain'])
    for (const role of ROLES) {
      if (role === 'verifier') step('review ' + nn)
      for (const row of (A.rowByTicket?.[nn] || TOP.includes(String(nn))) ? [rowOf(String(nn))] : ROWS) {
        console.log('#', row, role)
        print(launcher(role, passFor(row, role), t, '<name>'))
      }
      if (role === 'implementer') step('report ' + nn + ' --head <head>')
    }
    step('ask ' + nn + ' needs-decision')
    step('ask ' + nn + ' cannot-build')
    print(launcher('decider', { backend: 'claude', model: claudeModel, effort: 'high' }, t, '<name>'))
    for (const event of ['ruling -- <decision>', 'review-findings --head <head>', 'fix-round -- <reason>',
      'started --agent <verifier>', 'review-started --head <head> --agent <verifier>', 'parked -- <reason>']) {
      print([...cli, 'record', nn, ...event.split(' ')])
    }
    step('verdict ' + nn + ' changes --head <head>')
    step('round ' + nn)
    step('park ' + nn)
    step('verdict ' + nn + ' approved --head <head> --hold')
    step('merge ' + nn)
    print(['git', '-C', A.repo, 'worktree', 'remove', wt])
  }
  step('close')
}

if (values['dry-run']) {
  preview()
} else {
  try { await run() } catch (error) { halt(clip(error.message)) }
  if (P) {
    try { writeFileSync(runFolder() + '/driver-' + Date.now() + '.json', JSON.stringify(result(), null, 2) + '\n') }
    catch (error) { halt('Cannot save summary: ' + error.message) }
  }
  console.log(JSON.stringify(result()))
  if (halted) process.exitCode = 1
}
