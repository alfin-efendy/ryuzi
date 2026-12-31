// The job "Dependencies" of security.yml, and when it runs. The rules that every job follows are
// in workflows.test.mjs. What cargo-deny itself finds with deny.toml is not tested here, only that
// deny.toml still asks for it.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, dirname, join } from 'node:path'
import { test } from 'node:test'
import { parse } from './yaml.mjs'

const root = import.meta.dirname + '/../../..'
const jobs = () => parse(readFileSync(root + '/.github/workflows/security.yml', 'utf8')).jobs
const stepsOf = id => jobs()[id]?.steps ?? []
const shell = ['--noprofile', '--norc', '-eo', 'pipefail', '-c']
const gitEnv = {
  GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1',
  GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@example.invalid', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@example.invalid',
}

function temporary(t) {
  const folder = mkdtempSync(join(tmpdir(), 'dependencies-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  return folder
}

// Runs the classify script for a run of the Security workflow. `paths` null means unknown.
function classify(t, event, paths) {
  const env = { EVENT_NAME: event }
  if (paths !== null) {
    env.CHANGED_PATHS_FILE = join(temporary(t), 'paths')
    writeFileSync(env.CHANGED_PATHS_FILE, paths.map(path => path + '\0').join(''))
  }
  const { status, stdout } = spawnSync(process.execPath, [root + '/tools/ci/classify.mjs', 'security'], { env, encoding: 'utf8' })
  assert.equal(status, 0)
  return stdout.split('\n').find(line => line.startsWith('dependencies='))
}

for (const event of ['pull_request', 'push']) {
  for (const file of ['Cargo.toml', 'Cargo.lock', 'deny.toml', 'security.yml']) {
    for (const path of [file, `${file === 'security.yml' ? '.github/workflows' : 'tools/mcp-peer'}/${file}`]) {
      test(`security: a ${event} that changes ${path} runs the dependency check`, t => {
        assert.equal(classify(t, event, ['src/a.rs', path]), 'dependencies=true')
      })
    }
  }

  test(`security: a ${event} that changes other files does not run the dependency check`, t => {
    const paths = ['crates/ryuzi-engine/src/lib.rs', '.github/workflows/ci.yml', 'docs/Cargo.toml.md',
      'NotCargo.lock', 'deny.toml/notes', 'tools/mcp-peer/cargo.toml']
    assert.equal(classify(t, event, paths), 'dependencies=false')
  })

  test(`security: a ${event} whose changed paths are unknown runs the dependency check`, t => {
    assert.equal(classify(t, event, null), 'dependencies=true')
  })
}

for (const event of ['schedule', 'workflow_dispatch']) {
  test(`security: the event ${event} runs the dependency check whatever changed`, t => {
    assert.equal(classify(t, event, ['docs/a.md']), 'dependencies=true')
    assert.equal(classify(t, event, null), 'dependencies=true')
  })
}

// The step refuses these files, so a change to one selects the job.
for (const path of ['deny.exceptions.toml', '.cargo/deny.exceptions.toml', 'tools/spell-peer/.deny.exceptions.toml']) {
  test(`security: a pull_request that changes ${path} runs the dependency check`, t => {
    assert.equal(classify(t, 'pull_request', [path]), 'dependencies=true')
  })
}

// Runs the step of `classify` in a repository whose last commit changes `file`.
function classifyStep(t, base, file) {
  const [repository, temp] = ['repository', 'temp'].map(name => join(temporary(t), name))
  mkdirSync(join(repository, 'tools'), { recursive: true })
  mkdirSync(temp, { recursive: true })
  symlinkSync(join(root, 'tools/ci'), join(repository, 'tools/ci'))
  const env = { ...process.env, ...gitEnv, EVENT_NAME: 'pull_request', BASE_COMMIT: base, RUNNER_TEMP: temp,
    GITHUB_OUTPUT: join(temp, 'output') }
  delete env.CHANGED_PATHS_FILE
  const git = (...args) => assert.equal(spawnSync('git', args, { cwd: repository, env }).status, 0)
  git('init', '-q')
  git('commit', '-qm', 'base', '--allow-empty')
  writeFileSync(join(repository, file), 'x\n')
  git('add', file)
  git('commit', '-qm', 'change')
  const step = stepsOf('classify').find(step => step.id === 'classify')
  assert.equal(spawnSync('bash', [...shell, step.run], { cwd: repository, env }).status, 0)
  return readFileSync(env.GITHUB_OUTPUT, 'utf8')
}

test('security.yml: classify reads the changed paths of the run', t => {
  assert.match(classifyStep(t, 'HEAD^1', 'a.txt'), /^dependencies=false$/m)
  assert.match(classifyStep(t, 'HEAD^1', 'Cargo.lock'), /^dependencies=true$/m)
})

test('security.yml: classify says true when the commit to compare with cannot be used', t => {
  assert.match(classifyStep(t, '0000000000000000000000000000000000000000', 'a.txt'), /^dependencies=true$/m)
})

test('security.yml: classify has the history and names the commit to compare with', () => {
  const [checkout, step] = stepsOf('classify')
  assert.equal(checkout.with['fetch-depth'], '0')
  assert.equal(step.env.BASE_COMMIT, "${{ github.event_name == 'pull_request' && 'HEAD^1' || github.event.before }}")
})

// Runs the step that installs cargo-deny. `curl` is replaced by one that writes a release of the test.
function install(t, sumOf) {
  const folder = temporary(t)
  const [bin, temp, release] = ['bin', 'temp', 'cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz'].map(name => join(folder, name))
  const inside = 'cargo-deny-0.22.3-x86_64-unknown-linux-musl'
  for (const made of [bin, temp, join(folder, inside)]) mkdirSync(made)
  writeFileSync(join(folder, inside, 'cargo-deny'), 'the program')
  assert.equal(spawnSync('tar', ['-czf', release, '-C', folder, inside]).status, 0)
  writeFileSync(join(bin, 'curl'), '#!/bin/sh\nwhile [ "$1" != --output ]; do shift; done\ncp "$RELEASE" "$2"\n', { mode: 0o755 })
  const step = stepsOf('dependencies').find(step => step.env?.SHA256)
  const { status } = spawnSync('bash', [...shell, step?.run ?? 'exit 127'], {
    env: {
      ...process.env, ...step?.env, PATH: bin + delimiter + process.env.PATH, RUNNER_TEMP: temp, RELEASE: release,
      SHA256: createHash('sha256').update(sumOf ?? readFileSync(release)).digest('hex'),
    },
  })
  return { status, installed: existsSync(join(temp, 'cargo-deny')) }
}

test('security.yml: a cargo-deny release with the kept SHA-256 is installed', t => {
  assert.deepEqual(install(t), { status: 0, installed: true })
})

test('security.yml: a cargo-deny release with another SHA-256 fails and is not unpacked', t => {
  assert.deepEqual(install(t, 'another file'), { status: 1, installed: false })
})

test('security.yml: the release is cargo-deny 0.22.3 for Linux, with the sum of its checksum file', () => {
  const { env } = stepsOf('dependencies').find(step => step.env?.SHA256) ?? {}
  assert.deepEqual(env, {
    URL: 'https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz',
    SHA256: 'f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c',
  })
})

const manifests = ['Cargo.toml', ...['clipboard-stand-in', 'conpty-capture', 'docs-check', 'mcp-peer', 'mock-provider', 'spell-peer']
  .map(name => `tools/${name}/Cargo.toml`)]
// A warning only for unmaintained and unsound crates. A yanked check that could not run is an error.
const call = manifest =>
  `--color never --manifest-path ${manifest} --locked --config deny.toml check -W unmaintained -W unsound -D index-failure`

// Runs the step that checks the manifests, in a copy of their names. cargo-deny is replaced by a
// program that notes its arguments, logs `log` and fails for a manifest that `failing` matches.
function check(t, { failing = 'none', log = 'advisories ok', files = [] } = {}) {
  const folder = temporary(t)
  const [repository, temp] = ['repository', 'temp'].map(name => join(folder, name))
  mkdirSync(temp)
  for (const file of [...manifests, 'deny.toml', ...files]) {
    mkdirSync(join(repository, file, '..'), { recursive: true })
    writeFileSync(join(repository, file), '')
  }
  const env = { ...process.env, ...gitEnv, RUNNER_TEMP: temp, CALLS: join(folder, 'calls'), FAILING: failing, LOG: log }
  for (const args of [['init', '-q'], ['add', '-A']]) assert.equal(spawnSync('git', args, { cwd: repository, env }).status, 0)
  writeFileSync(env.CALLS, '')
  writeFileSync(join(temp, 'cargo-deny'),
    '#!/bin/bash\necho "$*" >> "$CALLS"\necho "$LOG" >&2\n[[ "$4" != $FAILING ]]\n')
  chmodSync(join(temp, 'cargo-deny'), 0o755)
  // A step with a condition of its own may be skipped in a green job, so it does not count.
  const step = stepsOf('dependencies').find(step => step.if === undefined && step.run?.includes('"$RUNNER_TEMP/cargo-deny"'))
  const { status } = spawnSync('bash', [...shell, step?.run ?? 'exit 127'], { cwd: repository, env })
  return { status, calls: readFileSync(env.CALLS, 'utf8').split('\n').filter(Boolean) }
}

test('security.yml: dependencies checks the seven manifests with deny.toml', t => {
  assert.deepEqual(check(t), { status: 0, calls: manifests.map(call) })
})

for (const failing of ['Cargo.toml', 'tools/mcp-peer/*', '*']) {
  test(`security.yml: dependencies checks every manifest and fails when ${failing} has a fault`, t => {
    assert.deepEqual(check(t, { failing }), { status: 1, calls: manifests.map(call) })
  })
}

// cargo-deny goes on after these and can exit 0.
for (const line of [
  '2026-12-31 01:30:00 [ERROR] failed to fetch crates: no network',
  "2026-12-31 01:30:00 [WARN] config path '/a/deny.toml' doesn't exist, falling back to default config",
]) {
  test(`security.yml: dependencies fails when cargo-deny exits 0 after it logged ${line.slice(20)}`, t => {
    assert.deepEqual(check(t, { log: line }), { status: 1, calls: manifests.map(call) })
  })
}

for (const file of ['deny.exceptions.toml', 'tools/spell-peer/.deny.exceptions.toml', '.cargo/deny.exceptions.toml']) {
  test(`security.yml: ${file} fails, because it would accept licences outside deny.toml`, t => {
    assert.equal(check(t, { files: [file] }).status, 1)
  })
}

test('security.yml: dependencies installs the Rust of rust-toolchain.toml before the check', () => {
  const runs = stepsOf('dependencies').map(step => step.run?.trim() ?? '')
  const rust = runs.indexOf('rustup toolchain install')
  assert.ok(rust >= 0 && rust < runs.findIndex(run => run.includes('"$RUNNER_TEMP/cargo-deny"')), runs.join('\n'))
})

// A workspace of its own has its own lock file, and the step has to name its manifest.
test('security.yml: the step checks the manifest of every tracked Cargo.lock', t => {
  const { status, stdout } = spawnSync('git', ['ls-files', '-z', '*Cargo.toml', '*Cargo.lock'], { cwd: root, encoding: 'utf8' })
  assert.equal(status, 0)
  const tracked = stdout.split('\0').filter(Boolean)
  const checked = check(t, { files: tracked }).calls.map(args => args.split(' ')[3])
  const locked = tracked.filter(path => /(^|\/)Cargo\.lock$/.test(path)).map(path => join(dirname(path), 'Cargo.toml'))
  assert.ok(locked.includes('Cargo.toml'))
  assert.deepEqual(locked.filter(manifest => !checked.includes(manifest)), [])
})

// Every setting, so that no line can be dropped, changed or added in silence: without include-dev
// the licence of a dev-dependency is not checked. The licences are those of the ticket set's epic.
test('deny.toml: the settings of the dependency check are the agreed ones', () => {
  const settings = readFileSync(root + '/deny.toml', 'utf8').split('\n').map(line => line.trim())
    .filter(line => line && !line.startsWith('#'))
  assert.deepEqual(settings, [
    '[graph]',
    'all-features = true',
    '[advisories]',
    'yanked = "deny"',
    'unmaintained = "all"',
    'unsound = "all"',
    // No advisory is accepted. One that is gets its id and reason here too.
    'ignore = []',
    '[licenses]',
    'include-dev = true',
    'allow = [',
    ...['MIT', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'BSD-3-Clause', 'BSL-1.0', 'CDLA-Permissive-2.0',
      'ISC', 'Unicode-3.0', 'Unlicense', 'Zlib', '0BSD'].map(licence => `"${licence}",`),
    ']',
    'unused-allowed-license = "allow"',
    'private = { ignore = true }',
    '[bans]',
    'multiple-versions = "warn"',
    '[sources]',
    'unknown-registry = "deny"',
    'unknown-git = "deny"',
    'allow-registry = ["https://github.com/rust-lang/crates.io-index"]',
    'allow-git = []',
  ])
})
