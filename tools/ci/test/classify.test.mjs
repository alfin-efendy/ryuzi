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

// Ticket 10: the check of the workflow files.
for (const event of ['pull_request', 'push', 'schedule', 'workflow_dispatch']) {
  test(`security: the event ${event} runs the check of the workflow files`, t => {
    // Also when only specs changed: the check does not depend on the changed paths.
    for (const facts of [{}, changed(t, 'docs/specs/a.md')]) {
      const { status, lines } = classify(['security'], { EVENT_NAME: event, ...facts })
      assert.equal(status, 0)
      assert.ok(lines.includes('workflows=true'), lines.join('\n'))
    }
  })
}

// Ticket 07: the Windows and macOS suites.
const suites = ['windows-suite', 'macos-suite']

// What classify says for each of the two suites.
function saidForSuites(facts) {
  const { status, lines } = classify(['ci'], facts)
  assert.equal(status, 0)
  return suites.map(id => lines.find(line => line.startsWith(`${id}=`)) ?? `${id} has no line`)
}
const said = (windows, macos) => [`windows-suite=${windows}`, `macos-suite=${macos}`]

// Changed paths as a fact of a run.
function changed(t, ...paths) {
  const folder = mkdtempSync(join(tmpdir(), 'classify-'))
  t.after(() => rmSync(folder, { recursive: true, force: true }))
  const file = join(folder, 'paths')
  writeFileSync(file, paths.map(path => path + '\0').join(''))
  return { CHANGED_PATHS_FILE: file }
}

for (const [systems, started] of Object.entries({
  windows: ['windows-suite'], macos: ['macos-suite'], both: suites,
})) {
  test(`ci: a run started by hand with ${systems} runs ${started.join(' and ')} and no other job`, () => {
    // Neither the variable nor a public repository adds a job to such a run.
    for (const CI_ALL_SYSTEMS of ['', 'true', 'windows', 'macos']) {
      const { status, lines } = classify(['ci'], { ...pullRequest, EVENT_NAME: 'workflow_dispatch', SYSTEMS: systems, CI_ALL_SYSTEMS })
      assert.equal(status, 0)
      for (const id of started) assert.ok(lines.includes(`${id}=true`), lines.join('\n'))
      assert.deepEqual(lines.filter(line => !line.endsWith('=false')), started.map(id => `${id}=true`))
    }
  })
}

test('ci: the daily run runs macos-suite and no other job', () => {
  // Neither the variable nor an input adds a job to such a run, or takes this one away.
  for (const CI_ALL_SYSTEMS of ['', 'true', 'windows', 'macos']) {
    for (const SYSTEMS of ['', 'windows', 'both']) {
      const { status, lines } = classify(['ci'], { ...pullRequest, EVENT_NAME: 'schedule', SYSTEMS, CI_ALL_SYSTEMS })
      assert.equal(status, 0)
      assert.deepEqual(lines.filter(line => !line.endsWith('=false')), ['macos-suite=true'])
    }
  }
})

test('ci: with CI_ALL_SYSTEMS true a pull request that runs the Linux suite runs both suites', t => {
  const facts = { ...pullRequest, CI_ALL_SYSTEMS: 'true' }
  assert.deepEqual(saidForSuites(facts), said(true, true))
  assert.deepEqual(saidForSuites({ ...facts, ...changed(t, 'docs/specs/a.md', 'docs/adr/0020.md') }), said(true, true))
})

test('ci: with CI_ALL_SYSTEMS true a pull request that changes only docs/specs/ runs neither suite', t => {
  const facts = { ...pullRequest, CI_ALL_SYSTEMS: 'true', ...changed(t, 'docs/specs/a.md') }
  assert.deepEqual(saidForSuites(facts), said(false, false))
})

for (const [system, started] of Object.entries({ windows: said(true, false), macos: said(false, true) })) {
  test(`ci: with CI_ALL_SYSTEMS ${system} only that suite runs beside the Linux suite, in a pull request and on a push`, t => {
    for (const EVENT_NAME of ['pull_request', 'push']) {
      assert.deepEqual(saidForSuites({ ...pullRequest, EVENT_NAME, CI_ALL_SYSTEMS: system }), started)
    }
    assert.deepEqual(saidForSuites({ ...pullRequest, CI_ALL_SYSTEMS: system, ...changed(t, 'docs/specs/a.md') }), said(false, false))
    // A fork's pull request into the public repository is not told the variable.
    const fork = { ...pullRequest, REPOSITORY_PRIVATE: 'false', FROM_FORK: 'true' }
    assert.deepEqual(saidForSuites({ ...fork, CI_ALL_SYSTEMS: system }), said(true, true))
  })
}

