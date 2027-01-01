// Gives the changed paths of a run: BASE_COMMIT=<commit> node tools/ci/changed-paths.mjs
// prints every path that differs between that commit and HEAD, each ended by NUL, a moved file
// with its old and its new one. It exits with 1 when they are unknown, so that every job has to
// run: the commit is not given or all zeros, is missing, or is no ancestor of HEAD. In a pull
// request HEAD^1 is the commit, main as GitHub merged the pull request into it. The checkout needs
// the history back to the commit (`fetch-depth: 0`).

import { execFileSync } from 'node:child_process'

const base = process.env.BASE_COMMIT ?? ''
const git = (...args) => execFileSync('git', args, { maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'pipe'] })

try {
  if (!base || /^0+$/.test(base)) throw new Error('there is no commit to compare with')
  // Fails for a commit that is missing and for one that is no ancestor.
  git('merge-base', '--is-ancestor', base, 'HEAD')
  process.stdout.write(git('diff', '--name-only', '--no-renames', '-z', base, 'HEAD', '--'))
} catch (error) {
  console.error(`The changed paths are unknown: ${error.message}`)
  process.exitCode = 1
}
