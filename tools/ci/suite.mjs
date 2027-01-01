// Runs one part of the default lane of the root, or several: node tools/ci/suite.mjs <part>[+<part>] [flags]
// The flags go to `cargo test`. Each job of the Linux, Windows and macOS suites in ci.yml runs its parts.

import { spawnSync } from 'node:child_process'
import { join } from 'node:path'

const [given = '', ...flags] = process.argv.slice(2)
const parts = given.split('+')

// Each part names what it runs, and `rest` takes every other program, of which `print` is the longest.
// They are divided so that no part takes much longer than another on Windows and on macOS, where
// the tests take longest. `background` has tests on Windows only.
const named = {
  'stream-json': ['--lib', '--test', 'stream_json'],
  background: ['--bins', '--test', 'background'],
  'cli-root': ['--test', 'cli_root', '--test', 'tool_loop'],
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
  return [others, ...flags.includes('--no-run') ? [] : [['--doc']]]
}

const unknown = parts.find(part => part !== 'rest' && !Object.hasOwn(named, part))
if (unknown !== undefined) throw new Error(`no part is named ${unknown}`)
const runs = parts.flatMap(part => part === 'rest' ? rest() : [named[part]])

const script = name => join(import.meta.dirname, '../test', name)
const [shell, ...lane] = process.platform === 'win32' ? ['pwsh', '-File', script('test.ps1')] : ['bash', script('test.sh')]

let failed = false
for (const selection of runs) {
  const { status } = spawnSync(shell, [...lane, '--no-fail-fast', ...selection, ...flags], { stdio: 'inherit' })
  if (status !== 0) failed = true
}
process.exitCode = failed ? 1 : 0
