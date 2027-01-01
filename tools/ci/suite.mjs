// Runs one part of the default lane of the root: node tools/ci/suite.mjs <part> [flags]
// The flags go to `cargo test`. Each job of the Linux, Windows and macOS suites in ci.yml runs one part.

import { spawnSync } from 'node:child_process'
import { join } from 'node:path'

const [part, ...flags] = process.argv.slice(2)

// Each part names what it runs, and `rest` takes the libraries and every other program.
const named = {
  'cli-units': ['--bins'],
  print: ['--test', 'stream_json', '--test', 'print'],
  // Builds copies of the program, so more threads do not shorten it.
  'cli-root': ['--test', 'cli_root'],
}

// Read from cargo itself, so that a new test program runs without an entry above.
function rest() {
  const { status, stdout } = spawnSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'],
    { cwd: import.meta.dirname, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, stdio: ['ignore', 'pipe', 'inherit'] })
  if (status !== 0) throw new Error('cargo metadata failed')
  const taken = new Set(Object.values(named).flat())
  const others = JSON.parse(stdout).packages.flatMap(({ targets }) => targets)
    // --lib and --bins stand for every library and binary.
    .filter(({ kind, name, test }) => test && ['test', 'example', 'bench'].includes(kind[0]) && !taken.has(name))
    .flatMap(({ kind, name }) => [`--${kind[0]}`, name])
  // Cargo takes the doc tests only in a command of their own, and cannot compile them without
  // running them.
  return [['--lib', ...others], ...flags.includes('--no-run') ? [] : [['--doc']]]
}

if (part !== 'rest' && !Object.hasOwn(named, part ?? '')) throw new Error(`no part is named ${part}`)
const runs = part === 'rest' ? rest() : [named[part]]

const script = name => join(import.meta.dirname, '../test', name)
const [shell, ...lane] = process.platform === 'win32' ? ['pwsh', '-File', script('test.ps1')] : ['bash', script('test.sh')]

let failed = false
for (const selection of runs) {
  const { status } = spawnSync(shell, [...lane, '--no-fail-fast', ...selection, ...flags], { stdio: 'inherit' })
  if (status !== 0) failed = true
}
process.exitCode = failed ? 1 : 0
