---
title: "CI and security pipeline on GitHub Actions"
spec_id: ci-security-pipeline
status: in-progress
size: standard
created: 2026-12-31
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:41d8b4d3523bb626deb5f094edf5ab3ca04924670fbe387a6b2f33d8b8a675e4"
language: id
published: []
tickets: docs/specs/2026-12-31-ci-security-pipeline/tickets/
tracker: local
tracker_epic: ""
---

# CI and security pipeline on GitHub Actions

## Summary

Every pull request into `main` gets checked by GitHub Actions before it is merged. One workflow, CI, checks the code and runs the tests. A second one, Security, looks for vulnerable dependencies, secrets and unsafe workflows. Each ends in one check that is green or red: "CI Gate" and "Security Gate". Today the repository has no workflow at all, so a person has to run every check by hand. The repository will become public later, and the pipeline is built so that one switch then adds the full Windows and macOS suites to every pull request.

## Intent and success

The owner asked for "CI dan security pipline di github action seperti repo medicore", and for an audit of the repository's settings on GitHub. He also said that the repository becomes public "ketika seluruh ticket nya sudah selesai semua". The aim below was put to him, and he went on without changing it. Each pull request is tested automatically on macOS, Linux and Windows before the merge. Secrets and vulnerable dependencies are found before the repository is opened to the public.

- **SC1** "CI Gate" turns red for each of three pull requests: one breaks a test on Linux, one has a type error in Windows-only code, one adds a Clippy warning. A pull request without such a fault turns it green.
- **SC2** A pull request that adds a made-up Google OAuth client secret turns "Security Gate" red, and the run's log does not show the value.
- **SC3** A pull request that adds a dependency version with a published advisory turns "Security Gate" red.
- **SC4** The first Windows run started by hand names every test of the default lane that fails. No such list exists for the present `main`.
- **SC5** A pull request with a code change uses at most 100 Linux minutes over both workflows, so that 20 of them fit into one month of the present plan. These are billed minutes, with each job rounded up and with the caches of `main` in place.
- **SC6** "CI Gate" and "Security Gate" each answer at most 10 minutes after the run of a pull request with a code change starts. Three such runs in a row show it, under the conditions of R25 and while the repository is private. The owner on a longer wait: "karena sangat lama kalau lebih dari 10 menit".

## Goals, non-goals, anti-goals

- Goal: a merge into `main` without a person having run the checks by hand.
- Goal: the same workflows before and after the repository becomes public.
- Non-goal: speed beyond SC6, and an answer of the Windows and macOS suites within 10 minutes. They are split into jobs, but their tests take longer than those on Linux.
- Anti-goal: a green gate that did not run what it stands for.
- Anti-goal: an automatic retry of a failed test. It hides the failure and keeps its cause.

## Requirements

### Code

- **R1** A pull request into `main` runs all of these:
  - `cargo fmt --check` for the root workspace and for each of the six packages under `tools/`.
  - `cargo clippy --all-targets --locked -- -D warnings` for the root workspace and for each of those packages.
  - The same Clippy command for the Windows code of the root workspace and of the six packages, with the target `x86_64-pc-windows-gnu`, on a Linux runner.
  - `make docs-check`.
  - The checks of R26, R27 and R28.
  - The full default test lane on Linux with `tools/test/test.sh`, and the tests of five packages under `tools/`. The sixth, `tools/conpty-capture`, calls Windows functions, so its tests link only on Windows.
- **R2** A pull request whose changed paths all lie under `docs/specs/` runs only the formatting check and `make docs-check`. Every other pull request runs everything of R1.
  - Given a pull request that moves a file from `crates/` to `docs/specs/`, when CI classifies it, then it runs everything, because the old path counts too.
  - Given a pull request that changes `docs/adr/`, when CI classifies it, then it runs everything, because a test reads ADR 0020.
- **R3** "CI Gate" is green only when every job that had to run succeeded.
  - Classify runs in every run and says `true` or `false` for each other job. It decides from the event, the changed paths, the input of a run started by hand and the variable of R5. It also takes into account whether the repository is private and whether the pull request comes from a fork.
  - A skipped job is accepted only when Classify said exactly `false` for it.
  - A failed or cancelled job turns the gate red, and so does a job that the gate does not know.
