import assert from 'node:assert/strict'
import { describe, test } from 'node:test'
import { execFile, execFileSync, spawn } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { randomBytes } from 'node:crypto'
import { tmpdir } from 'node:os'
import { pathToFileURL } from 'node:url'
import { promisify } from 'node:util'

const plugins = process.env.IMPL_PLUGINS_DIR || 'C:/Users/alfin/agent-plugins-main'
const skillDir = plugins + '/plugins/dev/skills/implementation'
const script = skillDir + '/scripts/run.mjs'
const fixture = plugins + '/tests/fixtures/implementation/order-export'
const available = existsSync(script) && existsSync(fixture)
const chain = available && await import(pathToFileURL(skillDir + '/scripts/lib/chain.mjs'))
const driver = import.meta.dirname + '/../driver.mjs'
const read = file => readFileSync(file, 'utf8')
const slash = path => path.replaceAll('\\', '/')
const write = writeFileSync
const ask = { ask: 'needs-decision', question: 'Keep the header row?' }
const rule = { reply: { action: 'rule', ruling: 'Keep it.', why: 'spec AC1', cost_if_wrong: 'one row' } }
const changes = { changes: true }

function setup(t) {
  const root = slash(mkdtempSync(tmpdir() + '/driver-'))
  t.after(() => rmSync(root, { recursive: true, force: true, maxRetries: 5 }))
  const repo = root + '/repo'
  const prefix = 'o' + randomBytes(4).toString('hex')
  const id = prefix + '-export'
  const feature = 'docs/specs/2026-12-01-' + id
  const dir = repo + '/' + feature
  const tickets = dir + '/tickets'
  const runDir = repo + '/.agent-work/' + id + '/run'
  const env = { ...process.env, GIT_CONFIG_GLOBAL: root + '/empty', GIT_CONFIG_NOSYSTEM: '1', GIT_TERMINAL_PROMPT: '0' }
  write(env.GIT_CONFIG_GLOBAL, '')
  const exec = (cwd, bin, args) => execFileSync(bin, args, { cwd, env, encoding: 'utf8', windowsHide: true }).trim()
  const git = (cwd, ...args) => exec(cwd, 'git', args)
  const cli = (...args) => exec(repo, process.execPath, [script, '-C', repo, ...args])
  cpSync(fixture, dir, { recursive: true })
  // Give each copy distinct worktree and short root names. Refresh fixture digests.
  for (const file of [dir + '/spec.md', ...readdirSync(tickets).map(name => tickets + '/' + name)]) {
    write(file, read(file).replaceAll('order-export', id) + (file.includes('/02-') ? '\nComparator harness recording.\n' : ''))
  }
  const spec = dir + '/spec.md'
  const epic = tickets + '/00-epic.md'
  const digest = chain.fileDigest(read(spec), 'spec')
  write(spec, read(spec).replace(/sha256:\w+/, digest))
  write(epic, read(epic).replace(/spec_digest: "sha256:\w+"/, 'spec_digest: "' + digest + '"'))
  write(epic, read(epic).replace(/sha256:\w+/, chain.ticketSetDigest(tickets)))
  write(repo + '/state', 'ok')
  write(repo + '/suite.cjs', "process.exit(require('fs').readFileSync('state','utf8') === 'bad' ? 1 : 0)")
  git(repo, 'init', '-q', '-b', 'main')
  git(repo, 'config', 'user.name', 'Sim')
  git(repo, 'config', 'user.email', 'sim@example.test')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-qm', 'plan')
  cli('init', '--tickets', feature + '/tickets', '--branch', 'feat/' + id, '--', 'node', 'suite.cjs')
  const config = {
    repo, skillDir: slash(skillDir), run: id, standards: 'AGENTS.md', ryuziAccount: 'sim-account',
    worktrees: root + '/wt', testRoots: root + '/rt', targets: root + '/targets', buildSeed: root + '/seed',
    stock: root + '/stock', reference: root + '/reference', testCommand: 'ticket-test -Level ticket -Base {base}',
    cap: 3, writers: 2, minutes: { implementer: 45, verifier: 50, decider: 10 }, onlyTickets: ['02'],
  }
  for (const path of [config.buildSeed, config.worktrees, config.stock + '/template']) mkdirSync(path, { recursive: true })
  write(config.buildSeed + '/warm', 'seed')
  write(config.stock + '/template/case', 'case')
  const wt = nn => config.worktrees + '/' + id + '-' + nn
  const ledger = () => read(runDir + '/ledger.md')
  const events = nn => ledger().split('\n').filter(l => l.startsWith('- ') && l.split(' ')[2] === nn).map(l => l.split(' ').slice(3).join(' '))
  const rulings = nn => events(nn).filter(l => l.startsWith('ruling '))
  function hand(report = false) {
    const nested = cli('worktree', 'add', '01').match(/^worktree: (.+)$/m)[1].trim()
    const path = wt('01')
    git(repo, 'worktree', 'move', nested, path)
    const head = () => git(path, 'rev-parse', 'HEAD')
    cli('record', '01', 'started', '--base', head(), '--worktree', path, '--agent', 'codex-hand')
    if (report) {
      write(path + '/hand', 'hand')
      git(path, 'add', 'hand')
      git(path, 'commit', '-qm', 'hand')
      cli('drive', 'report', '01', '--head', head())
    }
    return head()
  }
  function hold(path, guard = false) {
    const child = spawn(process.execPath, ['-e', 'setTimeout(()=>{},120000)', path, ...(guard ? ['window-watch.ps1'] : [])],
      { stdio: 'ignore', windowsHide: true })
    t.after(() => child.kill())
  }
  let stretch = 0
  async function run(play = {}, opts = {}, flags = [], extraEnv = {}) {
    const file = root + '/play' + ++stretch
    write(file, JSON.stringify(play))
    const launchers = Object.fromEntries(['codex', 'claude', 'ryuzi'].map(b => [b, [process.execPath, import.meta.dirname + '/fake-launcher.mjs', file, b]]))
    write(file + '.json', JSON.stringify({ ...config, launchers, ...opts }))
    const timer = setInterval(() => {
      if (existsSync(file + '.hold') && !existsSync(file + '.held')) {
        hold(read(file + '.hold'))
        write(file + '.held', '')
      }
    }, 50)
    let out
    try {
      out = await promisify(execFile)(process.execPath, [driver, '--config', file + '.json', ...flags],
        { env: { ...env, ...extraEnv }, windowsHide: true, timeout: 180000 })
    } finally { clearInterval(timer) }
    if (flags.includes('--dry-run')) return out.stdout
    const result = JSON.parse(out.stdout)
    assert.equal(result.halted, null, out.stderr)
    const calls = readdirSync(root).filter(name => (root + '/' + name).startsWith(file + '.') && /-(implementer|verifier|decider)$/.test(name))
      .flatMap(name => read(root + '/' + name).trim().split('\n').map(line => JSON.parse(line))).sort((a, b) => a.start - b.start)
    return { ...result, calls, logs: out.stderr, forTicket: nn => calls.filter(c => c.nn === nn), issue: nn => result.left.find(l => l.nn === nn) }
  }
  return { root, repo, id, prefix, runDir, wt, cli, git, config, run, hand, hold, ledger, events, rulings }
}

