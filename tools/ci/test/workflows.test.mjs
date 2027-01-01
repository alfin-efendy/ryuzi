import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import { test } from 'node:test'
import { isDeepStrictEqual } from 'node:util'
import { workflows } from '../classify.mjs'
import { parse } from './yaml.mjs'

const read = name => readFileSync(import.meta.dirname + `/../../../.github/workflows/${name}.yml`, 'utf8')

// What each workflow has of its own. Every job has 60 minutes unless `minutes` names it, and no
// permissions of its own unless `permissions` names it.
const expected = {
  ci: { gate: 'ci-gate', shownAs: 'CI Gate', minutes: { 'linux-suite': 90, 'windows-suite': 120, 'macos-suite': 120 } },
  security: {
    gate: 'security-gate', shownAs: 'Security Gate', minutes: {},
    permissions: { codeql: { contents: 'read', 'security-events': 'write' } },
  },
}

// The rules that every workflow follows, as a list of what breaks them.
function faults(name, text) {
  const { gate, shownAs, minutes, permissions: ofJobs = {} } = expected[name]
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
    check(isDeepStrictEqual(job.permissions, ofJobs[id]), `${id} has other permissions than it may`)
    check(job['timeout-minutes'] === String(minutes[id] ?? 60), `${id} has the wrong time limit`)
  }
  return found
}

for (const name of Object.keys(workflows)) {
  test(`${name}.yml follows the rules of the workflows`, () => assert.deepEqual(faults(name, read(name)), []))
}

// The rules run over the workflows of classify.mjs alone, and GitHub runs every file of the folder.
test('.github/workflows holds no workflow file that the rules do not check', () => {
  const files = readdirSync(import.meta.dirname + '/../../../.github/workflows').filter(file => /\.ya?ml$/.test(file))
  assert.deepEqual(files.sort(), Object.keys(workflows).map(name => `${name}.yml`).sort())
})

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

const jobOf = id => parse(read('ci')).jobs[id]
const stepsOf = id => jobOf(id)?.steps ?? []

// Runs a `run` text of the workflow in the shell that GitHub uses for `shell: bash`, with a
// `cargo` that only notes its arguments. It fails when they hold `failing`. `extra` adds variables.
// `cargo metadata` it answers with the file that METADATA names, and does not note it.
function runWithCargo(t, script, failing, extra = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'cargo-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const log = join(folder, 'calls')
  writeFileSync(log, '')
  writeFileSync(join(folder, 'cargo'),
    '#!/bin/sh\n[ "$1" = metadata ] && exec cat "$METADATA"\necho "$*" >> "$CALLS"\ncase "$*" in *"$FAILING"*) exit 101 ;; esac\n', { mode: 0o755 })
  const env = { ...process.env, PATH: folder + delimiter + process.env.PATH, CALLS: log, FAILING: failing, ...extra }
  const { status } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', script], { cwd: root, env })
  return { status, calls: readFileSync(log, 'utf8').split('\n').filter(Boolean) }
}

// Ticket 18: the limit of R28 is switched on in the commands without --all-targets alone, so that
// no test is held to it.
const limit = ' -D clippy::cognitive_complexity'

for (const [id, target] of Object.entries(clippy)) {
  // The root twice: the second time the engine is built without its feature `testing`.
  const roots = [['--all-targets --locked', ''], ['--locked', limit]]
    .map(([flags, denied]) => ({ command: `clippy ${flags} --keep-going${target}`, denied: `-D warnings${denied}` }))
  const ofPackages = packages.flatMap(name => [['--all-targets --locked', ''], ['--locked', limit]].map(([flags, denied]) =>
    `clippy ${flags} --keep-going${target} --manifest-path tools/${name}/Cargo.toml -- -D warnings${denied}`))
  // The calls when the root commands in `failed` fail: each is followed by one for the cli alone.
  const calls = (failed = []) => [
    ...roots.flatMap(({ command, denied }) => [
      `${command} -- ${denied}`,
      ...failed.includes(command) ? [`${command} -p ryuzi --no-deps -- ${denied}`] : [],
    ]),
    ...ofPackages,
  ]
  // A step with a condition of its own may be skipped in a green job, so it does not count.
  const script = () => stepsOf(id)
    .find(step => step.if === undefined && step.run?.includes('cargo clippy'))?.run ?? 'exit 127'
  const run = (t, failing) => runWithCargo(t, script(), failing)

  test(`ci.yml: ${id} runs Clippy for the root and each package under tools/, with all targets and with the limit of R28 without them`, t => {
    assert.deepEqual(run(t, 'nothing fails'), { status: 0, calls: calls() })
  })

  // `${command} -- ` stands for one root command: no other call ends its flags so.
  for (const { command } of roots) {
    test(`ci.yml: ${id} also checks the cli alone, and everything else, when '${command}' fails`, t => {
      assert.deepEqual(run(t, `${command} -- `), { status: 1, calls: calls([command]) })
    })
  }

  // Each of the two commands of a package alone.
  for (const command of ofPackages.filter(command => command.includes('tools/spell-peer'))) {
    test(`ci.yml: ${id} fails after checking every package when '${command}' fails`, t => {
      assert.deepEqual(run(t, command), { status: 1, calls: calls() })
    })
  }

  test(`ci.yml: ${id} runs every command when each of them fails`, t => {
    assert.deepEqual(run(t, ''), { status: 1, calls: calls(roots.map(root => root.command)) })
  })
}

