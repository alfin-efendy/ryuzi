# first-runs: do both gates turn red, and how long and how many minutes does a pull request need?

Read from GitHub on 2027-01-01, the day on which pull request 230 brought both workflows to `main`. The repository became public on the same day, at about 09:50 UTC. The times and minutes up to "Caches" are from before that, unless a line says otherwise.

## Answer
- Both gates turn red for every fault they stand for, and green without one (SC1, SC2, SC3).
- "CI Gate" answers within 446 seconds and "Security Gate" within 61 seconds with the caches of `main` (SC6, at most 600).
- A pull request with a code change uses 38 to 40 billed Linux minutes over both workflows (SC5, at most 100).
- The Windows and macOS suites pass on `main`. The first Windows run had 289 failures. [windows-failures.md](windows-failures.md) names them (SC4) and says what became of them.
- In the public repository "Security Gate" also needs CodeQL, and it answered after 655 to 1,012 seconds on six pull requests. That is above the 600 seconds of SC6, which was set for the private repository.
- In the public repository the Windows suite took 46 to 53 minutes as one job. Since pull request 256 both suites are split into jobs, and [suites-in-parts.md](suites-in-parts.md) holds their times.
- A pull request with a code change runs the Windows suite since 2027-01-02, so "CI Gate" answers only when its longest job ends. That job took 16 to 20 minutes in the three green runs [53175176895](https://github.com/alfin-efendy/ryuzi/actions/runs/53175176895), [53219592564](https://github.com/alfin-efendy/ryuzi/actions/runs/53219592564) and [53222815524](https://github.com/alfin-efendy/ryuzi/actions/runs/53222815524).
- GitHub started the first Saturday run of the Security workflow 6 hours and 26 minutes late, and every job passed.
- Tests that fail by chance turned 4 of 16 runs red on 2027-01-02. Pull request 268 repairs the tests behind three of them, and the next 8 runs were green. The test behind the fourth is not repaired yet.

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

## The Windows and macOS suites

| Suite | Run | Commit | Passed | Failed | Minutes |
|---|---|---|---|---|---|
| Windows | [53087294035](https://github.com/alfin-efendy/ryuzi/actions/runs/53087294035) | b3addff50, `main` | 8,957 | 289 | 89 |
| Windows | [53107776262](https://github.com/alfin-efendy/ryuzi/actions/runs/53107776262) | 29c377b20 | 9,234 | 14 | 89 |
| Windows | [53131553040](https://github.com/alfin-efendy/ryuzi/actions/runs/53131553040) | dc3e5ec27 | 9,249 | 0 | 46 |
| Windows | [53136716855](https://github.com/alfin-efendy/ryuzi/actions/runs/53136716855) | ff4b412e8, `main` | 9,249 | 0 | 47 |
| macOS | [53109596415](https://github.com/alfin-efendy/ryuzi/actions/runs/53109596415) | 32ea23d60 | 7,457 | 1 | 19 |
| macOS | [53131553040](https://github.com/alfin-efendy/ryuzi/actions/runs/53131553040) | dc3e5ec27 | 7,460 | 0 | 31 |
| macOS | [53136716855](https://github.com/alfin-efendy/ryuzi/actions/runs/53136716855) | ff4b412e8, `main` | 7,459 | 1 | 36 |
| macOS | [53156614265](https://github.com/alfin-efendy/ryuzi/actions/runs/53156614265) | 5e3261c0d, `main` | 7,460 | 0 | 38 |
| Windows | [53157896632](https://github.com/alfin-efendy/ryuzi/actions/runs/53157896632) | 5e3261c0d, `main` | 9,249 | 0 | 53 |

- All runs from 53131553040 on took place in the public repository, whose runners are free. Its Windows runners have 4 processors, and those of a private repository have 2.
- The first failure on macOS was `foregrounding_a_background_launch_opens_the_dialog`. It showed a fault of Ryuzi, which pull request 250 repairs.
- The second was `drop_ends_a_peer_and_its_descendant_after_the_eof_grace_period`. The test looked too early at whether a process had ended, and pull request 254 repairs it. A full suite on a Mac then showed the same kind of mistake in a sign-in test. Pull request 255 repairs that test and a second one with the same mistake.
- Two tests of the Windows suite failed by chance on 2027-01-01, one in each of two runs. Pull request 258 repairs both. One of them showed a fault of Ryuzi: it took a later program for an ended Session, because Windows had given that program the Session's process ID.
- With these repairs [the Windows suite](https://github.com/alfin-efendy/ryuzi/actions/runs/53222815524) passed on 2027-01-02 as four jobs, with 9,251 tests. The longest job took 18 minutes.
- Before the repository was public, a Windows run was billed as 90 minutes. That was about 7.5 percent of what the account could use in a month, over all systems.
- The owner decided on 2027-01-02 that pull requests run the Windows suite first, and the macOS suite once GitHub has enough runners for it (D29). `CI_ALL_SYSTEMS` is `windows` since 2027-01-02 01:34 UTC.
- The first pull requests after that were 259 to 262, from Dependabot. On [pull request 260](https://github.com/alfin-efendy/ryuzi/actions/runs/53236406311) the new `windows-sys` does not compile with Ryuzi. All Windows jobs failed, the Linux suite passed, and "CI Gate" turned red.

## Tests that failed by chance on 2027-01-02
These are the runs of CI on pull requests and on `main` that ran the Windows tests to the end. Two runs of pull request 260 are left out, because its code did not compile on Windows. Cancelled runs are left out too.

| State of the tests | Runs | Red by chance |
|---|---|---|
| Before pull request 268 | 16 | 4 |
| With pull request 268 | 8 | 0 |

- Three red runs are [53243011821](https://github.com/alfin-efendy/ryuzi/actions/runs/53243011821), [53243781627](https://github.com/alfin-efendy/ryuzi/actions/runs/53243781627) and [53244764735](https://github.com/alfin-efendy/ryuzi/actions/runs/53244764735). In the first one a Linux test failed by chance too.
- The fourth is the [first attempt of 53241025405](https://github.com/alfin-efendy/ryuzi/actions/runs/53241025405/attempts/1), on pull request 264. `print_background_bash_timeout_ends_descendants` of `apps/cli/tests/tool_loop.rs` found no file with the process IDs that its command writes. Pull request 268 does not repair this test. The second attempt was cancelled, so GitHub lists the run as cancelled.
- Eight green runs do not show that no other test fails by chance.
- The runs with pull request 268 are [53250429762](https://github.com/alfin-efendy/ryuzi/actions/runs/53250429762), [53252566292](https://github.com/alfin-efendy/ryuzi/actions/runs/53252566292), [53252607247](https://github.com/alfin-efendy/ryuzi/actions/runs/53252607247), [53252612785](https://github.com/alfin-efendy/ryuzi/actions/runs/53252612785), [53254613381](https://github.com/alfin-efendy/ryuzi/actions/runs/53254613381), [53255678924](https://github.com/alfin-efendy/ryuzi/actions/runs/53255678924), [53255699336](https://github.com/alfin-efendy/ryuzi/actions/runs/53255699336) and [53256862842](https://github.com/alfin-efendy/ryuzi/actions/runs/53256862842).

## The rules on `main`
Read from GitHub on 2027-01-02, for ticket 16.

- The ruleset `main` requires a pull request, "CI Gate" and "Security Gate". It refuses a force push and the deletion of the branch, and nobody may bypass it.
- The owner pushed an empty commit directly to `main`. GitHub refused it with "push declined due to repository rule violations".
- The ruleset stopped requiring an up-to-date branch at 04:32 UTC, with the owner's yes. Ticket 16 wanted that only after a push to `main` had run the tests. The first such run, [53248726154](https://github.com/alfin-efendy/ryuzi/actions/runs/53248726154), started within the next minute and was green at 04:53 UTC. So the order that the ticket asks for was not kept.
- Secret scanning, push protection and private vulnerability reporting are on.
- Pull request 262 ran [the Windows suite](https://github.com/alfin-efendy/ryuzi/actions/runs/53242985475) and [CodeQL](https://github.com/alfin-efendy/ryuzi/actions/runs/53242985426), and both gates waited for them. On pull request 260 the Windows suite failed, and ["CI Gate" turned red](https://github.com/alfin-efendy/ryuzi/actions/runs/53242989031).

## CodeQL
These runs are from the public repository.

| Pull request | CodeQL | Security Gate | Findings |
|---|---|---|---|
| [252](https://github.com/alfin-efendy/ryuzi/actions/runs/53125106128) | 776 s | 819 s | 0 |
| [253](https://github.com/alfin-efendy/ryuzi/actions/runs/53131553152) | 624 s | 655 s | 0 |
| [254](https://github.com/alfin-efendy/ryuzi/actions/runs/53150240922) | 986 s | 1,012 s | 0 |
| [255](https://github.com/alfin-efendy/ryuzi/actions/runs/53154948198) | 781 s | 808 s | 0 |
| [256](https://github.com/alfin-efendy/ryuzi/actions/runs/53216698391) | 638 s | 735 s | 0 |
| [258](https://github.com/alfin-efendy/ryuzi/actions/runs/53228686873) | 706 s | 751 s | 0 |

- These runs say nothing about code that the pull requests did not change.
- The first analysis of all of today's `main` is [a run by hand](https://github.com/alfin-efendy/ryuzi/actions/runs/53238230286) on 2027-01-02, on ab4f3d42e. CodeQL took 955 seconds. "Security Gate" answered after 1,355 seconds, and the jobs waited for a free runner for more than 350 of them. Every job passed. The findings are on the Security page.

## Caches
- All jobs of the three runs that read a cache found the one of `main`.
- The six caches of one state of the lock files hold 1,085 MiB together.
- On 2027-01-01 the repository had such a set for each of four states of the lock files, and about 5.8 GiB of caches from earlier workflows. Together they hold 10.8 GB, and the limit is 10 GB.
- GitHub then removes the caches that were not used for the longest time. Those are the ones of the earlier workflows.

## Dependabot and the Saturday run
- The first Dependabot runs took place on 2027-01-01 and succeeded ([cargo](https://github.com/alfin-efendy/ryuzi/actions/runs/53060480826), [GitHub Actions](https://github.com/alfin-efendy/ryuzi/actions/runs/53060480794)). They opened the pull requests 231 to 235.
- After the merge of 232, which changed `Cargo.lock`, Dependabot rebased two of the four pull requests that were left (231 and 234). Both workflows ran again for each, without a cache.
- The first Saturday run of the Security workflow was due on 2027-01-02 at 01:30 UTC. GitHub had not started it by 03:13 UTC, so the owner had the workflow run by hand.
- GitHub started it at 07:56 UTC ([53269031738](https://github.com/alfin-efendy/ryuzi/actions/runs/53269031738)), on 9fbed392c. All jobs passed. CodeQL took 1,008 seconds, and "Security Gate" answered after 1,035 seconds.

## Still open
- The repair of `print_background_bash_timeout_ends_descendants`, and whether other tests of the Windows suite fail by chance on a pull request.
- Whether GitHub has enough macOS runners to run that suite on every pull request (D29).
