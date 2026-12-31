import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import { test } from 'node:test'
import { workflows } from '../classify.mjs'
import { parse } from './yaml.mjs'

const read = name => readFileSync(import.meta.dirname + `/../../../.github/workflows/${name}.yml`, 'utf8')

// What each workflow has of its own. Every job has 60 minutes unless `minutes` names it.
const expected = {
  ci: { gate: 'ci-gate', shownAs: 'CI Gate', minutes: { 'linux-suite': 90, 'windows-suite': 120, 'macos-suite': 120 } },
  security: { gate: 'security-gate', shownAs: 'Security Gate', minutes: {} },
}

// The rules that every workflow follows, as a list of what breaks them.
function faults(name, text) {
  const { gate, shownAs, minutes } = expected[name]
  const { jobs, permissions, concurrency } = parse(text)
  const { classify, [gate]: last, ...others } = jobs
  const ids = Object.keys(others)
  const found = []
  const check = (holds, fault) => { if (!holds) found.push(fault) }

  for (const id of ids) {
    check(last.needs.includes(id), `${gate} does not need ${id}`)
    check(classify.outputs[id] === `\${{ steps.classify.outputs.${id} }}`, `classify has no output for ${id}`)
    check(Object.hasOwn(workflows[name], id), `the list in classify.mjs lacks ${id}`)
    check([others[id].needs].flat().includes('classify'), `${id} does not wait for classify`)
    check(others[id].if === `needs.classify.outputs.${id} == 'true'`, `${id} does not follow classify`)
  }
  for (const id of [...last.needs, ...Object.keys(classify.outputs), ...Object.keys(workflows[name])]) {
    check(id === 'classify' || ids.includes(id), `${id} is not a job of the workflow`)
  }
  check(last.needs.includes('classify'), `${gate} does not need classify`)
  check(last.name === shownAs, `${gate} is not shown as ${shownAs}`)
  check(last.if === 'always()', `${gate} does not run when a needed job failed or was cancelled`)
  check(last.steps.some(step => step.if === undefined && step.env?.NEEDS === '${{ toJSON(needs) }}'
    && step.run === 'node tools/ci/gate.mjs'),
    `${gate} does not run the gate script`)

  for (const [, action] of text.matchAll(/^\s*(?:- )?uses:\s*(.*)$/gm)) {
    check(/^[\w.-]+(\/[\w.-]+)+@[0-9a-f]{40} # v\d+\.\d+\.\d+$/.test(action), `not pinned: ${action}`)
  }
  check(permissions?.contents === 'read' && Object.keys(permissions).length === 1, 'the token has more than contents: read')
  check(!/(?<![\w.-])secrets\s*[.[)]|secrets:\s*inherit/.test(text), 'a secret is used')
  check(!text.includes('pull_request_target'), 'pull_request_target appears')
  check(!text.includes('continue-on-error'), 'a failure is ignored')

  check(concurrency?.group.startsWith(name + '-') && concurrency.group.includes('github.event.pull_request.number')
    && concurrency['cancel-in-progress'] === 'true', 'a new push does not cancel the older run')
  for (const [id, job] of Object.entries(jobs)) {
    check(job.permissions === undefined, `${id} has permissions of its own`)
    check(job['timeout-minutes'] === String(minutes[id] ?? 60), `${id} has the wrong time limit`)
  }
  return found
}

for (const name of Object.keys(workflows)) {
  test(`${name}.yml follows the rules of the workflows`, () => assert.deepEqual(faults(name, read(name)), []))
}

test('ci.yml: a job that is added to the file alone is found', () => {
  const added = read('ci') + '\n  extra:\n    runs-on: ubuntu-26.04\n    timeout-minutes: 60\n    steps:\n      - run: exit 1\n'
  assert.deepEqual(faults('ci', added), [
    'ci-gate does not need extra',
    'classify has no output for extra',
    'the list in classify.mjs lacks extra',
    'extra does not wait for classify',
    'extra does not follow classify',
  ])
})

test('ci.yml starts on every pull request into main', () => {
  assert.deepEqual(parse(read('ci')).on.pull_request, { branches: ['main'] })
})

test('ci.yml: a gate whose deciding step has a condition of its own is found', () => {
  const step = '      - name: Decide from the results of the jobs\n'
  const skipped = read('ci').replace(step, step + '        if: failure()\n')
  assert.deepEqual(faults('ci', skipped), ['ci-gate does not run the gate script'])
})

// The jobs that run Clippy, and what each adds to the command.
const clippy = { lint: '', 'windows-code': ' --target x86_64-pc-windows-gnu' }
const packages = ['clipboard-stand-in', 'conpty-capture', 'docs-check', 'mcp-peer', 'mock-provider', 'spell-peer']
const root = import.meta.dirname + '/../../..'

const stepsOf = id => parse(read('ci')).jobs[id]?.steps ?? []

// Runs a `run` text of the workflow in the shell that GitHub uses for `shell: bash`, with a
// `cargo` that only notes its arguments. It fails when they hold `failing`. `extra` adds variables.
function runWithCargo(t, script, failing, extra = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'cargo-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const log = join(folder, 'calls')
  writeFileSync(log, '')
  writeFileSync(join(folder, 'cargo'),
    '#!/bin/sh\necho "$*" >> "$CALLS"\ncase "$*" in *"$FAILING"*) exit 101 ;; esac\n', { mode: 0o755 })
  const env = { ...process.env, PATH: folder + delimiter + process.env.PATH, CALLS: log, FAILING: failing, ...extra }
  const { status } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', script], { cwd: root, env })
  return { status, calls: readFileSync(log, 'utf8').split('\n').filter(Boolean) }
}

for (const [id, target] of Object.entries(clippy)) {
  // The root twice: the second time the engine is built without its feature `testing`.
  const roots = ['--all-targets --locked', '--locked'].map(flags => `clippy ${flags} --keep-going${target}`)
  const ofPackages = packages.map(name =>
    `clippy --all-targets --locked --keep-going${target} --manifest-path tools/${name}/Cargo.toml -- -D warnings`)
  // The calls when the root commands in `failed` fail: each is followed by one for the cli alone.
  const calls = (failed = []) => [
    ...roots.flatMap(command => [
      `${command} -- -D warnings`,
      ...failed.includes(command) ? [`${command} -p ryuzi --no-deps -- -D warnings`] : [],
    ]),
    ...ofPackages,
  ]
  // A step with a condition of its own may be skipped in a green job, so it does not count.
  const script = () => stepsOf(id)
    .find(step => step.if === undefined && step.run?.includes('cargo clippy'))?.run ?? 'exit 127'
  const run = (t, failing) => runWithCargo(t, script(), failing)

  test(`ci.yml: ${id} runs Clippy for the root, with and without all targets, and for each package under tools/`, t => {
    assert.deepEqual(run(t, 'nothing fails'), { status: 0, calls: calls() })
  })

  // `${command} -- ` stands for one root command: no other call ends its flags so.
  for (const command of roots) {
    test(`ci.yml: ${id} also checks the cli alone, and everything else, when '${command}' fails`, t => {
      assert.deepEqual(run(t, `${command} -- `), { status: 1, calls: calls([command]) })
    })
  }

  test(`ci.yml: ${id} fails after checking every package when Clippy fails for tools/spell-peer`, t => {
    assert.deepEqual(run(t, 'tools/spell-peer'), { status: 1, calls: calls() })
  })

  test(`ci.yml: ${id} runs every command when each of them fails`, t => {
    assert.deepEqual(run(t, ''), { status: 1, calls: calls(roots) })
  })
}

test('ci.yml: lint runs the tests of the CI scripts, also after a warning', () => {
  const step = stepsOf('lint').find(step => step.run?.trim() === 'node --test tools/ci/test/*.test.mjs')
  assert.equal(step?.if, '${{ !cancelled() }}')
})

test('security.yml starts on pull requests into main, on pushes to main, every Saturday and by hand', () => {
  assert.deepEqual(parse(read('security')).on, {
    pull_request: { branches: ['main'] },
    push: { branches: ['main'] },
    schedule: [{ cron: '30 1 * * 6' }],
    workflow_dispatch: '',
  })
})

const secretsSteps = () => parse(read('security')).jobs.secrets.steps

test('security.yml: secrets reads the tree in every run and the commits in a pull request', () => {
  const steps = secretsSteps()
  assert.equal(steps[0].with['fetch-depth'], '0')
  const scans = steps.filter(step => step.run?.includes('"$RUNNER_TEMP/gitleaks"'))
  assert.deepEqual(scans.map(step => [/gitleaks" (\w+)/.exec(step.run)[1], step.if]), [
    ['dir', undefined],
    ['git', "${{ !cancelled() && github.event_name == 'pull_request' }}"],
  ])
  for (const { run } of scans) assert.match(run, / --redact /)
})

// Runs the step that installs Gitleaks. `curl` is replaced by one that writes a release of the test.
function install(t, sumOf) {
  const folder = mkdtempSync(join(tmpdir(), 'install-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const [bin, temp, release] = ['bin', 'temp', 'release.tar.gz'].map(name => join(folder, name))
  mkdirSync(bin)
  mkdirSync(temp)
  writeFileSync(join(folder, 'gitleaks'), 'the program')
  assert.equal(spawnSync('tar', ['-czf', release, '-C', folder, 'gitleaks']).status, 0)
  writeFileSync(join(bin, 'curl'), '#!/bin/sh\nwhile [ "$1" != --output ]; do shift; done\ncp "$RELEASE" "$2"\n')
  chmodSync(join(bin, 'curl'), 0o755)
  const step = secretsSteps().find(step => step.env?.SHA256)
  const { status } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', step.run], {
    env: {
      ...process.env, ...step.env, PATH: `${bin}:${process.env.PATH}`, RUNNER_TEMP: temp, RELEASE: release,
      SHA256: createHash('sha256').update(sumOf ?? readFileSync(release)).digest('hex'),
    },
  })
  return { status, installed: existsSync(join(temp, 'gitleaks')) }
}

test('security.yml: a release with the kept SHA-256 is installed', t => {
  assert.deepEqual(install(t), { status: 0, installed: true })
})

test('security.yml: a release with another SHA-256 fails and is not unpacked', t => {
  assert.deepEqual(install(t, 'another file'), { status: 1, installed: false })
})

// Runs a scan step on a pull request that git holds as GitHub does: HEAD merges it into main.
// `commits` has the files of each commit, null for a file that it deletes and { linkTo } for a symbolic
// link. `conflict` names a file that main adds too, so that the pull request ends in a merge that
// settles a conflict. Gitleaks is replaced by
// a program that logs `log`, reads the commits with git log as Gitleaks does, and finds the word PLANTED.
function scan(t, name, { commits = [{ 'a.txt': 'text\n' }], log = '1 commits scanned.', conflict } = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'scan-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const [repository, temp] = ['repository', 'temp'].map(name => join(folder, name))
  mkdirSync(repository)
  mkdirSync(temp)
  writeFileSync(join(temp, 'gitleaks'), `#!/bin/bash
echo "12:00AM INF $LOG" >&2
[ "$1" = git ] || exit 0
while [ "$1" != --log-opts ]; do shift; done
if git log -p -U0 $2 | LC_ALL=C grep -aq '^+.*PLANTED'; then echo 'planted: rule'; exit 1; fi
`)
  chmodSync(join(temp, 'gitleaks'), 0o755)
  const env = {
    ...process.env, RUNNER_TEMP: temp, LOG: log, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1',
    GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@example.invalid', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@example.invalid',
  }
  const git = (...args) => {
    const { status, stderr } = spawnSync('git', args, { cwd: repository, env, encoding: 'utf8' })
    assert.equal(status, 0, stderr)
  }
  const commit = files => {
    for (const [file, text] of Object.entries(files)) {
      rmSync(join(repository, file), { force: true })
      if (text?.linkTo) symlinkSync(text.linkTo, join(repository, file))
      else if (text !== null) writeFileSync(join(repository, file), text)
    }
    git('add', '-A')
    git('commit', '-qm', 'commit')
  }
  git('init', '-q', '-b', 'main')
  commit({ 'old.txt': 'old\n' })
  git('checkout', '-q', '-b', 'pull-request')
  commits.forEach(commit)
  if (conflict) {
    commit({ [conflict]: 'branch\n' })
    git('checkout', '-q', 'main')
    commit({ [conflict]: 'main\n' })
    git('checkout', '-q', 'pull-request')
    git('merge', '-q', '--no-commit', '-s', 'ours', 'main')
    commit({ [conflict]: 'both\n' })
  }
  git('checkout', '-q', '--detach', 'main')
  git('merge', '-q', '--no-ff', '-m', 'merge', 'pull-request')
  const { run } = secretsSteps().find(step => step.name === name)
  const { status, stdout, stderr } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', run],
    { cwd: repository, env, encoding: 'utf8' })
  return { status, output: stdout + stderr }
}

const theCommits = 'The commits of the pull request'

for (const name of ['The tree', theCommits]) {
  test(`security.yml: "${name}" is green when Gitleaks read everything and found nothing`, t => {
    const { status, output } = scan(t, name)
    assert.equal(status, 0, output)
  })

  for (const line of ['ERR error="stderr is not empty"', 'WRN skipping file: permission denied path=a.txt']) {
    test(`security.yml: "${name}" fails when Gitleaks exits 0 after it logged ${line}`, t => {
      assert.equal(scan(t, name, { log: `1 commits scanned.\n12:00AM ${line}` }).status, 1)
    })
  }
}

test('security.yml: the commits fail when Gitleaks read fewer of them than git has, and say what to repair', t => {
  const { status, output } = scan(t, theCommits, { commits: [{ 'a.txt': 'a\n' }, { 'b.txt': 'b\n' }] })
  assert.equal(status, 1)
  assert.match(output, /file name that ends in a backslash, or for a line over 64 KB in a commit message/)
})

test('security.yml: a pull request that only deletes a file is green', t => {
  const { status, output } = scan(t, theCommits, { commits: [{ 'old.txt': null }], log: '0 commits scanned.' })
  assert.equal(status, 0, output)
})

test('security.yml: a pull request that turns a symbolic link into an empty file is green', t => {
  const { status, output } = scan(t, theCommits, { commits: [{ link: { linkTo: 'old.txt' } }, { link: '' }] })
  assert.equal(status, 0, output)
})

// The counts are those of Gitleaks 8.30.1. It reads the merge in both cases, but it loses the commit
// of a diff when git's text about the conflict holds the word commit, and then does not count it.
for (const [conflict, count] of [['a.txt', 3], ['commit.txt', 2]]) {
  test(`security.yml: a pull request that settles a conflict in ${conflict} is green`, t => {
    const { status, output } = scan(t, theCommits, { conflict, log: `${count} commits scanned.` })
    assert.equal(status, 0, output)
  })
}

for (const [kind, files] of Object.entries({
  'a text file': { 'a.txt': 'PLANTED\n' },
  'a file with a NUL byte': { 'a.db': 'a\0b\nPLANTED\n' },
  'a file with the attribute -diff': { 'a.json': 'PLANTED\n', '.gitattributes': '*.json -diff\n' },
})) {
  test(`security.yml: a secret in ${kind} that a later commit deletes is found and printed`, t => {
    const { status, output } = scan(t, theCommits, { commits: [files, { [Object.keys(files)[0]]: null }] })
    assert.equal(status, 1)
    assert.match(output, /^planted: rule$/m)
  })
}

test('security.yml: a .gitleaksignore fails, because it would accept findings outside .gitleaks.toml', t => {
  assert.equal(scan(t, 'The tree', { commits: [{ '.gitleaksignore': 'a.txt:rule:1\n' }] }).status, 1)
})

// Ticket 06: what a push to main does, and what the classification needs.
test('ci.yml starts on a push to main too', () => {
  assert.deepEqual(parse(read('ci')).on.push, { branches: ['main'] })
})

test('ci.yml: classify has the history and names the commit to compare with', () => {
  const [checkout, step] = stepsOf('classify')
  assert.equal(checkout.with['fetch-depth'], '0')
  // In a pull request the checkout is GitHub's merge into main, whose first parent is main.
  assert.equal(step.env.BASE_COMMIT, "${{ github.event_name == 'pull_request' && 'HEAD^1' || github.event.before }}")
})

// The calls of cargo that the steps of the Linux suite make for an event.
function suiteCalls(t, event, failing = 'nothing fails') {
  const home = mkdtempSync(join(tmpdir(), 'home-'))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  // test.sh puts the folders of HOME before PATH, so HOME must not be the real one.
  const env = { GITHUB_EVENT_NAME: event, HOME: home, RYUZI_TEST_ROOT: join(home, 'root'), TEMP: join(home, 'root/tmp') }
  return stepsOf('linux-suite').filter(step => /test\.sh|cargo test/.test(step.run))
    .map(step => runWithCargo(t, step.run, failing, env))
}

const tested = packages.filter(name => name !== 'conpty-capture')
const suite = flags => [
  { status: 0, calls: [`test --locked ${flags}`] },
  { status: 0, calls: tested.map(name => `test --locked ${flags} --manifest-path tools/${name}/Cargo.toml`) },
]

test('ci.yml: on a push the Linux suite compiles every test program and runs none', t => {
  assert.deepEqual(suiteCalls(t, 'push'), suite('--no-fail-fast --no-run'))
})

test('ci.yml: in a pull request the Linux suite runs the tests', t => {
  assert.deepEqual(suiteCalls(t, 'pull_request'), suite('--no-fail-fast'))
})

test('ci.yml: on a push a test that does not compile makes its step of the Linux suite fail', t => {
  assert.deepEqual(suiteCalls(t, 'push', '').map(step => step.status), [101, 1])
})

// What each job that builds keeps for the next run.
const built = ['lint', 'windows-code', 'linux-suite']

for (const id of built) {
  test(`ci.yml: ${id} restores its build cache in every run, and only a push to main saves it`, () => {
    const steps = stepsOf(id)
    const caches = steps.filter(step => step.uses?.startsWith('actions/cache'))
    assert.deepEqual(caches.map(step => step.uses.split('@')[0]), ['actions/cache/restore', 'actions/cache/save'])
    const [restore, save] = caches
    assert.equal(restore.if, undefined)
    assert.equal(restore.id, 'cache')
    assert.equal(restore.with.path, 'target\ntools/*/target\n')
    assert.ok(restore.with.key.startsWith(`${id}-ubuntu-26.04-\${{ hashFiles(`), restore.with.key)
    // A cache under this key is never written again, so the key has to hold all that the build reads.
    for (const file of ['rust-toolchain.toml', '**/Cargo.lock', '**/Cargo.toml', '.github/workflows/ci.yml', 'tools/test/test.sh']) {
      assert.ok(restore.with.key.includes(`'${file}'`), `the key does not change with ${file}`)
    }
    assert.equal(save.if, "github.event_name == 'push' && steps.cache.outputs.cache-hit != 'true'")
    assert.deepEqual(save.with, { path: restore.with.path, key: '${{ steps.cache.outputs.cache-primary-key }}' })
    // Restored before the first build, and saved after the last step that builds.
    const builds = steps.map((step, i) => /cargo (clippy|test)|test\.sh/.test(step.run ?? '') ? i : -1).filter(i => i >= 0)
    assert.ok(steps.indexOf(restore) < builds[0] && steps.indexOf(save) > builds.at(-1))
  })
}

test('ci.yml: no other job of the workflow keeps a cache', () => {
  const others = Object.entries(parse(read('ci')).jobs).filter(([id]) => !built.includes(id))
  for (const [id, job] of others) assert.ok(!job.steps.some(step => step.uses?.startsWith('actions/cache')), id)
})

// Cargo takes a result for current when it is newer than its sources. A restored cache can hold
// results of Ryuzi's own crates that are newer than the checkout of this run.
for (const id of built) {
  test(`ci.yml: ${id} gives every tracked file the time of now right after it restored the cache`, t => {
    const steps = stepsOf(id)
    const step = steps[steps.findIndex(step => step.uses?.startsWith('actions/cache/restore@')) + 1]
    const folder = mkdtempSync(join(tmpdir(), 'times-'))
    t.after(() => rmSync(folder, { recursive: true, force: true }))
    // What cargo may read: sources, a build script and included files, also with names that a shell splits.
    const tracked = ['build.rs', 'src/lib.rs', 'tools/a tool/src/main.rs', 'tests/fixtures/with space.json',
      'tests/fixtures/grün.txt', '-dash.txt']
    // What the cache brought. A newer time here would hide a changed source again.
    const restored = ['target/debug/built', 'tools/a tool/target/built']
    const before = new Date('2001-01-01T00:00:00Z')
    for (const file of [...tracked, ...restored]) {
      mkdirSync(join(folder, file, '..'), { recursive: true })
      writeFileSync(join(folder, file), 'x\n')
      utimesSync(join(folder, file), before, before)
    }
    const env = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' }
    for (const args of [['init', '-q'], ['add', '--', ...tracked]]) {
      assert.equal(spawnSync('git', args, { cwd: folder, env }).status, 0)
    }
    const began = Date.now()
    assert.equal(step?.if, undefined)
    const { status } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', step?.run ?? 'exit 127'],
      { cwd: folder, env })
    assert.equal(status, 0, `the step after the restore, ${step?.name}, fails here`)
    const isNow = file => statSync(join(folder, file)).mtimeMs > began - 1000
    assert.deepEqual(tracked.filter(file => !isNow(file)), [])
    assert.deepEqual(restored.filter(isNow), [])
  })
}