- **R4** The owner can start the full default test lane on Windows, on macOS, or on both, for any branch, from the Actions page or with `gh workflow run`. Each suite is split into jobs that run side by side. After its tests, also when they failed, the macOS suite runs the Clippy command for the root workspace. Only a Mac can compile the code that is for macOS alone. The Windows suite also runs the tests of `tools/conpty-capture`, which link on no other system.
- **R5** With the repository variable `CI_ALL_SYSTEMS` set to `true`, every pull request that runs the Linux suite also runs the Windows and macOS suites, and "CI Gate" needs both. With `windows` or `macos` this holds for that one alone. With any other value neither runs on a pull request. Switching needs no change to a file. GitHub does not pass the variable to a pull request from a fork. For a fork's pull request into the public repository, both suites run whenever the Linux suite runs.
- **R6** No workflow retries a test. No workflow leaves out a test that the default lane runs on a developer's computer.
- **R7** A push to `main` runs everything of R1, and each suite that `CI_ALL_SYSTEMS` adds to pull requests. It does so for every push, also when only documents changed. It saves the build caches that pull requests read.
- **R8** The Rust version is pinned to 1.101.0 in `rust-toolchain.toml`, with `rustfmt` and `clippy`. The owner moves to a new version with a pull request of its own.
- **R25** A pull request gets the answer of "CI Gate" at most 10 minutes after the run starts. The Linux suite is split into jobs that run side by side, and each test program of the default lane belongs to exactly one of them. A test program that nobody assigned still runs. The Windows and macOS suites are split by the same rule.
  - The limit counts when the caches of `main` fit, which means that the pull request changes no `Cargo.toml`, no `Cargo.lock`, not `rust-toolchain.toml`, not `tools/test/test.sh` and not the CI workflow. A pull request that does builds the dependencies again and may take longer.
  - It does not count for a run with the Windows or macOS suite in it (R5).
- **R26** Duplicated lines make up at most 1% of the product code in Rust. A copy counts from 5 lines and 70 tokens on, and comments do not count. Test files are left out, which are `tests/` folders, `tests.rs` and `*_tests.rs`. A test module inside a product file counts. Above 1% the check is red and names both places of each copy.
- **R27** A dependency that a `Cargo.toml` names and no code uses turns the check red. This holds for the root and the six packages under `tools/`.
- **R28** A function of the product code whose cognitive complexity is above 25, as Clippy counts it on Linux and for the Windows target, turns the check red. Tests are left out, and so is code that only macOS has. The 38 functions that are above it on the day this check starts carry a mark with a reason and pass. Clippy asks for the mark to go once such a function is at 25 or less.

### Security

- **R9** The root's Cargo manifest and the six under `tools/` each have a lock file of their own, and all seven are checked. Each of these faults turns the check red:
  - a published vulnerability;
  - a yanked version;
  - a licence outside the list under Constraints;
  - a source other than crates.io.

  A notice that a crate is unmaintained or unsound appears in the log as a warning only. It covers dependencies of dependencies too, which cargo-deny leaves out unless `deny.toml` asks for them.
- **R10** The dependency check runs for a pull request or a push that changes a `Cargo.toml`, a `Cargo.lock`, `deny.toml` or the Security workflow. It runs in every weekly run and every run started by hand, so that an advisory published later is found without turning an unrelated pull request red.
- **R11** The secret check reads the whole tree, and the commits that the pull request adds. An unreviewed finding turns it red. The log never shows the value.
- **R12** The secret check also finds Google OAuth client secrets, which start with `GOCSPX-`. The default rules of Gitleaks 8.30.1 do not report the one that the Antigravity adapter holds.
- **R13** Every workflow file is checked for errors with actionlint and for unsafe patterns with zizmor, on every pull request. Any finding turns the check red.
- **R14** "Security Gate" follows the rule of R3 for the jobs of the Security workflow.
- **R15** The Security workflow runs every Saturday at 01:30 UTC on `main`, and can be started by hand.
- **R16** Every action is pinned to a full commit SHA, with its version in a comment. Every downloaded program is checked against a SHA-256 kept in the workflow.
- **R17** No workflow uses a repository secret or the event `pull_request_target`. The token of each workflow is `contents: read`. The CodeQL job alone also gets `security-events: write`.
- **R18** Dependabot opens version updates every Saturday for the Cargo packages and for GitHub Actions. Minor and patch updates come together in one pull request for each ecosystem. A version must be at least 3 days old. Security updates do not wait.

