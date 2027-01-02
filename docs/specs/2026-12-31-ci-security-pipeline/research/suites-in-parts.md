# suites-in-parts: how long do the Windows and macOS suites take when they are split into jobs?

Measured on GitHub on 2027-01-01 with eight runs of the CI workflow that were started by hand. All times are job times in minutes.

## Answer
- As one job, the Windows suite took 53.2 minutes and the macOS suite 37.6.
- As the four jobs of today, the slowest Windows job took 16.2 minutes with the build cache and 17.8 to 21.5 without it.
- As two jobs, the slower macOS job took 19.4 minutes without the cache.
- With more test threads than the runner has processors, tests failed that pass otherwise.
- GitHub did not always have a macOS runner free. In three of five runs at least one macOS job got none and was cancelled after 15 minutes.
- Two Windows tests failed by chance, each in one run.

## The suites as one job
Both ran on `main` at 5e3261c0d and passed.

| Suite | Minutes | Run |
|---|---|---|
| macOS | 37.6 | [53156614265](https://github.com/alfin-efendy/ryuzi/actions/runs/53156614265) |
| Windows | 53.2 | [53157896632](https://github.com/alfin-efendy/ryuzi/actions/runs/53157896632) |

## The suites in parts
The runs 1 and 2 had other parts than the later ones: `print`, `cli-root`, `cli-units` and `rest`. From run 3 on, the parts are those of `tools/ci/suite.mjs`. No run found a cache unless the table says so. The Windows runner has 4 processors and the macOS runner 3.

| Run | Commit | Test threads | Windows jobs | macOS jobs |
|---|---|---|---|---|
| [1](https://github.com/alfin-efendy/ryuzi/actions/runs/53158851187) | 8618c3e90 | 16 | 8.0, 8.4, 11.7, 15.0; three red | 6.9, 7.1, 9.0, 12.7; green |
| [2](https://github.com/alfin-efendy/ryuzi/actions/runs/53162128813) | 510988ead | Windows 8, macOS 16 | 11.1, 11.5, 15.2, 22.8; two red | 5.2, 7.4, 12.5, one without a runner; one red |
| [3](https://github.com/alfin-efendy/ryuzi/actions/runs/53165780348) | 10924e398 | one per processor | 13.1, 15.1, 18.6, 21.2; green | 10.6, 15.8, two without a runner |
| [4](https://github.com/alfin-efendy/ryuzi/actions/runs/53168810324) | 845578bff | one per processor | 14.6, 16.6, 17.1, 21.5; one red | 16.5, 19.4; green |
| [5](https://github.com/alfin-efendy/ryuzi/actions/runs/53171680148) | 845578bff | one per processor | 16.1, 16.1, 17.6, 17.8; one red | 16.3 with the cache, one without a runner |
| [6](https://github.com/alfin-efendy/ryuzi/actions/runs/53175176895) | 845578bff | one per processor | 10.3, 11.1, 13.9, 16.2 with the cache; green | not started |

## Why tests failed
| Run | Failures | Reason |
|---|---|---|
| 1 | 14 Windows tests of `background::remove` | The step ran in Git Bash, whose `git` finds no `sh` when a test narrows the PATH. The step now puts the other `git` first. |
| 1, 2 | 2 tests of `tools/conpty-capture` | Both used a folder with the same name. Each has its own now. |
| 1, 2 | 4 Windows tests in run 1, 2 in run 2, and 1 macOS test in run 2 | They passed in every run with one test thread per processor. |
| 4 | `declared_list_change_lists_again_during_the_call` in `apps/cli/tests/mcp_http.rs` | Its limit of 15 seconds also covers the build of `tools/mcp-peer` when no earlier test built it. |
| 5 | `rm_keeps_unpushed_work_until_the_discard_it_offered` in `apps/cli/tests/background/remove.rs` | The worktree's lock names the process that made it only by its ID. That process had ended, and Windows had most likely given the ID to another one. |

The last two are the failures by chance that R24 wants repaired. Pull request 258 repairs both, and its measurements on Windows confirm the reason of the second one.

- The split most likely made the first one possible. In one job, `background` ran before `mcp_http` and built `tools/mcp-peer`. Now `background` runs in another job, so `mcp_http` is the first program of its job that needs it.
- The second one does not depend on the split.

## The build cache
One cache serves all jobs of a suite, because each of them needs nearly the same crates. It holds 227 MiB on Windows and 212 MiB on macOS.

| Job | Build without the cache | Build with it |
|---|---|---|
| Windows `stream-json` | 5m25 to 6m27 | 1m43 |
| Windows `background` | 4m21 to 7m31 | 1m53 |
| Windows `cli-root` | 5m31 to 5m54 | 1m06 |
| Windows `rest` | 5m26 to 8m31 | 3m24 |
| macOS `cli-root+rest` | 3m36 | 1m30 |

It saves each Windows job about 2 to 6 minutes, so it stays.

## macOS runners
- The four jobs of runs 1 to 3 got 4, 3 and 2 runners. The two jobs of runs 4 and 5 got 2 and 1.
- A job that gets none ends after 15 minutes as cancelled. The message is "The job was not acquired by Runner of type hosted even after multiple attempts".
- The accepted answer in GitHub's community forum, of 2026-12-13, confirms that macOS runners are short. Its author writes for GitHub and expects normal service for public repositories "roughly" over January and February 2027. He calls it a plan, not a promise ([discussion 211885](https://github.com/orgs/community/discussions/211885)).
- Two jobs need half as many runners as four, and the slower of them took 19.4 minutes.
- A [run by hand on 2027-01-02](https://github.com/alfin-efendy/ryuzi/actions/runs/53286725489), on 3605b2432, was still short of them. `cli-root+rest` got a runner after 10 minutes and passed, and `stream-json+background` got none. That run does not count for R24.

## Still open
- The time of the macOS job `stream-json+background` with the cache. It got no runner in the run that had one.