for (const [value, variable] of Object.entries({
  unset: {}, empty: { CI_ALL_SYSTEMS: '' }, false: { CI_ALL_SYSTEMS: 'false' }, TRUE: { CI_ALL_SYSTEMS: 'TRUE' }, 1: { CI_ALL_SYSTEMS: '1' },
  Windows: { CI_ALL_SYSTEMS: 'Windows' },
})) {
  test(`ci: with CI_ALL_SYSTEMS ${value} a pull request runs neither suite`, () => {
    const { CI_ALL_SYSTEMS, ...facts } = pullRequest
    assert.deepEqual(saidForSuites({ ...facts, ...variable }), said(false, false))
  })
}

test('ci: a pull request from a fork of a public repository runs both suites whatever the variable holds', t => {
  const fork = { ...pullRequest, REPOSITORY_PRIVATE: 'false', FROM_FORK: 'true' }
  for (const CI_ALL_SYSTEMS of ['', 'false', 'true']) {
    assert.deepEqual(saidForSuites({ ...fork, CI_ALL_SYSTEMS }), said(true, true))
  }
  assert.deepEqual(saidForSuites({ ...fork, ...changed(t, 'docs/specs/a.md') }), said(false, false))
})

test('ci: a fork of a private repository, and a branch of a public one, follow the variable', () => {
  assert.deepEqual(saidForSuites({ ...pullRequest, FROM_FORK: 'true' }), said(false, false))
  assert.deepEqual(saidForSuites({ ...pullRequest, REPOSITORY_PRIVATE: 'false' }), said(false, false))
})

// Its run is the only one that tests two pull requests together, and it leaves the build caches.
test('ci: a push to main runs both suites when CI_ALL_SYSTEMS is true, whatever changed, and else neither', t => {
  const push = { ...pullRequest, EVENT_NAME: 'push', REPOSITORY_PRIVATE: 'false' }
  for (const paths of [{}, changed(t, 'docs/specs/a.md')]) {
    assert.deepEqual(saidForSuites({ ...push, ...paths, CI_ALL_SYSTEMS: 'true' }), said(true, true))
    assert.deepEqual(saidForSuites({ ...push, ...paths }), said(false, false))
  }
})

// Ticket 11: CodeQL, which GitHub offers a public repository only.
function saidForCodeql(facts) {
  const { status, lines } = classify(['security'], facts)
  assert.equal(status, 0)
  return lines.find(line => line.startsWith('codeql=')) ?? 'codeql has no line'
}

for (const event of ['pull_request', 'push', 'schedule', 'workflow_dispatch']) {
  test(`security: in a private repository the event ${event} does not run CodeQL`, t => {
    for (const facts of [{}, changed(t, 'crates/a.rs', '.github/workflows/ci.yml')]) {
      assert.equal(saidForCodeql({ EVENT_NAME: event, REPOSITORY_PRIVATE: 'true', ...facts }), 'codeql=false')
    }
  })
}

for (const event of ['pull_request', 'schedule', 'workflow_dispatch']) {
  test(`security: in a public repository the event ${event} runs CodeQL`, t => {
    // Whatever changed, and also for a fork: GitHub takes the results of its pull request.
    for (const facts of [{}, changed(t, 'docs/specs/a.md'), { FROM_FORK: 'true' }]) {
      assert.equal(saidForCodeql({ EVENT_NAME: event, REPOSITORY_PRIVATE: 'false', ...facts }), 'codeql=true')
    }
  })
}

test('security: in a public repository a push does not run CodeQL', () => {
  assert.equal(saidForCodeql({ EVENT_NAME: 'push', REPOSITORY_PRIVATE: 'false' }), 'codeql=false')
})

test('security: without an answer about its visibility the repository counts as public', () => {
  for (const facts of [{}, { REPOSITORY_PRIVATE: '' }, { REPOSITORY_PRIVATE: 'TRUE' }, { REPOSITORY_PRIVATE: '1' }]) {
    assert.equal(saidForCodeql({ EVENT_NAME: 'pull_request', ...facts }), 'codeql=true')
  }
})