### Before the gates count

- **R19** `main` passes both workflows before anyone relies on the gates. This needs:
  - a Clippy cleanup on Linux, on macOS, on the Windows target and in `tools/`;
  - `serde_json` 1.0.157 or later in the three lock files that hold 1.0.154;
  - a `serde_core` that is not yanked in the lock files of `tools/conpty-capture` and `tools/mcp-peer`, which hold 1.0.229;
  - a default test lane that passes on Linux with 2 processors and 8 GB of memory, run after run.
- **R20** The repository's settings on GitHub are those of the table under Settings.

### Once the repository is public

- **R21** CodeQL checks the Rust code and the workflows on every pull request and every week, and "Security Gate" needs it. While the repository is private the job is skipped, and the gate accepts that only then.
- **R22** A ruleset on `main` requires a pull request and both gates. It refuses a force push and the deletion of the branch. A pull request may be merged when its branch lacks newer commits of `main`, because R7 tests the result of each merge. This changes before anything is released from `main` without a person: the ruleset then also requires an up-to-date branch.
- **R23** Secret scanning, push protection and private vulnerability reporting are on.
- **R24** `CI_ALL_SYSTEMS` is `windows`, and later `true`. Both suites have passed on `main` before it is set.
  - It must not become `windows` before the two Windows tests are repaired that failed by chance. [The measurements](research/suites-in-parts.md) name them.
  - It must not become `true` while GitHub is short of macOS runners. The shortage counts as over when each macOS job of three runs, started on three different days, got a runner.
  - The 10 minutes of SC6 and R25 do not hold for a run with one of these suites or with CodeQL.
  - Until it is `true`, GitHub runs the macOS suite on `main` once a day, with no other job than Classify and the gate. These runs count for the shortage. The schedule is removed when `CI_ALL_SYSTEMS` becomes `true`, because each push to `main` then runs the suite.

## Current state

- `main` has no `.github` folder. The old workflows went away with the rewrite.
- The two test scripts, `tools/test/test.sh` and `tools/test/test.ps1`, set up everything that the tests need besides system packages.
- For the root workspace, Clippy gives about 120 warnings on macOS and on Linux, and 3 for the Windows target. Nearly all name test helpers and imports that only the Windows tests use.
- On the tree of `2de60b544`, 7,443 tests passed on macOS and 7,493 on Linux, with no failure. The Linux run was in an Ubuntu 26.04 container as a user without root rights.
- No Windows run of the present `main` exists. The last one, on an older commit and a very busy computer, had 22 failures that nobody has looked into. The text of pull request 228 names them.
- The Windows code type-checks from Ubuntu 26.04 for `x86_64-pc-windows-gnu`.
- [ADR 0011](../../adr/0011-tools-clearances-records-and-raw-captures.md) and the [product-parity spec](../2026-12-17-product-parity/spec.md) already ask for Clippy without warnings. `main` does not meet that yet.
- A clean build of all test programs, without debug information and incremental data, takes 1.4 GB and 239 seconds of processor time on an Apple silicon Mac. The tests themselves took 550 to 965 seconds on computers with 10 to 18 processors.
- In a container with 2 processors and 8 GB of memory on the team's server, compiling took 6 minutes and the default lane 35 minutes. The tests in `stream_json` alone took 13 of them. 2 of the 7,493 tests failed, and both pass on faster computers.
- The first run of "CI Gate" on GitHub, on 2026-12-31, took 35 minutes. The Linux suite compiled for 4 minutes and tested for 30, of which `stream_json` alone took 13. That program mostly waits: on 2 processors it takes 798 seconds with 2 test threads and 189 with 16. [The measurements](research/speed-and-code-quality.md) name each part.
- Outside the test files there are 170 copies, which are 0.49% of 374,350 lines. No dependency is unused. 38 functions have a cognitive complexity above 25: 37 in the root workspace and 1 in `tools/conpty-capture`. The highest is 158.
- In `tools/`, Clippy without warnings fails only for `tools/mock-provider`, for both targets, with one complaint about a complex type. The tests of the five packages of R1 pass on macOS. Those of `tools/mcp-peer` need `RYUZI_TEST_ROOT` to name an existing directory.
- cargo-deny 0.22.3 reports three vulnerabilities, all in `serde_json` 1.0.154: RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659. The root, `tools/conpty-capture` and `tools/mcp-peer` hold that version. The two tool packages also hold a yanked `serde_core`. The root holds the unmaintained `paste`, and `lru` 0.12.5 with two notices that it is unsound. It comes in through `ratatui` 0.29.0, and one Dependabot alert for it is open.
- Gitleaks 8.30.1 reports 23 findings in the tree. The files are tests, recorded fixtures and research registers, and earlier review judged their values made up.
- On GitHub every action is allowed, pinning is not required, and workflows may approve pull requests. Three Actions secrets are left over from the old workflows, and nothing uses them.

