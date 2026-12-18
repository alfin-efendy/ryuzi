// Command prefix: node fake-launcher.mjs <play.json> <backend>
import { execFileSync } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { setTimeout as wait } from 'node:timers/promises'

const [playFile, backend, ...args] = process.argv.slice(2)
// The param blocks of run-worker2.ps1 (codex), run-ryuzi-worker2.ps1 and run-claude-worker.ps1:
// a name the real launcher lacks stops PowerShell before the worker starts.
const LAUNCHERS = {
  codex: { values: ['Name', 'Cli', 'Model', 'Effort', 'Target', 'TestRoot', 'Minutes', 'AgyMode', 'Root', 'Dir', 'Out', 'WriteDirs'], switches: ['Write', 'GitWrite'], required: ['Cli'] },
  ryuzi: {
    values: ['Name', 'Root', 'Model', 'Effort', 'Target', 'TestRoot', 'Minutes', 'Exe', 'Profile', 'ReadDir', 'McpConfig', 'AllowTools', 'Account',
      'StallMinutes', 'Dir', 'Out', 'ReadDirs', 'WriteDirs', 'MergeRefs', 'TestCommand', 'ReadFiles'],
    switches: ['Write', 'GitWrite', 'Yolo'], required: [],
  },
  claude: { values: ['Dir', 'Name', 'Out', 'Model', 'Effort', 'Minutes', 'Target', 'TestRoot'], switches: [], required: ['Dir', 'Name', 'Out'] },
}
const given = new Map()
for (let i = 0; i < args.length; i++) {
  const name = args[i].replace(/^-/, '')
  const known = LAUNCHERS[backend]
  const refuse = why => { console.error(`fake ${backend} launcher: ${why}`); process.exit(1) }
  if (!args[i].startsWith('-') || given.has(name)) refuse(`unexpected or repeated argument ${args[i]}`)
  if (known.switches.includes(name)) { given.set(name, true); continue }
  if (!known.values.includes(name)) refuse(`no parameter named ${args[i]}`)
  const value = args[++i]
  if (value === undefined || value === '') refuse(`no value for ${args[i - 1]}`)
  if (['Minutes', 'StallMinutes'].includes(name) && !/^\d+$/.test(value)) refuse(`${args[i - 1]} takes a whole number`)
  given.set(name, value)
}
for (const name of LAUNCHERS[backend].required) if (!given.has(name)) { console.error(`fake ${backend} launcher: -${name} is required`); process.exit(1) }
if (backend === 'codex' && given.get('Cli') !== 'codex') { console.error('fake codex launcher: -Cli codex'); process.exit(1) }
const option = name => given.get(name) || ''
const read = path => readFileSync(path, 'utf8')
const wt = option('Dir')
const output = option('Out') + '/' + option('Name')
const task = read(wt + '/TASK.md')
const [, verb, nn, spec] = task.match(/^You (implement|verify|decide one open question of) ticket (\d+) of ([\w-]+)/)
const role = verb === 'implement' ? 'implementer' : verb === 'verify' ? 'verifier' : 'decider'
const key = nn + '-' + role
const history = playFile + '.' + key
const n = existsSync(history) ? read(history).trim().split('\n').length : 0
const play = JSON.parse(read(playFile))[key]?.[n] || {}
const call = { nn, role, backend, task, args, start: Date.now(), seeded: existsSync(option('Target') + '/warm'), root: existsSync(option('TestRoot')) }
const git = (...words) => execFileSync('git', words, { cwd: wt, encoding: 'utf8', windowsHide: true }).trim()
function commit(name) {
  writeFileSync(wt + '/' + name + nn, 'attempt ' + n)
  git('add', '-A')
  git('commit', '-qm', name + '\n\n' + spec + '/' + nn)
}
if (play.wait) await wait(play.wait)
if (play.hold) {
  writeFileSync(playFile + '.hold', wt)
  while (!existsSync(playFile + '.held')) await wait(25)
}
let message
if (play.fail) {
  if (play.commit) commit('lost')
  if (play.fail !== 'missing') message = 'Outcome: ready-for-review'
} else if (role === 'decider') {
  message = play.raw ?? JSON.stringify(play.reply ?? { action: 'escalate', escalate_reason: 'outside this spec' })
} else if (role === 'implementer') {
  const outcome = play.ask || 'ready-for-review'
  if (!play.ask) {
    if (play.red) writeFileSync(wt + '/state', 'bad')
    if (task.includes('repairing a red merge')) writeFileSync(wt + '/state', 'ok')
    commit('ticket' + n)
  }
  const report = wt + '/.agent-work/report.md'
  mkdirSync(wt + '/.agent-work', { recursive: true })
  if (!play.inline) writeFileSync(report, '# Report ' + nn + '\nOutcome: ' + outcome)
  message = [
    'Outcome: ' + outcome, 'Head: ' + (play.ask ? 'none' : git('rev-parse', 'HEAD') + ' on ticket'),
    'Checks: passed', 'Report: ' + (play.inline ? 'none' : report), 'Concerns: ' + (play.question || 'none'), play.inline || '',
  ].join('\n')
} else {
  if (play.fix) commit('fix')
  if (play.untracked) writeFileSync(wt + '/untracked' + nn, 'left behind')
  const head = git('rev-parse', 'HEAD')
  const file = task.match(/^Write (.+) replacing <head7>/m)[1].replace(/^"|"$/g, '').replace('<head7>', head.slice(0, 7))
  const opening = 'Verdict: ' + (play.changes ? 'changes needed (0 breaks, 1 gaps, 0 polish)' : 'approved (0 breaks, 0 gaps, 0 polish)') +
    '\nTicket: ' + nn + ' at ' + head
  const verdict = opening + '\n\n## Found and fixed\n'
  if (!play.inline) writeFileSync(file, verdict)
  message = opening + '\nChanged: ' + (play.fix ? 'yes' : 'no') + '\nFile: ' + (play.inline ? 'none\n' + verdict : file)
}
// How a model may dress its reply: backticks, a fenced JSON block, words before it, Windows line ends and trailing blanks.
if (message && play.ticks) message = message.replace(/^(Head|File): (\S+)/gm, '$1: `$2`')
if (message && play.fence) message = 'Here is my decision.\n\n```json\n' + message + '\n```'
if (message && play.preamble) message = play.preamble + '\n\n' + message
if (message && play.crlf) message = message.split('\n').map(line => line + '  ').join('\r\n')
appendFileSync(history, JSON.stringify({ ...call, end: Date.now() }) + '\n')
if (message) writeFileSync(output + '.md', message)
writeFileSync(output + '.raw.txt', 'fake')
// The CLI's exit code or TIMEOUT|STALLED, as the real summary line has it; play.exit keeps the whole reply.
console.log('== fake: exit ' + (play.fail ? (play.fail === 'missing' ? '0' : play.fail) : play.exit ?? '0') + ', 0 min')
console.log('no BUSY: 123 line')