test('clippy.toml holds the limit of R28', () => {
  assert.match(readFileSync(join(root, 'clippy.toml'), 'utf8'), /^cognitive-complexity-threshold = 25$/m)
})

// Ticket 18: copies (R26) and unused dependencies (R27) in the job `lint`.
const lintStep = name => stepsOf('lint').find(step => step.name === name)

test('ci.yml: lint installs jscpd 5.4.4 and cargo-machete 0.10.1 with the SHA-256 kept for them', () => {
  assert.deepEqual(stepsOf('lint').filter(step => step.env?.SHA256).map(step => [step.env.URL, step.env.SHA256]), [
    ['https://github.com/kucherenko/jscpd/releases/download/v5.4.4/jscpd-linux-x64-gnu.tar.gz',
      '14c45e3a679b358548d7c27b2c495bb24cd11bd2619b65cbe4dacffca9655941'],
    ['https://github.com/bnjbvr/cargo-machete/releases/download/v0.10.1/cargo-machete-v0.10.1-x86_64-unknown-linux-musl.tar.gz',
      '785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5'],
  ])
})

// The release of cargo-machete holds its program in a folder with the name of the release.
for (const [program, folder] of [['jscpd', false], ['cargo-machete', true]]) {
  test(`ci.yml: a release of ${program} with the kept SHA-256 is installed`, t => {
    assert.deepEqual(install(t, undefined, 'lint', program, { workflow: 'ci', folder }), { status: 0, installed: true })
  })

  test(`ci.yml: a release of ${program} with another SHA-256 fails and is not unpacked`, t => {
    assert.deepEqual(install(t, 'another file', 'lint', program, { workflow: 'ci', folder }), { status: 1, installed: false })
  })
}

test('ci.yml: a finding of one check of lint keeps no other check of the job from running', () => {
  const steps = stepsOf('lint')
  const after = steps.slice(steps.findIndex(step => step.run?.includes('cargo clippy')) + 1)
    .filter(step => !step.uses?.startsWith('actions/cache/'))
  assert.deepEqual(after.map(step => [step.name, step.if]), [
    'Install jscpd 5.4.4', 'Copies', 'Install cargo-machete 0.10.1', 'Unused dependencies', 'Tests of the CI scripts',
  ].map(name => [name, '${{ !cancelled() }}']))
})

// jscpd reads .jscpd.json of the folder that it starts in.
test('.jscpd.json counts copies in the product code as R26 says, and fails when it finds no file', () => {
  const { ignore, ...settings } = JSON.parse(readFileSync(join(root, '.jscpd.json'), 'utf8'))
  assert.deepEqual(settings, {
    path: ['apps', 'crates', 'tools'], format: ['rust'], minLines: 5, minTokens: 70, mode: 'weak', threshold: 1,
    reporters: ['console'],
    // Above 1 MB jscpd leaves a file out without a word.
    maxSize: '10mb',
    failOnEmpty: true,
  })
  assert.deepEqual(ignore, ['**/tests/**', '**/tests.rs', '**/*_tests.rs', '**/target/**'])
})

// Runs a check step of lint with `program` replaced by one that notes its arguments, writes `log`
// to stderr and ends with `exit`. `cargo` only notes its arguments, and fails when they hold `failing`.
function lintCheck(t, step, program, { log = '', exit = 0, failing = 'nothing fails' } = {}) {
  const temp = mkdtempSync(join(tmpdir(), 'lint-'))
  t.after(() => rmSync(temp, { recursive: true, force: true }))
  const calls = join(temp, 'calls')
  writeFileSync(calls, '')
  writeFileSync(join(temp, program),
    `#!/bin/sh\necho "${program} $*" >> "$CALLS"\nprintf '%s\\n' "$LOG" >&2\nexit "$STATUS"\n`, { mode: 0o755 })
  writeFileSync(join(temp, 'cargo'),
    '#!/bin/sh\necho "cargo $*" >> "$CALLS"\ncase "$*" in *"$FAILING"*) exit 101 ;; esac\n', { mode: 0o755 })
  const { status } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', lintStep(step)?.run ?? 'exit 127'],
    { cwd: root, env: { ...process.env, PATH: temp + delimiter + process.env.PATH, RUNNER_TEMP: temp, CALLS: calls,
      LOG: log, STATUS: String(exit), FAILING: failing } })
  return { status, calls: readFileSync(calls, 'utf8').split('\n').filter(Boolean).map(call => call.trim()) }
}

test('ci.yml: the copies are counted with the settings of .jscpd.json alone, and jscpd decides the step', t => {
  assert.deepEqual(lintCheck(t, 'Copies', 'jscpd'), { status: 0, calls: ['jscpd'] })
  assert.equal(lintCheck(t, 'Copies', 'jscpd', { exit: 1 }).status, 1)
})

const unused = (t, options) => lintCheck(t, 'Unused dependencies', 'cargo-machete', options)
const locked = manifest => `cargo metadata --locked --all-features --format-version 1 --manifest-path ${manifest}`
const manifests = ['Cargo.toml', ...packages.map(name => `tools/${name}/Cargo.toml`)]

// Without a folder cargo-machete reads each Cargo.toml below the root, those of tools/ too. Only
// with --with-metadata does it read more than [dependencies], and then it has cargo resolve each
// package without --locked: a Cargo.lock that is behind its Cargo.toml would be written again.
test('ci.yml: the unused dependencies of every table are searched, after cargo found each Cargo.lock up to date', t => {
  assert.deepEqual(unused(t), { status: 0, calls: [...manifests.map(locked), 'cargo-machete --with-metadata'] })
  assert.equal(unused(t, { exit: 1 }).status, 1)
})