## Constraints

- The repository is private on a personal Free account. Its monthly 12 USD of compute is about 2,000 Linux minutes, or 1,200 Windows minutes, or 193 macOS minutes, from one shared pool. When it is used up, runs stop until the next month.
- A private Free repository cannot force a merge to wait for a check, and it has no CodeQL, secret scanning, push protection or environments. All of these are free once the repository is public, and so are the minutes.
- Caches hold at most 10 GB, and artifacts at most 500 MB.
- The Windows image holds Visual Studio with the C++ tools, LLVM and CMake, and the macOS image holds CMake, Ninja, Go and Perl. Whether the suites need more than that shows only in their first run.
- A private repository's Linux and Windows runners have 2 processors and 8 GB of memory. Its macOS runners have 3 processors and 7 GB.
- Runner images: `ubuntu-26.04`, `windows-2025`, `macos-26`.
- Ubuntu packages for the build and the tests: `clang libclang-dev cmake ninja-build golang perl libssl-dev binutils pkg-config ripgrep iputils-ping`.
- Ubuntu packages for the Windows code: `gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix nasm`.
- Allowed licences: `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-3-Clause`, `BSL-1.0`, `CDLA-Permissive-2.0`, `ISC`, `Unicode-3.0`, `Unlicense`, `Zlib`, `0BSD`. A crate with a choice of licences passes when one of them is on the list. Ryuzi's own crates have no licence field yet and are left out of this check.
- Tools and their SHA-256 for Linux on x86-64:

| Tool | Version | SHA-256 of the release file |
|---|---|---|
| cargo-deny | 0.22.3 | `f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c` |
| Gitleaks | 8.30.1 | `551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb` |
| zizmor | 1.34.0 | `00033f081cb32597a3b65c1eb127d463fa2ea3a568ff3f0c0a0b7eeb4c0fed50` |
| actionlint | 1.7.12 | `8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8` |
| jscpd | 5.4.4 | `14c45e3a679b358548d7c27b2c495bb24cd11bd2619b65cbe4dacffca9655941` |
| cargo-machete | 0.10.1 | `785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5` |

## Approaches considered

1. **Two workflows, each with one gate, and a switch for the other systems (chosen).** This is the shape of the medicore pipeline, reduced to what a Rust repository needs. A reviewer reads two checks, and the ruleset of R22 later names only these two.
2. The full Linux, Windows and macOS suites on every pull request from today. Rejected for now: if one macOS run takes 40 minutes, the month's minutes are gone after four or five runs. R5 turns this on when minutes are free.
3. A runner of our own on the team's Linux server. Rejected: other projects share that server, and GitHub advises against own runners for public repositories, because a stranger's pull request would run code on them.
4. A copy of the medicore workflows. Rejected: most of their 3,000 lines serve Go, a web app and deployments that Ryuzi does not have.

## Design

### Workflows and jobs

CI starts on a pull request into `main`, on a push to `main`, every day at 03:17 UTC (R24), and by hand. A start by hand has one input, `systems`, which is `windows`, `macos` or `both`.

| Job | Runner | What it does | When |
|---|---|---|---|
| Classify | Linux | Says for each other job whether it has to run (R3) | always |
| Checks | Linux | Formatting and `make docs-check` | pull request and push |
| Lint | Linux | Clippy for the root and the tools with the limit of R28, jscpd (R26), cargo-machete (R27), and the tests of the CI scripts | R2, R7 |
| Windows code | Linux | Clippy for `x86_64-pc-windows-gnu`, root and tools, with the limit of R28 | R2, R7 |
| Linux suite, several jobs | Linux | Each runs its part of `tools/test/test.sh --no-fail-fast` or of the tests of the tools (R25) | R2, R7 |
| Windows suite, several jobs | Windows | Each runs its part of `tools/test/test.ps1 --no-fail-fast`, and one also the tests of `tools/conpty-capture` | R4, R5, R7 |
| macOS suite, several jobs | macOS | Each runs its part of `tools/test/test.sh --no-fail-fast`, and one also Clippy for the root | R4, R5, R7, R24 |
| CI Gate | Linux | R3 | always |

