// Says for each job of a workflow whether it has to run: node tools/ci/classify.mjs <workflow>
// prints one line `<job id>=true` or `<job id>=false` for each, as $GITHUB_OUTPUT takes them.
// The workflow's gate accepts a skipped job only when the line here said `false`.

import { readFileSync, realpathSync } from 'node:fs'

// Each list holds every job of its workflow except `classify` and the gate. The function gets
// the facts below and answers whether the job has to run.
// A pull request that only changes specs cannot break the build. No path at all, or paths that are
// unknown, say nothing about what changed, and a push to main is checked whatever it changed.
const specsOnly = ({ event, changedPaths }) => event === 'pull_request'
  && changedPaths?.length > 0 && changedPaths.every(path => path.startsWith('docs/specs/'))
// A run started by hand runs only the suites that its input names, and the daily run only macOS's.
const suitesOnly = ({ event }) => ['workflow_dispatch', 'schedule'].includes(event)
const code = facts => !suitesOnly(facts) && !specsOnly(facts)

// The Windows and macOS suites. They run beside the Linux suite when the variable CI_ALL_SYSTEMS
// asks for it: `true` for both, `windows` or `macos` for that one. GitHub hides the variable from a
// fork's pull request, so one into the public repository runs both whenever it runs the Linux suite.
const suite = system => facts => {
  if (facts.event === 'schedule') return system === 'macos'
  if (facts.event === 'workflow_dispatch') return [system, 'both'].includes(facts.systems)
  return code(facts) && (['true', system].includes(facts.allSystems) || (facts.fromFork && !facts.privateRepository))
}

const ci = {
  checks: facts => !suitesOnly(facts),
  lint: code,
  'windows-code': code,
  'linux-suite': code,
  'windows-suite': suite('windows'),
  'macos-suite': suite('macos'),
}

// What the dependency check reads, and the workflow that runs it, at any depth. Also every name that
// ends in deny.exceptions.toml, because the check refuses such a file.
const dependencyFile = /(^|\/)(Cargo\.toml|Cargo\.lock|deny\.toml|security\.yml)$|deny\.exceptions\.toml$/

const security = {
  // A Saturday run and a run started by hand check too, so that an advisory published later is
  // found without turning an unrelated pull request red.
  dependencies: ({ event, changedPaths }) => !['pull_request', 'push'].includes(event)
    || changedPaths === null || changedPaths.some(path => dependencyFile.test(path)),
  secrets: () => true,
  workflows: () => true,
  // GitHub offers CodeQL to a public repository only. A push is left out: its change was checked in
  // the pull request, and the Saturday run checks main.
  codeql: ({ event, privateRepository }) => !privateRepository && event !== 'push',
}

export const workflows = {
  ci,
  security,
}

// What the scripts are told about a run. Nothing here is guessed: a fact that is not given is
// empty, and unknown changed paths are null, which must select every job.
function factsFrom(env) {
  return {
    event: env.EVENT_NAME ?? '',
    // As tools/ci/changed-paths.mjs writes them.
    changedPaths: env.CHANGED_PATHS_FILE
      ? readFileSync(env.CHANGED_PATHS_FILE, 'utf8').split('\0').filter(Boolean)
      : null,
    // The input of a run started by hand.
    systems: env.SYSTEMS ?? '',
    allSystems: env.CI_ALL_SYSTEMS ?? '',
    privateRepository: env.REPOSITORY_PRIVATE === 'true',
    fromFork: env.FROM_FORK === 'true',
  }
}

function main(name) {
  if (!Object.hasOwn(workflows, name ?? '')) throw new Error(`no workflow is named ${name}`)
  const facts = factsFrom(process.env)
  const lines = Object.entries(workflows[name]).map(([id, hasToRun]) => `${id}=${hasToRun(facts)}`)
  console.log(lines.join('\n'))
}

// The tests also import the lists.
if (process.argv[1] && realpathSync(process.argv[1]) === import.meta.filename) main(process.argv[2])
