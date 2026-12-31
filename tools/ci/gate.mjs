// Decides whether a workflow's gate is green. The last job of a workflow runs it with
// NEEDS='${{ toJSON(needs) }}'. It exits with 0 for green. Otherwise it exits with 1 and prints
// one line for each job that made it red.
//
// It knows only the convention: the job `classify` has one output for each other needed job,
// named like the job, that says `true` or `false`.

const needs = JSON.parse(process.env.NEEDS || '{}') ?? {}
const { classify, ...jobs } = needs
const outputs = new Map(Object.entries(classify?.outputs ?? {}))

function problems() {
  // Without its answer nobody knows which jobs had to run.
  if (classify?.result !== 'success') return [`classify: ${classify?.result ?? 'not among the needed jobs'}`]
  const found = []
  for (const [id, { result }] of Object.entries(jobs)) {
    const output = outputs.get(id)
    if (!output) found.push(`${id}: ${result}, and classify has no output for it`)
    else if (result !== 'success' && !(result === 'skipped' && output === 'false')) {
      found.push(`${id}: ${result}, and classify said ${JSON.stringify(output)}`)
    }
  }
  for (const id of outputs.keys()) {
    if (!Object.hasOwn(jobs, id)) found.push(`${id}: classify has an output for it, but the gate does not need it`)
  }
  return found
}

const red = problems()
for (const line of red) console.log(line)
process.exitCode = red.length > 0 ? 1 : 0