A run started by hand runs only Classify, the suites that its input names, and the gate. The daily run does the same with the macOS suite.

Security starts on a pull request into `main`, on a push to `main`, every Saturday, and by hand.

| Job | What it does | When |
|---|---|---|
| Classify | Says for each other job whether it has to run (R10, R21) | always |
| Dependencies | cargo-deny for the seven manifests | R10 |
| Secrets | Gitleaks over the tree, and over the commits of the pull request | always |
| Workflows | actionlint and zizmor | always |
| CodeQL | Rust and GitHub Actions | R21 |
| Security Gate | R14 | always |

A new push to a pull request cancels the older run of the same workflow. Each job of the Linux suite ends after 90 minutes at the latest, each job of the Windows and macOS suites after 120, and every other job after 60. A job that reaches its limit has failed.

### Policies in the repository

- `deny.toml` holds the licence list, crates.io as the only source, and the accepted advisories. Each accepted advisory names its id, the reason and the date on which somebody should look at it again. The date is for the reader, and nothing enforces it. Two versions of one crate are a warning only.
- `.gitleaks.toml` extends the default rules with the rule of R12. Reviewed findings are accepted by their value, not by line, because lines move in files that change often. The client secret in the Antigravity adapter is the exception: it is accepted by rule and file, so that the value is not copied into a second place.
- `.github/dependabot.yml` holds R18. Its commits follow the repository's style, `chore(deps): …`.

### Settings

| Setting on GitHub | Now | Wanted |
|---|---|---|
| Actions that may run | all | GitHub's own, and those named in the workflows |
| Pinning to a full SHA required | no | yes |
| Workflows may approve pull requests | yes | no |
| Default token | read | read |
| Dependabot alerts and security updates | on | on |
| Actions secrets | three unused | none |

The owner changes these, or agrees to each change before someone else makes it. A deleted secret cannot be read back. So before deleting `CATALOG_FEED_PRIVATE_KEY`, `FIRST_PARTY_PRIVATE_KEY` and `NPM_TOKEN`, the owner confirms that each is kept elsewhere or no longer needed. He also revokes the npm token at npm if nobody uses it.

No API contract, no data model and no user interface are part of this work.

## Behaviour, edge cases and errors

- The commit to compare with is missing, is not an ancestor, or is all zeros, as on a new branch. The classifier then selects everything.
- A pull request changes only a workflow file. Everything of R1 runs, because the path is not under `docs/specs/`.
- A pull request comes from Dependabot or, later, from a fork. The workflows still work, because they need no secret and only read.
- The month's minutes are used up. No run starts and no gate reports. While the repository is private the owner can still merge, and decides that himself.
- An advisory is published for a version that `main` already holds. Open pull requests that change no dependency stay green. The next Saturday run turns red, and GitHub sends the owner a mail.
- A test program is added and nobody assigns it to a job of the Linux suite. One of these jobs runs every program that the others do not name, so it runs there.
- A copy is right as it is, for example two tables that only look alike. As long as the share stays below 1%, nothing has to be done.
- cargo-machete takes a dependency for unused that a build script or a macro uses. It is listed in that package's `Cargo.toml` as an exception, with the reason.
- A new function is above the limit of R28 and cannot be split without harm. It gets the mark with a reason, and the reviewer decides whether the reason is good enough.
- The first Windows or macOS run reaches its limit. The builder splits that suite into several jobs, so that the list of SC4 is complete.
- A pull request changes code that only macOS has, while `CI_ALL_SYSTEMS` does not ask for the macOS suite. "CI Gate" does not cover it. The owner starts the macOS suite by hand for such a branch.
- GitHub has no macOS runner free. It cancels the job after about 15 minutes, and the gate turns red. A person starts the job again. This is no retry of a test, because none ran. A daily run (R24) stays red, and GitHub may send a mail about it. The next day brings another one.
- A pull request adds a secret in one commit and removes it in a later one. "Security Gate" stays red, because the value is still in the commits. The author revokes the secret and rewrites the branch.
- A download fails, such as the advisory database or a tool's release file. The job fails, and a person starts it again.
- A new version of cargo-deny, Gitleaks, zizmor, actionlint, jscpd or cargo-machete appears. Dependabot does not see these programs, so a person changes the version and the SHA-256 by hand.
- An advisory has no fixed version. It is accepted in `deny.toml` with a reason and a date.
- A test passes on a fast computer and fails on a runner with 2 processors. It counts as a defect of the test or the program and is fixed. A longer limit or a retry in the workflow is not the answer (R6).
- Two pull requests are green by themselves and break `main` together. The push to `main` runs the tests and turns red, and GitHub sends a mail to the person who merged. That person repairs `main` or reverts the merge before the next one.