// Ticket 07: the Windows and macOS suites.
test('ci.yml: a run by hand takes windows, macos or both', () => {
  const { systems } = parse(read('ci')).on.workflow_dispatch?.inputs ?? {}
  assert.deepEqual([systems?.type, systems?.required, systems?.options], ['choice', 'true', ['windows', 'macos', 'both']])
})

const jobOf = id => parse(read('ci')).jobs[id]

// The steps after the checkout and the toolchain: what they run, and when.
const suiteSteps = id => stepsOf(id).slice(2).map(({ run, shell, if: condition }) => ({ run, shell, if: condition }))

test('ci.yml: windows-suite runs the default lane and then, also after a failure, the tests of conpty-capture', () => {
  assert.equal(jobOf('windows-suite')?.['runs-on'], 'windows-2025')
  assert.deepEqual(suiteSteps('windows-suite'), [
    { run: './tools/test/test.ps1 --no-fail-fast', shell: 'pwsh', if: undefined },
    { run: 'cargo test --locked --no-fail-fast --manifest-path tools/conpty-capture/Cargo.toml', shell: undefined, if: '${{ !cancelled() }}' },
  ])
})

// The home folder of a Windows runner is on C: and its temporary folder lies inside it, under a
// short name that test.ps1 does not recognise. The suite refuses such a folder.
test('ci.yml: both steps of windows-suite take a temporary folder outside the home folder', () => {
  assert.deepEqual(stepsOf('windows-suite').slice(2).map(step => [step.env?.TEMP, step.env?.TMP]),
    Array(2).fill(['${{ runner.temp }}', '${{ runner.temp }}']))
})

test('ci.yml: macos-suite runs the default lane and then, also after a failure, Clippy for the root', t => {
  assert.equal(jobOf('macos-suite')?.['runs-on'], 'macos-26')
  const steps = stepsOf('macos-suite').slice(2)
  assert.deepEqual(steps.map(step => [step.if, step.shell]), [[undefined, undefined], ['${{ !cancelled() }}', undefined]])
  const home = mkdtempSync(join(tmpdir(), 'home-'))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  const env = { HOME: home, RYUZI_TEST_ROOT: join(home, 'root'), TEMP: join(home, 'root/tmp') }
  const calls = ['test --locked --no-fail-fast', 'clippy --all-targets --locked -- -D warnings']
  assert.deepEqual(steps.map(step => runWithCargo(t, step.run, 'nothing fails', env)), calls.map(call => ({ status: 0, calls: [call] })))
  // Each step fails with its command, and so does the job.
  assert.deepEqual(steps.map(step => runWithCargo(t, step.run, '', env).status), [101, 101])
})
