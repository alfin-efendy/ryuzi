import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'

const script = import.meta.dirname + '/../gate.mjs'

// Runs the gate as the workflow does. `needs` is the object that GitHub gives as toJSON(needs).
function gate(needs) {
  const env = { ...process.env, NEEDS: typeof needs === 'string' ? needs : JSON.stringify(needs) }
  if (needs === undefined) delete env.NEEDS
  const { status, stdout } = spawnSync(process.execPath, [script], { env, encoding: 'utf8' })
  return { status, lines: stdout.split('\n').filter(Boolean) }
}

const classify = (outputs, result = 'success') => ({ result, outputs })
const job = result => ({ result, outputs: {} })

// Red, with one line for each of the named jobs and none for another.
function assertRed(run, ...jobs) {
  assert.equal(run.status, 1)
  assert.equal(run.lines.length, jobs.length, run.lines.join('\n'))
  jobs.forEach((name, i) => assert.ok(run.lines[i].startsWith(name + ': '), run.lines[i]))
}

test('green when every job succeeded', () => {
  const run = gate({ classify: classify({ alpha: 'true', beta: 'true' }), alpha: job('success'), beta: job('success') })
  assert.equal(run.status, 0)
})

test('green when a job was skipped and its output is false', () => {
  const run = gate({ classify: classify({ alpha: 'true', beta: 'false' }), alpha: job('success'), beta: job('skipped') })
  assert.equal(run.status, 0)
})

for (const result of ['failure', 'cancelled']) {
  for (const output of ['true', 'false']) {
    test(`red for a job with the result ${result} and the output ${output}`, () => {
      assertRed(gate({ classify: classify({ alpha: output, beta: 'true' }), alpha: job(result), beta: job('success') }), 'alpha')
    })
  }
}

for (const output of ['true', '', 'False', ' false', 'no']) {
  test(`red for a skipped job with the output ${JSON.stringify(output)}`, () => {
    assertRed(gate({ classify: classify({ alpha: output }), alpha: job('skipped') }), 'alpha')
  })
}

for (const result of ['success', 'skipped']) {
  test(`red for a job without an output and with the result ${result}`, () => {
    assertRed(gate({ classify: classify({ beta: 'true' }), alpha: job(result), beta: job('success') }), 'alpha')
  })
}

test('red for a job that is named like a property every object has', () => {
  assertRed(gate({ classify: classify({}), constructor: job('success') }), 'constructor')
})

test('red for an output whose job the gate does not need', () => {
  assertRed(gate({ classify: classify({ alpha: 'true', beta: 'false' }), alpha: job('success') }), 'beta')
})

for (const result of ['failure', 'cancelled', 'skipped']) {
  test(`red when classify has the result ${result}`, () => {
    assertRed(gate({ classify: classify({ alpha: 'false' }, result), alpha: job('skipped') }), 'classify')
  })
}

test('red when classify is not among the needed jobs', () => {
  const run = gate({ alpha: job('success') })
  assert.equal(run.status, 1)
  assert.ok(run.lines[0].startsWith('classify: '))
})

test('one line for each job that made it red', () => {
  assertRed(gate({
    classify: classify({ alpha: 'true', beta: 'true', gamma: 'true' }),
    alpha: job('failure'), beta: job('success'), gamma: job('cancelled'),
  }), 'alpha', 'gamma')
})

for (const [name, needs] of [['missing', undefined], ['empty', ''], ['not JSON', '{'], ['null', 'null']]) {
  test(`red when NEEDS is ${name}`, () => assert.equal(gate(needs).status, 1))
}

// Ticket 11: what the gate says when the job codeql was skipped, with what classify really says.
function gateOfSecurity(facts, skipped) {
  const script = import.meta.dirname + '/../classify.mjs'
  const { status, stdout } = spawnSync(process.execPath, [script, 'security'], { env: facts, encoding: 'utf8' })
  assert.equal(status, 0)
  const outputs = Object.fromEntries(stdout.split('\n').filter(Boolean).map(line => line.split('=')))
  const jobs = ['dependencies', 'secrets', 'workflows', 'codeql']
  return gate({
    classify: classify(outputs),
    ...Object.fromEntries(jobs.map(id => [id, job(id === skipped ? 'skipped' : 'success')])),
  })
}

for (const event of ['pull_request', 'push', 'schedule', 'workflow_dispatch']) {
  test(`security: in a private repository the gate is green with a skipped codeql, event ${event}`, () => {
    const run = gateOfSecurity({ EVENT_NAME: event, REPOSITORY_PRIVATE: 'true' }, 'codeql')
    assert.deepEqual(run, { status: 0, lines: [] })
  })
}

test('security: in a public repository the gate is red for a skipped codeql in a pull request', () => {
  const run = gateOfSecurity({ EVENT_NAME: 'pull_request', REPOSITORY_PRIVATE: 'false' }, 'codeql')
  assert.deepEqual(run, { status: 1, lines: ['codeql: skipped, and classify said "true"'] })
})