## Testing decisions

- The seam is a pull request on GitHub: a commit goes in, and the two gates come out. SC1 to SC3 are shown with pull requests made for that purpose. These are closed without a merge.
- The classifier and the gate decision are scripts that also run on a developer's computer. Their tests cover each case of R2 and R3 and run in the Lint job.
- Nobody tests that GitHub starts the Saturday run. The first one is looked at by hand.

## Rollout

1. Clean `main` (R8, R19), in pull requests that change no behaviour.
2. Add CI. Record the minutes of its first complete run in this spec's folder and compare them with SC5 and SC6.
3. Add Security, the policies and Dependabot.
4. Change the settings (R20).
5. Start the Windows and macOS suites by hand and record the failures (SC4). Each failure is then fixed as separate work.
6. When the repository is public, do R21 to R24.

To back out, delete the workflow file or disable the workflow on the Actions page. Nothing else in the repository depends on it.

If step 2 shows more than 100 minutes, the owner decides between a paid plan and fewer checks for each pull request. The builder does not drop a check to fit. If a run takes more than 10 minutes, the builder splits the slowest job further, as long as SC5 holds.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | The medicore pipeline is the model | medicore, a new shape | medicore, reduced | user |
| D2 | Tests are not retried; tests that fail now and then are fixed | retry, fix | fix | user |
| D3 | The repository becomes public later | now, later | later | user |
| D4 | While private, a pull request runs the full suite on Linux only | Linux; Linux and Windows; all three | Linux | agent's call |
| D5 | Windows and macOS suites start by hand until the switch is set | by hand, weekly, never | by hand | agent's call |
| D6 | No GitHub Pro; until the repository is public the gates only inform | Free, Pro | Free | agent's call |
| D7 | Clippy warnings fail the gate, after a cleanup | fail, only report | fail, as ADR 0011 asks | agent's call |
| D8 | cargo-deny checks the dependencies | cargo-deny, OSV-Scanner, both | cargo-deny: on 2026-12-31 both named the same three vulnerabilities, and it also checks licences and sources | agent's call |
| D9 | No Semgrep | with, without | without: its free Rust set has 11 rules, and their licence allows internal use only | agent's call |
| D10 | Only `docs/specs/` counts as documentation | `docs/`, `docs/specs/` | `docs/specs/`: a test reads an ADR | agent's call |
| D11 | A push to `main` does not repeat the tests | repeat, compile only | compile only, for the minutes. D31 replaces this | agent's call |
| D12 | Pin Rust to 1.101.0 | pin, newest | pin: a new Clippy would turn unrelated pull requests red | agent's call |
| D13 | At most 100 Linux minutes for a pull request | none, 100 | 100: 20 pull requests a month | agent's call |
| D14 | Opening the repository gets a spec of its own | here, own spec | own spec: it concerns history, licence and published material | agent's call |
| D15 | Clippy for the macOS code runs in the macOS suite | there, not at all | there: a Linux runner cannot compile that code | agent's call |
| D16 | Unmaintained and unsound crates only warn | fail, warn, ignore | warn: often no fixed version exists | agent's call |
| D17 | The weekly Security run and Dependabot's version updates come on Saturday | Monday, Saturday | Monday | user: "jangan setiap senin tapi sabtu" |
| D18 | The Windows suite runs the tests of `tools/conpty-capture` | there, nowhere | there: ADR 0011 asks for the tests of each tool package | agent's call |
| D19 | A fork's pull request into the public repository always runs the Windows and macOS suites | always, never, by hand | always: GitHub hides the variable from it, and "CI Gate" would be green without them | agent's call |
| D20 | A pull request gets its answer within 10 minutes | 10 minutes, as long as it takes | as long as it takes, for the minutes | user: "ya karena sangat lama kalau lebih dari 10 menit" |
| D21 | How to get there | more test threads and parallel jobs by test program, larger runners, a runner of our own, one job that builds and others that only test | more threads and parallel jobs: larger runners cost money at once, a runner of our own is rejected above, and the built programs do not fit into 500 MB of artifacts for several pull requests | agent's call |
| D22 | Duplicated code is limited | none, 1%, 5% as in medicore | 1%: the code is at 0.49%, and 5% would let 17,000 more duplicated lines in | agent's call |
| D23 | Unused dependencies turn the check red | yes, no | yes: there is none today, and the check takes a second | agent's call |
| D24 | Complexity is limited to 25, and the 38 functions above it stay | reject only new ones, simplify the 38 first, no limit | reject only new ones: the 38 hold the turn loop and the key handling, and rewriting them is work of its own with a risk of its own | agent's call |
| D25 | The limit counts cognitive complexity by Clippy, not cyclomatic complexity as in medicore | Clippy, lizard | Clippy: lizard counts each arm of a `match` and each `?`, and finds 303 functions above 20 | agent's call |
| D26 | No check for `pub` items that nobody uses | with, without | without: the compiler finds unused private items already, and 1,232 items would have to change first | agent's call |
| D27 | The Windows and macOS suites are split into jobs | split, one job each | split: one job took 53 minutes on Windows and 38 on macOS. [The measurements](research/suites-in-parts.md) name each part | user: "ya" |
| D28 | macOS has two jobs, Windows four | two, four | two: with four, GitHub gave runners to all of them in one run of three | agent's call |
| D29 | While GitHub is short of macOS runners, a pull request from a branch of this repository runs Linux and Windows | Windows first, all three, neither | Windows first: a macOS job without a runner turns "CI Gate" red | user: "Windows dulu" |
| D30 | The Windows and macOS suites use as many test threads as the runner has processors | as many, 8, 16 as on Linux | as many: with 8 and with 16, tests failed that passed on `main` | agent's call |
| D31 | A push to `main` runs the tests | run, compile only | run: on the public repository the minutes are free, and two pull requests that are green by themselves are tested together nowhere else | user: "setuju" |
| D32 | A branch may lack newer commits of `main` when it is merged | may, must be up to date | may: otherwise each merge makes every other open pull request run again, for about 16 minutes | user: "setuju" |
| D33 | GitHub starts the daily macOS run that shows whether runners are short | GitHub, a person, nobody | GitHub: nobody has to remember it, and it stops when the suite runs on each push | user: "bisa tidak di jadwalkan nya dari github saja?" |

