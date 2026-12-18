// Command prefix: node fake-launcher.mjs <play.json> <backend>
import { execFileSync } from 'node:child_process'
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { setTimeout as wait } from 'node:timers/promises'

const [playFile, backend, ...args] = process.argv.slice(2)
const option = name => args.includes('-' + name) ? args[args.indexOf('-' + name) + 1] : ''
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
  const head = git('rev-parse', 'HEAD')
  const file = task.match(/^Write (.+) replacing <head7>/m)[1].replace(/^"|"$/g, '').replace('<head7>', head.slice(0, 7))
  const opening = 'Verdict: ' + (play.changes ? 'changes needed (0 breaks, 1 gaps, 0 polish)' : 'approved (0 breaks, 0 gaps, 0 polish)') +
    '\nTicket: ' + nn + ' at ' + head
  const verdict = opening + '\n\n## Found and fixed\n'
  if (!play.inline) writeFileSync(file, verdict)
  message = opening + '\nChanged: ' + (play.fix ? 'yes' : 'no') + '\nFile: ' + (play.inline ? 'none\n' + verdict : file)
}
appendFileSync(history, JSON.stringify({ ...call, end: Date.now() }) + '\n')
if (message) writeFileSync(output + '.md', message)
writeFileSync(output + '.raw.txt', 'fake')
console.log('== fake: exit ' + (play.fail === 'missing' ? '0' : play.fail || '0') + ', 0 min')
console.log('no BUSY: 123 line')
