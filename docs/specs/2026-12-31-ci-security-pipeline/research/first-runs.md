# first-runs: do both gates turn red, and how long and how many minutes does a pull request need?

Read from GitHub on 2027-01-01, the day on which pull request 230 brought both workflows to `main`.

## Answer
- Both gates turn red for every fault they stand for, and green without one (SC1, SC2, SC3).
- "CI Gate" answers within 446 seconds and "Security Gate" within 61 seconds with the caches of `main` (SC6, at most 600).
- A pull request with a code change uses 38 to 40 billed Linux minutes over both workflows (SC5, at most 100).
- The Windows suite ran on `main` once, and 289 of its tests failed. [windows-failures.md](windows-failures.md) lists them with their reasons (SC4).
- The macOS suite has not run on `main` yet.

## Both gates, with and without a fault
Each fault was the only change of a draft pull request. The five pull requests are closed without a merge, and their branches are deleted.

| Pull request | Fault | Gate | Job that failed | Run |
|---|---|---|---|---|
| 230 | none | both green | none | [CI](https://github.com/alfin-efendy/ryuzi/actions/runs/53021108346), [Security](https://github.com/alfin-efendy/ryuzi/actions/runs/53021108324) |
| 236 | A made-up Google OAuth client secret | Security Gate red | Secrets | [Security](https://github.com/alfin-efendy/ryuzi/actions/runs/53063064795) |
| 237 | `serde_json` 1.0.154 in the root's lock file | Security Gate red | Dependencies | [Security](https://github.com/alfin-efendy/ryuzi/actions/runs/53063077955) |
| 238 | A test that fails on Linux | CI Gate red | Linux suite (cli-units) | [CI](https://github.com/alfin-efendy/ryuzi/actions/runs/53063324449) |
| 239 | A type error in a `#[cfg(windows)]` item | CI Gate red | Windows code | [CI](https://github.com/alfin-efendy/ryuzi/actions/runs/53064275489) |
| 240 | An unused function | CI Gate red | Lint | [CI](https://github.com/alfin-efendy/ryuzi/actions/runs/53065214317) |

- In the run of 230 the Windows suite, the macOS suite and CodeQL were skipped.
- The log of 236 names the file, the line and the rule `google-oauth-client-secret`. The made-up value is in no line of the downloaded log.
- The log of 237 names the advisories RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.
- In 239 the job "Linux suite (rest)" failed too, by chance and not for the fault: `declared_list_change_lists_again_during_the_call` of `apps/cli/tests/mcp_http.rs`.
- In 240 the job "Windows code" failed too, since it compiles the same function.
- "CI Gate" also shows red when somebody cancels the run. This was so in 236 and 237, whose CI runs were cancelled at once.

## Time until the gates answer
Seconds from the start of the run to the end of the gate. These are three pull request runs in a row with a code change, and all of them found the caches of `main`.

| Pull request | CI Gate | Security Gate | Slowest job |
|---|---|---|---|
| 238 | 446 | 49 | Linux suite (rest), 414 |
| 239 | 445 | 50 | Linux suite (rest), 415 |
| 240 | 410 | 61 | Linux suite (cli-units), 380 |

A change of the root's `Cargo.lock` finds no cache, and every job builds the dependencies again. Such a run takes about 10 minutes and can take more, so the limit does not count for it (R25). Four of them, in seconds:

| Run | Reason | CI Gate | Slowest job |
|---|---|---|---|
| [53060479059](https://github.com/alfin-efendy/ryuzi/actions/runs/53060479059) | Merge of 230 into `main` | 640 | 435 |
| [53071711058](https://github.com/alfin-efendy/ryuzi/actions/runs/53071711058) | Merge of 232 into `main` | 572 | 538 |
| [53071956082](https://github.com/alfin-efendy/ryuzi/actions/runs/53071956082) | Pull request 234 | 617 | 588 |
| [53072015771](https://github.com/alfin-efendy/ryuzi/actions/runs/53072015771) | Pull request 231 | 636 | 597 |

## Billed minutes
The first pull request with a code change that ran with the caches of `main` was 238. GitHub rounds each job up to a whole minute.

| Workflow | Job | Seconds | Minutes |
|---|---|---|---|
| CI | Classify | 13 | 1 |
| CI | Checks | 38 | 1 |
| CI | Lint | 153 | 3 |
| CI | Windows code | 191 | 4 |
| CI | Linux suite (print) | 337 | 6 |
| CI | Linux suite (cli-root) | 282 | 5 |
| CI | Linux suite (cli-units) | 306 | 6 |
| CI | Linux suite (rest) | 414 | 7 |
| CI | CI Gate | 10 | 1 |
| Security | Classify | 13 | 1 |
| Security | Workflows | 14 | 1 |
| Security | Secrets | 21 | 1 |
| Security | Security Gate | 6 | 1 |
| Both | Sum | | 38 |

- The runs of 239 and 240 used 40 and 39 minutes.
- Without a cache, the run of 230 used 58 minutes.
- A merge into `main` runs both workflows again, which adds about as many minutes.
- The sum is below 100, so the owner has no choice to make between a paid plan and fewer checks.

## The Windows suite
- It ran on 2027-01-01 on `main` at b3addff50, started by hand ([run](https://github.com/alfin-efendy/ryuzi/actions/runs/53087294035)).
- 8,957 tests passed, 289 failed and 1,450 were ignored.
- The job took 89 minutes, and its limit is 120. GitHub bills 90 Windows minutes for it. That is about 7.5 percent of what the account may use in a month, over all systems.

## Caches
- All jobs of the three runs that read a cache found the one of `main`.
- The six caches of one state of the lock files hold 1,085 MiB together.
- On 2027-01-01 the repository had such a set for each of four states of the lock files, and about 5.8 GiB of caches from earlier workflows. Together they hold 10.8 GB, and the limit is 10 GB.
- GitHub then removes the caches that were not used for the longest time. Those are the ones of the earlier workflows.

## Dependabot and the Saturday run
- The first Dependabot runs took place on 2027-01-01 and succeeded ([cargo](https://github.com/alfin-efendy/ryuzi/actions/runs/53060480826), [GitHub Actions](https://github.com/alfin-efendy/ryuzi/actions/runs/53060480794)). They opened the pull requests 231 to 235.
- After the merge of 232, which changed `Cargo.lock`, Dependabot rebased two of the four pull requests that were left (231 and 234). Both workflows ran again for each, without a cache.
- The first Saturday run of the Security workflow is due on 2027-01-02.

## Still open
- The repair of the tests that fail on Windows, which is separate work. None of them is repaired yet.
- The run of the macOS suite. The owner agrees to it after seeing how many minutes are left.
- The result of the first Saturday run.