## Left to the builder

- How the caches are kept, as long as pull requests cannot write what `main` reads.
- The names of the jobs, except "CI Gate" and "Security Gate".
- The language and place of the classifier and gate scripts.
- Whether build steps shared by jobs become a composite action.
- The number of test threads on a runner, and how many jobs each suite has, as long as R25 and SC5 hold.

## Out of scope

- Opening the repository to the public. The direction so far is a new repository without the old history, under the MIT licence. The present repository stays private as the archive. The owner still has to confirm all of this. That spec also decides what happens to the Antigravity client secret and to the material taken from the reference.
- Fixing the failures that the first Windows and macOS runs show.
- The tests that are ignored by default, such as the pseudo-console lane on Windows and the live Provider tests.
- Building and publishing releases, which belongs to [F15](../2026-12-18-f15-distribution-and-support/spec.md).
- Rules for commit messages and pull request titles.

## Open questions

None.

## Links

- [ADR 0011](../../adr/0011-tools-clearances-records-and-raw-captures.md): the checks that the root crate and the tools must pass
- [Product parity](../2026-12-17-product-parity/spec.md): the release gates
- Research notes: [GitHub's limits](research/github-limits.md), [security tools](research/rust-security-tools.md), [test readiness](research/test-readiness.md), [speed and code quality](research/speed-and-code-quality.md), [the suites in parts](research/suites-in-parts.md)
- Published copy: none yet