for (const manifest of ['Cargo.toml', 'tools/spell-peer/Cargo.toml']) {
  test(`ci.yml: cargo-machete does not start when cargo cannot take the Cargo.lock of ${manifest} as it is`, t => {
    const { status, calls } = unused(t, { failing: `--manifest-path ${manifest}` })
    assert.notEqual(status, 0)
    assert.deepEqual(calls, manifests.slice(0, manifests.indexOf(manifest) + 1).map(locked))
  })
}

// cargo-machete 0.10.1 exits 0 after a manifest or metadata that it cannot read, and only says so.
test('ci.yml: the step of cargo-machete fails when it could not read a manifest and exits 0', t => {
  const log = 'error when handling ./tools/docs-check/Cargo.toml: `cargo metadata` exited with an error'
  assert.equal(unused(t, { log }).status, 1)
})

// The names under [workspace.dependencies] of `workspace` that none of the manifests in `members`
// takes over. cargo-machete reads only the manifests of packages, so it does not see these.
function untaken(workspace, members) {
  const table = workspace.split(/^\[/m).find(part => part.startsWith('workspace.dependencies]'))?.replace(/.*/, '') ?? ''
  const names = [...table.matchAll(/^([\w-]+)\s*[.=]/gm), ...workspace.matchAll(/^\[workspace\.dependencies\.([\w-]+)\]/gm)]
  return names.map(([, name]) => name).filter(name => {
    const takes = new RegExp(`^${name}(\\.workspace|\\s*=\\s*\\{[^}]*\\bworkspace)\\s*=\\s*true`, 'm')
    return !members.some(member => takes.test(member))
  })
}

test('a name under [workspace.dependencies] that no member takes over is found', () => {
  const workspace = '[workspace]\nmembers = []\n\n[workspace.dependencies]\n# url = "1"\ndotted = "1"\n'
    + 'inline = { version = "1" }\nleft = "1"\nown-version = "1"\n\n[workspace.dependencies.table]\nversion = "1"\n\n[profile.dev]\nopt-level = 1\n'
  const members = [
    '[dependencies]\ndotted.workspace = true\n# left.workspace = true\nown-version = "1"\n',
    '[dev-dependencies]\ninline = { features = [\n  "a",\n], workspace = true }\n',
  ]
  assert.deepEqual(untaken(workspace, members), ['left', 'own-version', 'table'])
})

test('each name under [workspace.dependencies] is taken over by a member', () => {
  const text = path => readFileSync(path, 'utf8')
  const members = metadata().packages.map(({ manifest_path }) => text(manifest_path))
  assert.deepEqual(untaken(text(join(root, 'Cargo.toml')), members), [])
})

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

// Runs the step that installs a program, by default Gitleaks. `curl` is replaced by one that writes a release of the test.
// `folder` says that the release holds the program in a folder with the name of the release.
function install(t, sumOf, job = 'secrets', program = 'gitleaks', { workflow = 'security', folder: inFolder = false } = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'install-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const [bin, temp, release] = ['bin', 'temp', 'release.tar.gz'].map(name => join(folder, name))
  mkdirSync(bin)
  mkdirSync(temp)
  writeFileSync(join(folder, program), 'the program')
  // A release with a folder holds it under the name of its file.
  const step = parse(read(workflow)).jobs[job]?.steps.find(step => step.env?.SHA256 && step.env.URL.includes(program))
    ?? { run: 'exit 127', env: { URL: '' } }
  const entry = inFolder ? `${step.env.URL.split('/').at(-1).replace('.tar.gz', '')}/${program}` : program
  if (inFolder) {
    mkdirSync(join(folder, entry, '..'), { recursive: true })
    writeFileSync(join(folder, entry), 'the program')
  }
  assert.equal(spawnSync('tar', ['-czf', release, '-C', folder, entry]).status, 0)
  writeFileSync(join(bin, 'curl'), '#!/bin/sh\nwhile [ "$1" != --output ]; do shift; done\ncp "$RELEASE" "$2"\n')
  chmodSync(join(bin, 'curl'), 0o755)
  const { status } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', step.run], {
    env: {
      ...process.env, ...step.env, PATH: `${bin}:${process.env.PATH}`, RUNNER_TEMP: temp, RELEASE: release,
      SHA256: createHash('sha256').update(sumOf ?? readFileSync(release)).digest('hex'),
    },
  })
  return { status, installed: existsSync(join(temp, program)) }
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

// The jobs that run the default lane, and the packages under tools/ whose tests each of them also runs.
const suites = {
  'linux-suite': packages.filter(name => name !== 'conpty-capture'),
  'windows-suite': ['conpty-capture'],
  'macos-suite': [],
}

// Each suite runs as several jobs, one for each part of its matrix.
const partsOf = suite => jobOf(suite).strategy?.matrix.part ?? []