describe('implementation driver', {
  concurrency: 4,
  skip: !available && 'Set IMPL_PLUGINS_DIR to a checkout containing run.mjs and the order-export fixture',
}, () => {
  test('fresh run selects passes, records verifier fixes and merges the four isolated tickets', async t => {
    const s = setup(t)
    const r = await s.run({ '01-verifier': [{ fix: true }] }, { onlyTickets: undefined, rowByTicket: { '01': 'medium', '03': 'high' } })
    assert.deepEqual(r.merged.sort(), ['01', '02', '03', '04'])
    const passes = nn => r.forTicket(nn).map(c => [c.backend, c.args[c.args.indexOf('-Model') + 1]])
    const low = [['ryuzi', 'anthropic::claude-opus-5-5'], ['codex', 'gpt-6.2-sol']]
    assert.deepEqual(passes('01'), [low[1], ['claude', 'claude-opus-5-5']])
    assert.deepEqual(passes('02'), low)
    assert.deepEqual(passes('03'), [['claude', 'claude-opus-5-5'], ['codex', 'gpt-6.3-astra']])
    assert.deepEqual(passes('04'), low)
    assert.deepEqual(r.left.map(l => l.nn), ['05'])
    assert.deepEqual(r.kept, [])
    assert.match(s.events('01').join('\n'), /review-findings .*\nfix-round .*\nstarted agent=verifier-claude-fix\nreported /)
    for (const call of r.calls) {
      assert.ok(call.seeded && call.root)
      assert.ok(call.task.includes('ticket-test -Level ticket -Base ' + s.events(call.nn)[0].match(/base=(\w+)/)[1]))
      assert.ok(!call.task.includes('sim-account'))
      assert.ok(call.args.includes(s.config.testRoots + '/' + s.prefix + '-' + call.nn))
    }
    assert.ok(r.forTicket('02')[0].args.includes('sim-account'))
    assert.ok(existsSync(s.config.stock + '/' + s.prefix + '-02/case'))
  })

  test('handStarted leaves the active writer alone and continues independent work', async t => {
    const s = setup(t)
    s.hand()
    const r = await s.run({}, { onlyTickets: undefined })
    assert.deepEqual(r.forTicket('01'), [])
    assert.match(r.issue('01').why, /started by codex-hand/)
    assert.ok(existsSync(s.wt('01')))
    assert.deepEqual(r.merged.sort(), ['02', '04'])
  })
  test('handReported reviews an existing report without implementing again', async t => {
    const s = setup(t)
    s.hand(true)
    const r = await s.run({}, { onlyTickets: ['01'] })
    assert.deepEqual(r.forTicket('01').map(c => c.role), ['verifier'])
    assert.deepEqual(r.merged, ['01'])
  })
  test('foreignReviewer owns the review of this head', async t => {
    const s = setup(t)
    s.cli('record', '01', 'review-started', '--head', s.hand(true), '--agent', 'hand-reviewer')
    const r = await s.run({}, { onlyTickets: ['01'] })
    assert.deepEqual(r.calls, [])
    assert.match(r.issue('01').why, /hand-reviewer/)
  })
  test('busy writer blocks only its ticket and a window guard does not count', async t => {
    const s = setup(t)
    s.hold(s.wt('02'))
    s.hold(s.wt('01'), true)
    const r = await s.run({}, { onlyTickets: ['01', '02'] })
    assert.match(r.issue('02').why, /BUSY: \d+/)
    assert.deepEqual(r.forTicket('02'), [])
    assert.deepEqual(r.merged, ['01'])
  })

  for (const refused of [false, true]) test(refused ? 'openRefused recovers through status without a plan' : 'resumeLost takes over a lost writer', async t => {
    const s = setup(t)
    const first = await s.run({ '02-implementer': [{ fail: 'missing', commit: true }] })
    assert.match(first.issue('02').why, /missing|no reply/i)
    assert.equal(first.calls.length, 1)
    const env = {}
    if (refused) {
      // Simulate a process exiting before the first open could run.
      write(s.root + '/refuse.mjs', `import fs from 'node:fs'
if (process.argv.includes('open') && !fs.existsSync(import.meta.filename + '.once')) {
  fs.writeFileSync(import.meta.filename + '.once', '')
  process.exit(1)
}`)
      env.NODE_OPTIONS = '--import=' + pathToFileURL(s.root + '/refuse.mjs').href
    }
    const second = await s.run({}, {}, [], env)
    if (refused) assert.match(second.logs, /drive status/)
    assert.match(second.calls[0].task, /^Take over: /m)
    assert.deepEqual(second.merged, ['02'])
  })
  test('ruling by hand allows one extra pass and parks unresolved findings', async t => {
    const s = setup(t)
    const first = await s.run({ '02-verifier': [changes] })
    assert.match(first.issue('02').why, /needs a decision/)
    assert.match(s.ledger(), /02 asked outcome=needs-decision/)
    s.cli('record', '02', 'ruling', '--', 'keep it')
    const second = await s.run({ '02-verifier': [{ ...changes, fix: true }] })
    assert.ok(s.events('02').includes('started agent=verifier-codex-extra-ruling'))
    assert.deepEqual(second.parked, ['02'])
  })
  test('deciderRules records literal prose and passes the ruling to a fresh implementer', async t => {
    const s = setup(t)
    const ruling = "The epic's AC2; x=/status, $(true) and `true` stay — as is.\nNothing else."
    const r = await s.run({ '02-implementer': [ask], '02-decider': [{ reply: { ...rule.reply, ruling } }] })
    const expected = '[decider] The epic’s AC2; x=/status, $(true) and `true` stay — as is. Nothing else. Why: spec AC1 Cost if wrong: one row'
    assert.deepEqual(r.decided, [{ nn: '02', action: 'rule', ruling: expected }])
    assert.deepEqual(s.rulings('02'), ['ruling -- ' + expected])
    assert.match(s.ledger(), /02 asked .*\n.*02 ruling /)
    assert.deepEqual(r.calls.map(c => c.role), ['implementer', 'decider', 'implementer', 'verifier'])
    const d = r.calls[1]
    assert.equal(d.backend, 'claude')
    for (const arg of ['high', 'claude-opus-5-5', '10']) assert.ok(d.args.includes(arg))
    for (const part of ['02-export-walking-skeleton.md', '/spec.md', '00-epic.md', '/run/ledger.md', '/docs/adr', '/tests/fixtures',
      s.config.reference, '/.agent-work/report.md', ask.question, 'one-to-one rewrite', 'never ends', 'JSON']) assert.ok(d.task.includes(part), part)
    assert.ok(r.calls[2].task.includes(expected))
    assert.deepEqual(r.merged, ['02'])
  })
  test('deciderEscalates preserves the question and its reason', async t => {
    const s = setup(t)
    const r = await s.run({ '02-implementer': [ask] }, { onlyTickets: ['01', '02'] })
    assert.match(r.issue('02').why, /rule on it/)
    assert.match(r.issue('02').decider, /outside this spec/)
    assert.equal(r.issue('02').outcome, ask.ask)
    assert.deepEqual(r.decided, [{ nn: '02', action: 'escalate', reason: r.issue('02').decider }])
    assert.match(s.ledger(), /02 asked outcome=needs-decision/)
    assert.deepEqual(s.rulings('02'), [])
    assert.deepEqual(r.merged, ['01'])
  })
  test('deciderVerifier sends the verdict and approves on scoped retry', async t => {
    const s = setup(t)
    const r = await s.run({ '02-verifier': [changes], '02-decider': [rule] })
    assert.deepEqual(r.calls.map(c => c.role), ['implementer', 'verifier', 'decider', 'verifier'])
    assert.match(r.calls[2].task, /^Verdict: .*\/reviews\/02-[a-f0-9]{7}-verdict.md/m)
    assert.match(r.calls[3].task, /^Resume after a ruling/m)
    assert.ok(r.calls[3].task.includes(r.decided[0].ruling))
    assert.ok(s.events('02').includes('started agent=verifier-codex-extra-ruling'))
    assert.deepEqual(r.merged, ['02'])
  })
  test('deciderLimit allows one ruling per stretch and two per run on each ticket', async t => {
    const s = setup(t)
    for (const i of [1, 2]) s.cli('record', '02', 'ruling', '--', '[decider] earlier ' + i)
    const r = await s.run({ '02-implementer': [ask], '01-implementer': [ask, ask], '01-decider': [rule] }, { onlyTickets: undefined })
    assert.match(r.issue('02').decider, /ruled on this ticket 2 times/)
    assert.match(r.issue('01').decider, /already ruled/)
    assert.equal(r.calls.filter(c => c.role === 'decider').length, 1)
    assert.equal(s.rulings('01').length, 1)
    assert.equal(s.rulings('02').length, 2)
  })
  test('deciderEnvironment escalates cannot-build with the environment cause', async t => {
    const s = setup(t)
    const r = await s.run({ '02-implementer': [{ ask: 'cannot-build', question: 'permission denied' }],
      '02-decider': [{ reply: { action: 'escalate', escalate_reason: 'permission denied' } }] })
    assert.match(r.calls[1].task, /never yours to rule.*This stop is cannot-build: judge its stated cause first/)
    assert.match(r.issue('02').decider, /permission denied/)
    assert.match(s.ledger(), /02 asked outcome=cannot-build/)
    assert.deepEqual(s.rulings('02'), [])
  })
  test('deciderBusyResume checks again after a second lifetime ruling', async t => {
    const s = setup(t)
    s.cli('record', '02', 'ruling', '--', '[decider] first')
    const r = await s.run({ '02-implementer': [ask], '02-decider': [{ ...rule, hold: true }] })
    assert.equal(s.rulings('02').length, 2)
    assert.match(r.issue('02').why, /BUSY: \d+/)
    assert.equal(r.calls.length, 2)
  })
  test('deciderAuthorityAndCount escalates unreadable counts and names the cross-spec limit', async t => {
    const s = setup(t)
    // Deny one read in the driver after ask. Child run.mjs still reads its real ledger.
    write(s.root + '/deny.mjs', `import fs from 'node:fs'
import { syncBuiltinESMExports } from 'node:module'
if (process.argv[1].endsWith('driver.mjs')) {
  const read = fs.readFileSync
  fs.readFileSync = function(path, ...args) {
    const data = read(path, ...args)
    if (String(path).endsWith('ledger.md') && String(data).includes('01 asked') && !fs.existsSync(import.meta.filename + '.once')) {
      fs.writeFileSync(import.meta.filename + '.once', '')
      throw new Error('cannot read ledger')
    }
    return data
  }
  syncBuiltinESMExports()
}`)
    const r = await s.run({ '01-implementer': [ask], '02-implementer': [ask] }, { onlyTickets: undefined, writers: 1 }, [],
      { NODE_OPTIONS: '--import=' + pathToFileURL(s.root + '/deny.mjs').href })
    const denied = r.left.find(l => /could not count/.test(l.decider))
    assert.ok(denied)
    assert.equal(r.forTicket(denied.nn).length, 1)
    assert.match(r.calls.find(c => c.role === 'decider').task, /Escalate.*another spec's ticket/)
    assert.deepEqual([...s.rulings('01'), ...s.rulings('02')], [])
  })
  test('deciderLongInline clips safely, rejects empty rulings and carries the inline report', async t => {
    const s = setup(t)
    const inline = '# Report 02\nUnfinished work.'
    const prefix = 'Keep "x" --head a --agent b $(true) `true`'
    const r = await s.run({ '01-implementer': [ask], '02-implementer': [{ ...ask, inline }, ask],
      '01-decider': [{ reply: { ...rule.reply, ruling: '\0' } }],
      '02-decider': [{ reply: { ...rule.reply, ruling: prefix + '\r\n' + 'x'.repeat(500), why: 'a'.repeat(196) + '🙂'.repeat(20), cost_if_wrong: 'z'.repeat(300) } }],
    }, { onlyTickets: undefined })
    assert.match(r.issue('01').decider, /empty/)
    const line = r.decided.find(d => d.action === 'rule').ruling
    assert.ok(line.length < 800 && line.isWellFormed() && line.includes(prefix))
    assert.deepEqual(s.rulings('02'), ['ruling -- ' + line])
    const [, d, second] = r.forTicket('02')
    assert.ok(d.task.includes(inline) && second.task.includes(inline) && second.task.includes(line))
  })

  test('a stretch opened elsewhere is reopened only on --again', async t => {
    const s = setup(t)
    s.cli('drive', 'open')
    await assert.rejects(s.run({}, { onlyTickets: [] }), /start the driver again with --again/)
    assert.doesNotMatch(s.ledger(), /again=yes/)
    await s.run({}, { onlyTickets: [] }, ['--again'])
    assert.match(s.ledger(), /workflow-opened again=yes/)
    assert.match(s.ledger(), /workflow-closed/)
  })
  test("the next driver reopens the stretch a dead driver could not close", async t => {
    const s = setup(t)
    write(s.root + '/noclose.mjs', "if (process.argv.includes('drive') && process.argv.includes('close')) process.exit(1)")
    await assert.rejects(s.run({}, { onlyTickets: [] }, [], { NODE_OPTIONS: '--import=' + pathToFileURL(s.root + '/noclose.mjs').href }),
      /Could not close the stretch/)
    assert.doesNotMatch(s.ledger(), /workflow-closed/)
    await s.run({}, { onlyTickets: [] })
    assert.match(s.ledger(), /workflow-opened again=yes/)
    assert.match(s.ledger(), /workflow-closed/)
    assert.ok(!existsSync(s.repo + '/.agent-work/implementation-driver.pid'))
  })
  test('retries the real run.mjs writer lock', async t => {
    const s = setup(t)
    const marker = s.repo + '/.agent-work/implementation-writers/' + process.pid
    write(marker, '')
    const timer = setInterval(() => {
      const log = s.runDir + '/logs/driver.log'
      if (existsSync(log) && read(log).includes('another run command is already running')) {
        rmSync(marker)
        clearInterval(timer)
      }
    }, 50)
    t.after(() => clearInterval(timer))
    const r = await s.run({}, { onlyTickets: [] })
    assert.match(r.logs, /retry/i)
    assert.match(s.ledger(), /workflow-closed/)
  })
  for (const fail of ['TIMEOUT', 'missing']) test(fail + ' retries a clean unchanged worker only once', async t => {
    const s = setup(t)
    const r = await s.run({ '02-implementer': [{ fail }, { fail }] })
    assert.equal(r.calls.length, 2)
    assert.match(r.issue('02').why, new RegExp(fail, 'i'))
    assert.ok(!existsSync(s.wt('02') + '/TASK.md'))
    assert.deepEqual(r.merged, [])
  })
  test('replies with words before them, CRLF, trailing blanks, backticks or a fenced JSON block are read', async t => {
    const s = setup(t)
    const dressed = { preamble: 'All done. My reply:', crlf: true, ticks: true }
    const r = await s.run({ '02-implementer': [{ ...ask, ...dressed }, dressed], '02-decider': [{ ...rule, fence: true }], '02-verifier': [dressed] })
    assert.deepEqual(r.calls.map(c => c.role), ['implementer', 'decider', 'implementer', 'verifier'])
    assert.equal(s.rulings('02').length, 1)
    assert.deepEqual(r.merged, ['02'])
  })
  test('a CLI that exits non-zero with a whole reply counts, and a TIMEOUT never does', async t => {
    const s = setup(t)
    const r = await s.run({ '02-implementer': [{ exit: 1 }], '02-verifier': [{ exit: 'TIMEOUT', fix: true }] })
    assert.deepEqual(r.forTicket('02').map(c => c.role), ['implementer', 'verifier'])
    assert.match(s.ledger(), /02 reported /)
    assert.match(r.issue('02').why, /^verifier: .*exit TIMEOUT/)
    assert.deepEqual(r.merged, [])
  })
  test('a merge whose reply cannot be read is sent twice, then left', async t => {
    const s = setup(t)
    write(s.root + '/nomerge.mjs', `import fs from 'node:fs'
if (process.argv.includes('drive') && process.argv.includes('merge')) {
  fs.appendFileSync(${JSON.stringify(s.root + '/merges')}, 'x')
  console.log('not a line')
  process.exit(1)
}`)
    const r = await s.run({}, {}, [], { NODE_OPTIONS: '--import=' + pathToFileURL(s.root + '/nomerge.mjs').href })
    assert.equal(read(s.root + '/merges'), 'xx')
    assert.match(r.issue('02').why, /"drive merge 02" gave no reply that could be read, twice/)
    assert.deepEqual(r.merged, [])
  })
  test('writer briefs name the checkouts and private folders from the config', async t => {
    const s = setup(t)
    const forbidden = { git: ['D:\\elsewhere\\main'], read: ['~/.claude*', '~/.codex', 'D:\\profiles'] }
    const r = await s.run({}, { forbidden }, ['--once'])
    assert.ok(r.calls[0].task.includes('Never write or run git in D:\\elsewhere\\main. Never read credential files, ~/.claude*, ~/.codex or D:\\profiles.'))
    const plain = await s.run({}, {}, ['--once'])
    assert.ok(plain.calls[0].task.includes('Never write or run git in another checkout. Never read credential files or private worker profiles.'))
  })
  test('non-JSON decider reply escalates without a ruling', async t => {
    const s = setup(t)
    const r = await s.run({ '02-implementer': [ask], '02-decider': [{ raw: 'rule it' }] })
    assert.equal(r.decided[0].action, 'escalate')
    assert.deepEqual(s.rulings('02'), [])
    assert.match(r.issue('02').decider, /reply|JSON/)
  })
  test('onlyTickets, --once and overrides govern one pass over ready tickets', async t => {
    const s = setup(t)
    const r = await s.run({}, { top: ['02'], ui: ['02'], passes: { high: { implementer: { model: 'custom' } } } }, ['--once'])
    assert.deepEqual(r.calls.map(c => c.nn), ['02'])
    assert.ok(r.calls[0].args.includes('custom'))
    assert.match(r.calls[0].task, /^UI:/m)
    assert.match(s.ledger(), /02 reported/)
    assert.match(s.ledger(), /workflow-closed/)
    assert.deepEqual(s.events('01'), [])
  })
  test('green merge saves evidence and summary, removes only ticket directories and seals inline approval', async t => {
    const s = setup(t)
    const r = await s.run({ '02-verifier': [{ inline: true }] })
    assert.deepEqual(r.merged, ['02'])
    assert.ok(existsSync(s.runDir + '/worktree-02/report.md'))
    assert.ok(!existsSync(s.wt('02')))
    assert.ok(!existsSync(s.config.targets + '/' + s.id + '-02'))
    assert.ok(!existsSync(s.config.testRoots + '/' + s.prefix + '-02'))
    assert.equal(read(s.config.buildSeed + '/warm'), 'seed')
    const saved = readdirSync(s.runDir).find(f => /^driver-.*\.json$/.test(f))
    const summary = JSON.parse(read(s.runDir + '/' + saved))
    assert.deepEqual(summary.merged, r.merged)
    assert.equal(summary.counts.implementers, 1)
    assert.equal(summary.counts.verifiers, 1)
    assert.match(summary.unsaved[0].text, /^Verdict: approved/)
  })
  test('a worktree git refuses to remove keeps its build folder and test root after a green merge', async t => {
    const s = setup(t)
    const r = await s.run({ '02-verifier': [{ untracked: true }] })
    assert.deepEqual(r.merged, ['02'])
    assert.match(r.issue('02').why, /^Merged\. Inspect retained files/)
    assert.ok(existsSync(s.wt('02') + '/untracked02'))
    assert.ok(existsSync(s.config.targets + '/' + s.id + '-02/warm'))
    assert.ok(existsSync(s.config.testRoots + '/' + s.prefix + '-02'))
    assert.ok(existsSync(s.runDir + '/worktree-02/report.md'))
  })
  test('red merge gives repair and scoped verification to the verifier backend', async t => {
    const s = setup(t)
    const r = await s.run({ '02-implementer': [{ red: true }] })
    assert.deepEqual(r.calls.map(c => c.backend), ['ryuzi', 'codex', 'codex', 'codex'])
    assert.match(r.calls[2].task, /repairing a red merge/)
    assert.match(r.calls[3].task, /Scoped re-review/)
    assert.deepEqual(r.merged, ['02'])
  })
  test('dry run lists commands without opening the ledger or starting a process', async t => {
    const s = setup(t)
    const before = s.ledger()
    const out = await s.run({}, {}, ['--dry-run'])
    assert.match(out, /drive open/)
    assert.match(out, /fake-launcher.mjs/)
    for (const step of ['open --again', 'review', 'ask', 'verdict', 'round', 'park', 'merge']) {
      assert.ok(out.includes('drive ' + step), step)
    }
    assert.match(out, /drive close/)
    assert.equal(s.ledger(), before)
    assert.ok(!existsSync(s.runDir + '/logs/driver.log'))
  })
  test('a live driver retains ownership of its open stretch', async t => {
    const s = setup(t)
    s.cli('drive', 'open')
    write(s.repo + '/.agent-work/implementation-driver.pid', String(process.pid))
    const before = s.ledger()
    await assert.rejects(s.run(), /still owns the run/)
    assert.equal(s.ledger(), before)
  })
  test('two writers overlap and both finish before the first merge', async t => {
    const s = setup(t)
    const slow = [{ wait: 3000 }]
    const r = await s.run({ '01-implementer': slow, '02-implementer': slow, '02-verifier': slow },
      { onlyTickets: ['01', '02'] })
    const [a, b] = r.calls.filter(c => c.role === 'implementer')
    assert.ok(a.end > b.start)
    const merge = r.logs.split('\n').find(line => line.includes('drive merge '))
    assert.ok(r.calls.every(c => c.end <= Date.parse(merge.split(' ')[0])))
    assert.deepEqual(r.merged.sort(), ['01', '02'])
  })
  test('a free writer slot takes the next step without waiting for the slowest worker', async t => {
    const s = setup(t)
    const r = await s.run({ '01-implementer': [{ wait: 8000 }] }, { onlyTickets: ['01', '02'], writers: 2 })
    const slow = r.forTicket('01')[0]
    const review = r.forTicket('02').find(c => c.role === 'verifier')
    assert.ok(review.start < slow.end, 'the verifier of 02 starts while the implementer of 01 works')
    assert.deepEqual(r.merged.sort(), ['01', '02'])
  })
  test('a lost verifier commit is never retried against the stale package', async t => {
    const s = setup(t)
    const r = await s.run({ '02-verifier': [{ fail: 'STALLED', commit: true }] })
    assert.match(r.issue('02').why, /STALLED/)
    assert.equal(r.counts.verifiers, 1)
    assert.deepEqual(r.merged, [])
    assert.ok(existsSync(s.wt('02') + '/lost02'))
  })
  test('rejects a forbidden setting that is not two lists before opening', async t => {
    const s = setup(t)
    for (const forbidden of [null, [], { git: 'D:/main' }, { other: [] }]) {
      await assert.rejects(s.run({}, { forbidden }), /Expected forbidden\.git and forbidden\.read as lists of paths/)
    }
    assert.doesNotMatch(s.ledger(), /workflow-opened/)
  })
  test('rejects the same backend on both passes before opening', async t => {
    const s = setup(t)
    await assert.rejects(s.run({}, { passes: { low: { verifier: { backend: 'ryuzi' } } } }), /different backends/)
    assert.doesNotMatch(s.ledger(), /workflow-opened/)
  })
})
