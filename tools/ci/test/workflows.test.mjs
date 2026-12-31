import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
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
  check(last.steps.some(step => step.env?.NEEDS === '${{ toJSON(needs) }}' && step.run === 'node tools/ci/gate.mjs'),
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