// What `cargo metadata` says of the root workspace.
let described
function metadata() {
  if (!described) {
    const { status, stdout, stderr } = spawnSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'],
      { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
    assert.equal(status, 0, stderr)
    described = JSON.parse(stdout)
  }
  return structuredClone(described)
}

// The test programs that `cargo test` runs when nothing selects any.
const programsOf = described => described.packages.flatMap(({ name: of, targets }) => targets.flatMap(target => [
  ...target.test ? [`${of} ${target.kind[0]} ${target.name}`] : [],
  ...target.doctest ? [`${of} doc ${target.name}`] : [],
]))

// The programs that one `cargo test` of the root selects among `all`.
function selected(call, all) {
  const [command, locked, ...flags] = call.split(' ')
  assert.deepEqual([command, locked], ['test', '--locked'], call)
  const wanted = []
  for (let i = 0; i < flags.length; i++) {
    if (flags[i] === '--lib') wanted.push(/ lib /)
    else if (flags[i] === '--bins') wanted.push(/ bin /)
    else if (flags[i] === '--doc') wanted.push(/ doc /)
    else if (flags[i] === '--test') {
      const found = new RegExp(` test ${flags[++i]}$`)
      assert.ok(all.some(program => found.test(program)), `no test program is named ${flags[i]}`)
      wanted.push(found)
    } else assert.ok(['--no-fail-fast', '--no-run'].includes(flags[i]), `${flags[i]} in: ${call}`)
  }
  return wanted.length > 0 ? all.filter(program => wanted.some(one => one.test(program))) : all
}

// Whether the job of a part runs a step that builds or tests. Only these two conditions are understood.
function stepRuns(step, part) {
  if (step.if === undefined || step.if === '${{ !cancelled() }}') return true
  const [, only] = /^\$\{\{ !cancelled\(\) && matrix\.part == '([\w+-]+)' \}\}$/.exec(step.if) ?? assert.fail(step.if)
  return only === part
}

// The steps of a suite that build or test, as the job of `part` runs them for an event, with their calls
// of cargo. The Windows suite starts test.sh here, as suite.mjs does on every other system.
function stepsRunBy(t, suite, part, event, { failing = 'nothing fails', described = metadata() } = {}) {
  const home = mkdtempSync(join(tmpdir(), 'home-'))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  const file = join(home, 'metadata.json')
  writeFileSync(file, JSON.stringify(described))
  // test.sh puts the folders of HOME before PATH, so HOME must not be the real one.
  const env = { GITHUB_EVENT_NAME: event, HOME: home, RYUZI_TEST_ROOT: join(home, 'root'), TEMP: join(home, 'root/tmp'), METADATA: file }
  return stepsOf(suite).filter(step => /suite\.mjs|test\.sh|cargo test/.test(step.run) && stepRuns(step, part))
    .map(step => {
      const given = Object.fromEntries(Object.entries(step.env ?? {}).map(([name, value]) => [name, value.replace('${{ matrix.part }}', part)]))
      return runWithCargo(t, step.run, failing, { ...given, ...env })
    })
}

const isTool = call => call.includes('--manifest-path')

// How often a suite runs each program of the root and each of its packages under tools/ in one run of the workflow.
function counted(t, suite, event, described = metadata()) {
  const all = programsOf(described)
  const counts = Object.fromEntries([...all, ...suites[suite]].map(name => [name, 0]))
  for (const part of partsOf(suite)) {
    for (const { status, calls } of stepsRunBy(t, suite, part, event, { described })) {
      assert.equal(status, 0, `${part}: ${calls}`)
      for (const call of calls) {
        const names = isTool(call) ? [/tools\/([\w-]+)\/Cargo\.toml/.exec(call)[1]] : selected(call, all)
        for (const name of names) counts[name]++
      }
    }
  }
  return counts
}

const notOnce = counts => Object.entries(counts).filter(([, count]) => count !== 1)

for (const suite of Object.keys(suites)) {
  test(`ci.yml: ${suite} is several jobs, and a failing one does not cancel the others`, () => {
    assert.ok(partsOf(suite).length > 1, `parts: ${partsOf(suite)}`)
    assert.equal(jobOf(suite).strategy['fail-fast'], 'false')
  })

  for (const event of ['pull_request', 'workflow_dispatch']) {
    test(`ci.yml: for the event ${event} each test program and each tool of ${suite} runs in exactly one of its jobs`, t => {
      const counts = counted(t, suite, event)
      for (const name of ['ryuzi-engine lib ryuzi_engine', 'ryuzi-engine doc ryuzi_engine', 'ryuzi bin ryuzi', 'ryuzi test print']) {
        assert.ok(Object.hasOwn(counts, name), `cargo metadata does not name ${name}`)
      }
      assert.deepEqual(notOnce(counts), [])
      const calls = partsOf(suite).flatMap(part => stepsRunBy(t, suite, part, event).flatMap(step => step.calls))
      assert.deepEqual(calls.filter(call => call.includes('--no-run') || !call.startsWith('test --locked --no-fail-fast')), [])
    })
  }

  test(`ci.yml: a test program that no job names runs in exactly one job of ${suite}`, t => {
    const described = metadata()
    described.packages.find(one => one.name === 'ryuzi').targets.push({ name: 'new_program', kind: ['test'], test: true, doctest: false })
    const counts = counted(t, suite, 'pull_request', described)
    assert.equal(counts['ryuzi test new_program'], 1)
  })

  test(`ci.yml: on a push ${suite} compiles each test program in one job and runs none`, t => {
    const calls = partsOf(suite).flatMap(part => stepsRunBy(t, suite, part, 'push').flatMap(step => step.calls))
    assert.deepEqual(calls.filter(call => !/^test --locked --no-fail-fast (.* )?--no-run( |$)/.test(call)), [])
    // Cargo cannot compile the doc tests without running them.
    assert.deepEqual(notOnce(counted(t, suite, 'push')), [['ryuzi-engine doc ryuzi_engine', 0]])
  })

  test(`ci.yml: a failing command makes its step of ${suite} fail and keeps no other command from running`, t => {
    for (const event of ['pull_request', 'push']) {
      for (const part of partsOf(suite)) {
        const passing = stepsRunBy(t, suite, part, event)
        const failing = stepsRunBy(t, suite, part, event, { failing: '' })
        assert.deepEqual(failing.map(step => step.calls), passing.map(step => step.calls), part)
        assert.deepEqual(failing.map(step => step.status === 0), passing.map(() => false), part)
      }
    }
  })

  test(`ci.yml: one failing command alone makes its step of ${suite} fail`, t => {
    for (const event of ['pull_request', 'push']) {
      for (const part of partsOf(suite)) {
        const passing = stepsRunBy(t, suite, part, event)
        for (const call of passing.flatMap(step => step.calls)) {
          const statuses = stepsRunBy(t, suite, part, event, { failing: call }).map(step => step.status === 0)
          assert.deepEqual(statuses, passing.map(step => !step.calls.includes(call)), `${part}: ${call}`)
        }
      }
    }
  })
}

test('suite.mjs gives cargo the arguments after what the part selects, those after -- too', t => {
  const home = mkdtempSync(join(tmpdir(), 'home-'))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  const file = join(home, 'metadata.json')
  writeFileSync(file, JSON.stringify(metadata()))
  const env = { HOME: home, RYUZI_TEST_ROOT: join(home, 'root'), TEMP: join(home, 'root/tmp'), METADATA: file }
  for (const part of [...partsOf('linux-suite'), 'cli-root+rest']) {
    const run = args => runWithCargo(t, `node tools/ci/suite.mjs ${part}${args}`, 'nothing fails', env)
    const [alone, given] = [run(''), run(' -- --nocapture')]
    assert.equal(given.status, 0, part)
    assert.deepEqual(given.calls, alone.calls.map(call => `${call} -- --nocapture`), part)
  }
})

test('suite.mjs refuses a part that it does not have, and names it', () => {
  for (const [given, named] of [['nothing', 'nothing'], ['constructor', 'constructor'], ['rest+nothing', 'nothing'], ['', '']]) {
    const { status, stderr } = spawnSync(process.execPath, [join(root, 'tools/ci/suite.mjs'), given], { encoding: 'utf8' })
    assert.equal(status, 1)
    assert.match(stderr, new RegExp(`no part is named ${named}\\n`))
  }
})

// test.ps1 enters the developer shell of Visual Studio, without which nothing of Ryuzi builds there.
test('suite.mjs starts test.ps1 in PowerShell on Windows, and fails when it fails', t => {
  const folder = mkdtempSync(join(tmpdir(), 'windows-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const calls = join(folder, 'calls')
  writeFileSync(join(folder, 'pwsh'), '#!/bin/sh\necho "$*" >> "$CALLS"\nexit "$STATUS"\n', { mode: 0o755 })
  const onWindows = "data:text/javascript,Object.defineProperty(process,'platform',{value:'win32'})"
  for (const exit of [0, 101]) {
    writeFileSync(calls, '')
    const { status } = spawnSync(process.execPath, ['--import', onWindows, join(root, 'tools/ci/suite.mjs'), 'background', '--no-run'],
      { env: { ...process.env, PATH: folder + delimiter + process.env.PATH, CALLS: calls, STATUS: String(exit) } })
    assert.equal(status, exit === 0 ? 0 : 1)
    assert.equal(readFileSync(calls, 'utf8'), `-File ${join(root, 'tools/test/test.ps1')} --no-fail-fast --bins --test background --no-run\n`)
  }
})

// What each job that builds keeps for the next run: the image and the files that its key names beside
// those that every job reads. One part of the Windows suite and of the macOS suite keeps what all parts
// of it read. A run by hand, which is the only one of those two before the variable is set, keeps it too.
const onPush = "github.event_name == 'push' && steps.cache.outputs.cache-hit != 'true'"
const by = part => `github.event_name != 'pull_request' && matrix.part == '${part}' && steps.cache.outputs.cache-hit != 'true'`
const built = {
  lint: { image: 'ubuntu-26.04', files: ['tools/test/test.sh'], saves: onPush },
  'windows-code': { image: 'ubuntu-26.04', files: ['tools/test/test.sh'], saves: onPush },
  'linux-suite': { image: 'ubuntu-26.04', files: ['tools/test/test.sh'], saves: onPush, ownForEachPart: true },
  'windows-suite': { image: 'windows-2025', files: ['tools/test/test.ps1', 'tools/cmake/no-asm-toolchain.cmake'], saves: by('rest') },
  'macos-suite': { image: 'macos-26', files: ['tools/test/test.sh'], saves: by('cli-root+rest') },
}

for (const [id, { image, files, saves, ownForEachPart = false }] of Object.entries(built)) {
  test(`ci.yml: ${id} restores its build cache in every run, and no pull request saves it`, () => {
    const steps = stepsOf(id)
    const caches = steps.filter(step => step.uses?.startsWith('actions/cache'))
    assert.deepEqual(caches.map(step => step.uses.split('@')[0]), ['actions/cache/restore', 'actions/cache/save'])
    const [restore, save] = caches
    assert.equal(jobOf(id)['runs-on'], image)
    assert.equal(restore.if, undefined)
    assert.equal(restore.id, 'cache')
    assert.equal(restore.with.path, 'target\ntools/*/target\n')
    assert.ok(restore.with.key.startsWith(`${id}-${image}-\${{ hashFiles(`), restore.with.key)
    assert.equal(restore.with.key.includes('matrix.part'), ownForEachPart, restore.with.key)
    // A cache under this key is never written again, so the key has to hold all that the build reads.
    for (const file of ['rust-toolchain.toml', '**/Cargo.lock', '**/Cargo.toml', '.github/workflows/ci.yml', ...files]) {
      assert.ok(restore.with.key.includes(`'${file}'`), `the key does not change with ${file}`)
      assert.ok(file.includes('*') || existsSync(join(root, file)), `there is no ${file}`)
    }
    assert.equal(save.if, saves)
    assert.deepEqual(save.with, { path: restore.with.path, key: '${{ steps.cache.outputs.cache-primary-key }}' })
    // Restored before the first build, and saved after the last step that builds.
    const builds = steps.map((step, i) => /cargo (clippy|test)|suite\.mjs/.test(step.run ?? '') ? i : -1).filter(i => i >= 0)
    assert.ok(steps.indexOf(restore) < builds[0] && steps.indexOf(save) > builds.at(-1))
    // The test programs are large, and cargo builds them again in every run.
    if (Object.hasOwn(suites, id)) {
      const clean = steps[steps.indexOf(save) - 1]
      assert.deepEqual([clean.if, clean.run], [saves, 'cargo clean -p ryuzi -p ryuzi-engine'])
    }
  })
}

test('ci.yml: no other job of the workflow keeps a cache', () => {
  const others = Object.entries(parse(read('ci')).jobs).filter(([id]) => !Object.hasOwn(built, id))
  for (const [id, job] of others) assert.ok(!job.steps.some(step => step.uses?.startsWith('actions/cache')), id)
})

// Cargo takes a result for current when it is newer than its sources. A restored cache can hold
// results of Ryuzi's own crates that are newer than the checkout of this run.
for (const id of Object.keys(built)) {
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

// The home folder of a Windows runner is on C: and its temporary folder lies inside it, under a
// short name that test.ps1 does not recognise. The suite refuses such a folder.
test('ci.yml: each step of windows-suite that tests takes a temporary folder outside the home folder', () => {
  const steps = stepsOf('windows-suite').filter(step => /suite\.mjs|cargo test/.test(step.run))
  assert.deepEqual(steps.map(step => [step.env?.TEMP, step.env?.TMP]), Array(2).fill(['${{ runner.temp }}', '${{ runner.temp }}']))
})

// Only on macOS does the code for macOS alone compile.
test('ci.yml: one job of macos-suite runs Clippy for the root, also after a failing test and on a push', t => {
  const steps = stepsOf('macos-suite').filter(step => step.run?.includes('cargo clippy'))
  assert.deepEqual(steps.map(step => step.if), ["${{ !cancelled() && matrix.part == 'cli-root+rest' }}"])
  assert.ok(partsOf('macos-suite').includes('cli-root+rest'))
  const [{ run }] = steps
  assert.deepEqual(runWithCargo(t, run, 'nothing fails'), { status: 0, calls: ['clippy --all-targets --locked -- -D warnings'] })
  assert.equal(runWithCargo(t, run, '').status, 101)
})

// Ticket 10: the check of the workflow files.
const workflowSteps = () => parse(read('security')).jobs.workflows?.steps ?? []
const stepNamed = name => workflowSteps().find(step => step.name === name)

test('security.yml: workflows installs actionlint 1.7.12 and zizmor 1.34.0 with the SHA-256 kept for them', () => {
  assert.deepEqual(workflowSteps().filter(step => step.env?.SHA256).map(step => [step.env.URL, step.env.SHA256]), [
    ['https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz',
      '8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8'],
    ['https://github.com/zizmorcore/zizmor/releases/download/v1.34.0/zizmor-x86_64-unknown-linux-gnu.tar.gz',
      '00033f081cb32597a3b65c1eb127d463fa2ea3a568ff3f0c0a0b7eeb4c0fed50'],
  ])
})

for (const program of ['actionlint', 'zizmor']) {
  test(`security.yml: a release of ${program} with the kept SHA-256 is installed`, t => {
    assert.deepEqual(install(t, undefined, 'workflows', program), { status: 0, installed: true })
  })

  test(`security.yml: a release of ${program} with another SHA-256 fails and is not unpacked`, t => {
    assert.deepEqual(install(t, 'another file', 'workflows', program), { status: 1, installed: false })
  })
}

test('security.yml: a failure of one program of workflows, or of its download, does not keep the other from running', () => {
  assert.deepEqual(workflowSteps().slice(1).map(step => [step.name, step.if]), [
    ['Install shellcheck', undefined],
    ['Install actionlint 1.7.12', undefined],
    ['actionlint', undefined],
    ['Install zizmor 1.34.0', '${{ !cancelled() }}'],
    ['zizmor', '${{ !cancelled() }}'],
  ])
})

// The runner installs it from the Ubuntu of its image, which fixes its version.
test('security.yml: workflows installs shellcheck with apt', () => {
  assert.equal(stepNamed('Install shellcheck')?.run,
    'sudo apt-get update\nsudo apt-get install --yes --no-install-recommends shellcheck\n')
})

// Runs a check step of workflows in a repository that tracks `files`. The program of the step is
// replaced by one that notes its arguments, writes `log` and ends with `exit`. The step of actionlint
// finds no other program than the shellcheck of the test, and none without `shellcheck`.
function check(t, program, { files = ['.github/workflows/ci.yml'], log = '', exit = 0, shellcheck = true } = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'check-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const [repository, temp, calls] = ['repository', 'temp', 'calls'].map(name => join(folder, name))
  mkdirSync(temp)
  const bin = join(folder, 'bin')
  mkdirSync(bin)
  if (shellcheck) writeFileSync(join(bin, 'shellcheck'), '#!/bin/sh\n', { mode: 0o755 })
  writeFileSync(calls, '')
  writeFileSync(join(temp, program),
    '#!/bin/sh\nfor a in "$@"; do echo "$a" >> "$CALLS"; done\nprintf \'%s\\n\' "$LOG" >&2\nexit "$STATUS"\n', { mode: 0o755 })
  for (const file of files) {
    mkdirSync(join(repository, file, '..'), { recursive: true })
    writeFileSync(join(repository, file), 'x\n')
  }
  const env = {
    ...process.env, RUNNER_TEMP: temp, CALLS: calls, LOG: log, STATUS: String(exit), GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1',
  }
  for (const args of [['init', '-q'], ['add', '-f', '-A']]) assert.equal(spawnSync('git', args, { cwd: repository, env }).status, 0)
  const path = program === 'actionlint' ? bin : bin + delimiter + process.env.PATH
  const { status, stdout, stderr } = spawnSync('/bin/bash',
    ['--noprofile', '--norc', '-eo', 'pipefail', '-c', stepNamed(program)?.run ?? 'exit 127'],
    { cwd: repository, env: { ...env, PATH: path }, encoding: 'utf8' })
  return { status, output: stdout + stderr, args: readFileSync(calls, 'utf8').split('\n').filter(Boolean) }
}

// Without arguments actionlint reads every file in .github/workflows. It gives each `run:` to
// shellcheck, and would also run pyflakes if the image holds it.
test('security.yml: actionlint reads every workflow file, with shellcheck and without pyflakes', t => {
  const { status, args } = check(t, 'actionlint')
  assert.deepEqual({ status, args }, { status: 0, args: ['-pyflakes='] })
})

// actionlint leaves out the shell of `run:` without a word when it finds no shellcheck.
test('security.yml: the step of actionlint fails when shellcheck is missing', t => {
  const { status, output, args } = check(t, 'actionlint', { shellcheck: false })
  assert.deepEqual({ status, args }, { status: 1, args: [] })
  assert.match(output, /shellcheck is missing/)
})

test('security.yml: a finding of actionlint fails its step', t => {
  assert.equal(check(t, 'actionlint', { exit: 1 }).status, 1)
})

test('security.yml: zizmor reads every workflow file and composite action, and no other file', t => {
  const read = ['.github/actions/a/action.yml', '.github/workflows/a b.yaml', '.github/workflows/ci.yml', 'action.yaml', 'tools/x/action.yml']
  const { status, args } = check(t, 'zizmor', { files: [...read, '.github/dependabot.yml', '.github/actionlint.yaml', 'my-action.yml'] })
  assert.equal(status, 0)
  assert.deepEqual(args.filter(arg => /\.ya?ml$/.test(arg)).sort(), read)
})

test('security.yml: zizmor hides no finding, takes no list of accepted ones and asks GitHub', t => {
  const { args } = check(t, 'zizmor')
  for (const flag of ['--persona=auditor', '--no-config', '--strict-collection']) assert.ok(args.includes(flag), flag)
  assert.deepEqual(args.filter(arg => /^(-o$|--(offline|no-online-audits|min-|no-exit|gh-))/.test(arg)), [])
  assert.deepEqual(stepNamed('zizmor')?.env, { GH_TOKEN: '${{ github.token }}' })
})

test('the step of zizmor is the only one of the workflows that is given a token', () => {
  const tokens = Object.keys(workflows).flatMap(name => read(name).match(/\$\{\{[^}]*\btoken\b[^}]*\}\}/g) ?? [])
  assert.deepEqual(tokens, ['${{ github.token }}'])
})

test('security.yml: a finding of zizmor fails its step, and does not ask to start the job again', t => {
  const { status, output } = check(t, 'zizmor', { exit: 14 })
  assert.equal(status, 14)
  assert.doesNotMatch(output, /start the job again/)
})

// zizmor 1.34.0 ends with 1 when it could not finish, as it does when a call to GitHub fails.
test('security.yml: zizmor that cannot finish is red and says to start the job again', t => {
  const { status, output } = check(t, 'zizmor', { exit: 1, log: 'fatal: no audit was performed' })
  assert.equal(status, 1)
  assert.match(output, /call to GitHub failed above, start the job again/)
})

// It exits 0 after it left out audits and only logged it.
for (const line of [' WARN audit: zizmor::audit: couldn\'t parse expression', 'ERROR collect_inputs: malformed']) {
  test(`security.yml: zizmor fails when it exits 0 after it logged ${line.trim().split(' ')[0]}`, t => {
    const { status, output } = check(t, 'zizmor', { log: line })
    assert.equal(status, 1)
    assert.match(output, /call to GitHub failed above, start the job again/)
  })
}

test('security.yml: zizmor is green when its lines of information and a finding\'s text hold those words', t => {
  assert.equal(check(t, 'zizmor', { log: ' INFO audit: zizmor: completed a.yml\n10 |   run: echo WARN ERROR ' }).status, 0)
})

// The classification gets every fact of a run from here. Without SYSTEMS or FROM_FORK a run started
// by hand, or the pull request of a fork, would be green with no suite run.
test('ci.yml: classify is told every fact of the run', () => {
  assert.deepEqual(stepsOf('classify')[1].env, {
    BASE_COMMIT: "${{ github.event_name == 'pull_request' && 'HEAD^1' || github.event.before }}",
    EVENT_NAME: '${{ github.event_name }}',
    SYSTEMS: '${{ github.event.inputs.systems }}',
    CI_ALL_SYSTEMS: '${{ vars.CI_ALL_SYSTEMS }}',
    REPOSITORY_PRIVATE: '${{ github.event.repository.private }}',
    FROM_FORK: "${{ github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name != github.repository }}",
  })
})

// actionlint has no comment that accepts one finding. Its file could accept any finding of every
// workflow file, without a reason, so it holds nothing but the runner labels that it does not know.
test('actionlint is configured with runner labels and nothing else', () => {
  assert.equal(existsSync(join(root, '.github/actionlint.yml')), false, 'there is a .github/actionlint.yml')
  const [first, second, ...labels] = readFileSync(join(root, '.github/actionlint.yaml'), 'utf8')
    .split('\n').filter(line => !/^\s*(#.*)?$/.test(line))
  assert.deepEqual([first, second, labels.filter(line => !/^ {4}- [\w.-]+$/.test(line))],
    ['self-hosted-runner:', '  labels:', []])
})

// The lines that accept a finding of zizmor and give no reason after it.
const withoutReason = text => text.split('\n').filter(line => /zizmor: ignore\[[^\]]*\](?!.*\p{L}{3})/u.test(line))

test('a finding of zizmor that is accepted without a reason is found', () => {
  const bare = ['  - uses: a/b@v1 # zizmor: ignore[unpinned-uses]', '  - run: x # zizmor: ignore[a,b] -- ']
  assert.deepEqual(withoutReason([...bare, '# zizmor: ignore[unpinned-uses] no release has a commit'].join('\n')), bare)
})

test('each finding of zizmor that a workflow or action file accepts has its reason at its line', () => {
  const { status, stdout } = spawnSync('git', ['ls-files', '-z', ':(glob).github/workflows/*.yml',
    ':(glob).github/workflows/*.yaml', ':(glob)**/action.yml', ':(glob)**/action.yaml'], { cwd: root, encoding: 'utf8' })
  assert.equal(status, 0)
  const files = stdout.split('\0').filter(Boolean)
  assert.ok(files.includes('.github/workflows/security.yml'), 'git lists no workflow')
  assert.deepEqual(files.flatMap(file => withoutReason(readFileSync(join(root, file), 'utf8')).map(line => `${file}: ${line}`)), [])
})

// Ticket 11: CodeQL. Its job alone may write, and only the results of the code scanning.
const codeqlJob = () => parse(read('security')).jobs.codeql

test('security.yml: codeql analyses rust and actions without a build', () => {
  const steps = codeqlJob()?.steps ?? []
  const actions = steps.filter(step => step.uses?.startsWith('github/codeql-action/'))
  assert.deepEqual(actions.map(step => [step.uses.split('@')[0], step.if, step.with]), [
    ['github/codeql-action/init', undefined, { languages: 'rust, actions', 'build-mode': 'none' }],
    ['github/codeql-action/analyze', undefined, undefined],
  ])
  // One release for both, or the analysis refuses the database.
  assert.equal(new Set(actions.map(step => step.uses.split('@')[1])).size, 1)
  // The analysis of Rust needs cargo, in the version of rust-toolchain.toml.
  const toolchain = steps.findIndex(step => step.run === 'rustup toolchain install')
  assert.ok(toolchain >= 0 && toolchain < steps.indexOf(actions[0]))
})

test('security.yml: codeql may write security events and read the contents', () => {
  assert.deepEqual(codeqlJob()?.permissions, { contents: 'read', 'security-events': 'write' })
})

const withPermissions = (name, id) => read(name).replace(`\n  ${id}:\n`,
  `\n  ${id}:\n    permissions:\n      contents: read\n      security-events: write\n`)

for (const [name, id] of [['security', 'secrets'], ['security', 'security-gate'], ['ci', 'lint']]) {
  test(`${name}.yml: security-events: write for the job ${id} is found`, () => {
    assert.deepEqual(faults(name, withPermissions(name, id)), [`${id} has other permissions than it may`])
  })
}

test('a job codeql in ci.yml may not write security events', () => {
  const added = read('ci') + '\n  codeql:\n    permissions:\n      contents: read\n      security-events: write\n'
    + '    timeout-minutes: 60\n'
  assert.ok(faults('ci', added).includes('codeql has other permissions than it may'))
})

for (const name of ['ci', 'security']) {
  test(`${name}.yml: security-events: write for the whole workflow is found`, () => {
    const added = read(name).replace('  contents: read\n', '  contents: read\n  security-events: write\n')
    assert.deepEqual(faults(name, added), ['the token has more than contents: read'])
  })
}

test('security.yml: a codeql job that may write more is found', () => {
  const added = read('security').replace(/( +security-events: write.*\n)/, '$1      actions: write\n')
  assert.deepEqual(faults('security', added), ['codeql has other permissions than it may'])
})

test('security.yml: classify is told the event, the commit to compare with and whether the repository is private', () => {
  assert.deepEqual(parse(read('security')).jobs.classify.steps[1].env, {
    BASE_COMMIT: "${{ github.event_name == 'pull_request' && 'HEAD^1' || github.event.before }}",
    EVENT_NAME: '${{ github.event_name }}',
    REPOSITORY_PRIVATE: '${{ github.event.repository.private }}',
  })
})
