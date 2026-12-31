import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

const script = import.meta.dirname + '/../classify.mjs'

// Runs the script as the workflow does, with only the facts that the test gives.
function classify(workflow, facts) {
  const { status, stdout } = spawnSync(process.execPath, [script, ...workflow], { env: facts, encoding: 'utf8' })
  return { status, lines: stdout.split('\n').filter(Boolean) }
}

const pullRequest = {
  EVENT_NAME: 'pull_request', SYSTEMS: '', CI_ALL_SYSTEMS: '', REPOSITORY_PRIVATE: 'true', FROM_FORK: 'false',
}

test('ci: a pull request runs the checks and the Linux suite', () => {
  const { status, lines } = classify(['ci'], pullRequest)
  assert.equal(status, 0)
  assert.ok(lines.includes('checks=true'), lines.join('\n'))
  assert.ok(lines.includes('linux-suite=true'), lines.join('\n'))
})

test('ci: a pull request runs Clippy for Linux and for the Windows code', () => {
  const { status, lines } = classify(['ci'], pullRequest)
  assert.equal(status, 0)
  assert.ok(lines.includes('lint=true'), lines.join('\n'))
  assert.ok(lines.includes('windows-code=true'), lines.join('\n'))
})

test('ci: a pull request with known changed paths runs them too', t => {
  const folder = mkdtempSync(join(tmpdir(), 'classify-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const file = join(folder, 'paths')
  writeFileSync(file, 'crates/a file.rs\0docs/ä.md\0')
  const { status, lines } = classify(['ci'], { ...pullRequest, CHANGED_PATHS_FILE: file })
  assert.equal(status, 0)
  assert.ok(lines.includes('checks=true') && lines.includes('linux-suite=true'), lines.join('\n'))
})

test('every line is a job id with exactly true or false', () => {
  const { lines } = classify(['ci'], pullRequest)
  assert.ok(lines.length > 0)
  for (const line of lines) assert.match(line, /^[a-z][a-z-]*=(true|false)$/)
})

for (const workflow of [[], ['unknown'], ['constructor']]) {
  test(`fails and prints no job for the workflow ${workflow[0] ?? '(none)'}`, () => {
    const { status, lines } = classify(workflow, pullRequest)
    assert.equal(status, 1)
    assert.deepEqual(lines, [])
  })
}

test('fails and prints no job when the file of the changed paths is missing', () => {
  const { status, lines } = classify(['ci'], { ...pullRequest, CHANGED_PATHS_FILE: '/nowhere/paths' })
  assert.equal(status, 1)
  assert.deepEqual(lines, [])
})

for (const event of ['pull_request', 'push', 'schedule', 'workflow_dispatch']) {
  test(`security: the event ${event} runs the secret check`, () => {
    const { status, lines } = classify(['security'], { EVENT_NAME: event })
    assert.equal(status, 0)
    assert.ok(lines.includes('secrets=true'), lines.join('\n'))
  })
}
