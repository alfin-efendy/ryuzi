import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { parse } from './yaml.mjs'

const root = join(import.meta.dirname, '../../..')
const step = parse(readFileSync(join(root, '.github/workflows/ci.yml'), 'utf8')).jobs.classify.steps
  .find(step => step.id === 'classify')

// Runs the step of `classify` in ci.yml, in a repository that the test makes. main holds one file
// in crates/, one in docs/specs/ and a workflow. `commits` are those of the branch: the files of
// each, null for a file that it deletes. `main` is committed to main after the branch left it.
// HEAD is then GitHub's merge of the branch (second parent) into main (first parent).
// `base` is the commit to compare with, or a function that names it with `git`.
function classify(t, { commits = [], main, base = 'HEAD^1', event = 'pull_request' }) {
  const folder = mkdtempSync(join(tmpdir(), 'changed-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const [repository, temp] = ['repository', 'temp'].map(name => join(folder, name))
  mkdirSync(repository)
  mkdirSync(temp)
  const env = {
    ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1',
    GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@example.invalid', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@example.invalid',
  }
  delete env.CHANGED_PATHS_FILE
  const git = (...args) => {
    const { status, stdout, stderr } = spawnSync('git', args, { cwd: repository, env, encoding: 'utf8' })
    assert.equal(status, 0, stderr)
    return stdout.trim()
  }
  const commit = files => {
    for (const [file, text] of Object.entries(files)) {
      mkdirSync(dirname(join(repository, file)), { recursive: true })
      if (text === null) rmSync(join(repository, file))
      else writeFileSync(join(repository, file), text)
    }
    git('add', '-A')
    git('commit', '-qm', 'commit', '--allow-empty')
  }
  git('init', '-q', '-b', 'main')
  commit({ 'crates/a.rs': 'fn a() {}\n', 'docs/specs/old.md': 'old\n', '.github/workflows/ci.yml': 'name: CI\n' })
  git('checkout', '-q', '-b', 'branch')
  commits.forEach(commit)
  git('checkout', '-q', 'main')
  if (main) commit(main)
  git('checkout', '-q', '--detach', 'main')
  git('merge', '-q', '--no-ff', '-m', 'merge', 'branch')
  const given = typeof base === 'function' ? base(git, commit) : base
  mkdirSync(join(repository, 'tools'), { recursive: true })
  symlinkSync(join(root, 'tools/ci'), join(repository, 'tools/ci'))
  const output = join(temp, 'output')
  const { status, stderr } = spawnSync('bash', ['--noprofile', '--norc', '-eo', 'pipefail', '-c', step.run], {
    cwd: repository,
    env: {
      ...env, RUNNER_TEMP: temp, GITHUB_OUTPUT: output, EVENT_NAME: event, BASE_COMMIT: given,
      SYSTEMS: '', CI_ALL_SYSTEMS: '', REPOSITORY_PRIVATE: 'true', FROM_FORK: 'false',
    },
    encoding: 'utf8',
  })
  assert.equal(status, 0, stderr)
  return Object.fromEntries(readFileSync(output, 'utf8').split('\n').filter(Boolean).map(line => line.split('=')))
}

// The other two suites run on no pull request without the variable CI_ALL_SYSTEMS, and on no push.
const noSuites = { 'windows-suite': 'false', 'macos-suite': 'false' }
const everything = { checks: 'true', lint: 'true', 'windows-code': 'true', 'linux-suite': 'true', ...noSuites }
const checksOnly = { checks: 'true', lint: 'false', 'windows-code': 'false', 'linux-suite': 'false', ...noSuites }
const spec = { 'docs/specs/new.md': 'new\n' }

test('ci: a pull request that changes only docs/specs/ runs the checks alone', t => {
  const commits = [spec, { 'docs/specs/old.md': null }]
  assert.deepEqual(classify(t, { commits }), checksOnly)
})

test('ci: what main got after the branch left it is not a change of the pull request', t => {
  assert.deepEqual(classify(t, { commits: [spec], main: { 'crates/b.rs': 'fn b() {}\n' } }), checksOnly)
})

test('ci: a space and a character outside ASCII in a name under docs/specs/ still count as specs', t => {
  assert.deepEqual(classify(t, { commits: [{ 'docs/specs/a plan für später.md': 'x\n' }] }), checksOnly)
})

for (const [change, commits] of Object.entries({
  'moves a file from crates/ to docs/specs/': [{ 'crates/a.rs': null, 'docs/specs/a.rs': 'fn a() {}\n' }],
  'changes docs/adr/': [{ 'docs/adr/0020.md': 'x\n' }],
  'changes only a workflow file': [{ '.github/workflows/ci.yml': 'name: changed\n' }],
  'changes a spec and one other file': [{ ...spec, 'README.md': 'x\n' }],
  'changes a file in a folder whose name only starts with specs': [{ 'docs/specs-old/a.md': 'x\n' }],
  'changes a name with a space and a character outside ASCII elsewhere': [{ ...spec, 'docs/ein später.md': 'x\n' }],
  'has no changed path at all': [{}],
})) {
  test(`ci: a pull request that ${change} runs everything`, t => {
    assert.deepEqual(classify(t, { commits }), everything)
  })
}

// In each case a comparison that went ahead would see specs only, or nothing that says more.
for (const [kind, base] of Object.entries({
  missing: () => '1234567890123456789012345678901234567890',
  'no ancestor': (git, commit) => {
    const head = git('rev-parse', 'HEAD')
    git('checkout', '-q', '--detach', 'HEAD^1')
    commit({ 'docs/specs/aside.md': 'aside\n' })
    const aside = git('rev-parse', 'HEAD')
    git('checkout', '-q', '--detach', head)
    return aside
  },
  'all zeros': () => '0'.repeat(40),
  'not given': () => '',
})) {
  test(`ci: every job runs when the commit to compare with is ${kind}`, t => {
    assert.deepEqual(classify(t, { commits: [spec], base }), everything)
  })
}

test('ci: a push runs everything, also when only docs/specs/ changed', t => {
  assert.deepEqual(classify(t, { commits: [spec], event: 'push' }), everything)
})

const changedPaths = (cwd, env) => spawnSync(process.execPath, [join(import.meta.dirname, '../changed-paths.mjs')],
  { cwd, env: { ...process.env, ...env }, encoding: 'utf8' })

test('changed paths: a moved file has its old and its new path, each ended by NUL', t => {
  const folder = mkdtempSync(join(tmpdir(), 'moved-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const git = (...args) => assert.equal(spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid',
    '-c', 'commit.gpgsign=false', ...args], { cwd: folder }).status, 0)
  git('init', '-q')
  writeFileSync(join(folder, 'old name.txt'), 'text\n')
  git('add', '-A')
  git('commit', '-qm', 'one')
  git('mv', 'old name.txt', 'neu ä.txt')
  git('commit', '-qm', 'two')
  const { status, stdout } = changedPaths(folder, { BASE_COMMIT: 'HEAD^1' })
  assert.equal(status, 0)
  assert.equal(stdout, 'neu ä.txt\0old name.txt\0')
})

test('changed paths: outside a repository they are unknown, which is not the same as none', t => {
  const folder = mkdtempSync(join(tmpdir(), 'bare-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const { status, stdout, stderr } = changedPaths(folder, { BASE_COMMIT: 'HEAD^1', GIT_CEILING_DIRECTORIES: tmpdir() })
  assert.equal(status, 1)
  assert.equal(stdout, '')
  assert.match(stderr, /changed paths are unknown/)
})
