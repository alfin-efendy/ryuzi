import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import { test } from 'node:test'
import { workflows } from '../classify.mjs'
import { parse } from './yaml.mjs'

const read = name => readFileSync(import.meta.dirname + `/../../../.github/workflows/${name}.yml`, 'utf8')

// What each workflow has of its own. Every job has 60 minutes unless `minutes` names it.
const expected = {
  ci: { gate: 'ci-gate', shownAs: 'CI Gate', minutes: { 'linux-suite': 90 } },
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
// `cargo` that only notes its arguments. It fails when they hold `failing`.
function runWithCargo(t, script, failing) {
  const folder = mkdtempSync(join(tmpdir(), 'cargo-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const log = join(folder, 'calls')
  writeFileSync(log, '')
  writeFileSync(join(folder, 'cargo'),
    '#!/bin/sh\necho "$*" >> "$CALLS"\ncase "$*" in *"$FAILING"*) exit 101 ;; esac\n', { mode: 0o755 })
  const env = { ...process.env, PATH: folder + delimiter + process.env.PATH, CALLS: log, FAILING: failing }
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
