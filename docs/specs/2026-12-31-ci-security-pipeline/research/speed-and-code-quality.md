# speed-and-code-quality: what makes the Linux suite slow, and what would checks for copies, unused dependencies and complexity find?

Measured on 2026-12-31, on the branch that carries this spec.

## Answer
- The Linux suite needs 35 minutes on a GitHub runner, because one program after the other runs with two test threads and several of them mostly wait.
- More threads help where a program waits, and parallel jobs help where it computes. Both together bring each job below 10 minutes.
- Copies are at 0.49% outside the test files, and no dependency is unused. 38 functions of the product code have a cognitive complexity above 25.

## The first run on GitHub
Run 52906615734 of pull request 230, runner `ubuntu-26.04` with 2 processors, no cache:

| Step | Seconds |
|---|---|
| Checkout, packages, Rust | 41 |
| Compile the root's tests | 263 |
| `stream_json` | 795 |
| The cli's unit tests | 238 |
| `print` | 226 |
| The engine's unit tests | 173 |
| `cli_root` | 172 |
| `tool_loop` | 144 |
| All other programs | about 40 |
| Tests of the five tools | 6 |

Classify and "CI Gate" took 9 and 10 seconds.

## Test threads
Seconds for each program in an Ubuntu 26.04 container on the team's server, 2 processors and 8 GB. All tests passed in each of these runs.

| Program | 2 threads | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|
| `stream_json` | 798 | | 250 | 189 | 191 |
| The cli's unit tests | 351 | 281 | 265 | 247 | |
| `print` | 283 | 155 | 98 | 100 | |
| `cli_root` | 266 | 284 | 278 | 266 | |
| `tool_loop` | 211 | 197 | 200 | 198 | |
| The engine's unit tests | 164 | 91 | 60 | 49 | |

`cli_root` builds copies of the program, so more threads do not help it. Building the engine alone (`-p ryuzi-engine --lib`) after the whole workspace took 94 to 102 seconds more. The likely reason is that the engine then gets other features.

The whole lane took 2,231 seconds with 2 threads. With 16 threads it took 1,189, 1,192 and 1,219 seconds. The second of these three runs was green. In each of the other two, one test failed, and it was a different one: `two_sub_agents_that_answer_each_other_go_on_until_one_is_stopped` and `the_webfetch_prompt_offers_no_amend`. Both look like faults of the test that show more often when many tests run at once.

## Compiling
Seconds in the same container:

| What | Seconds |
|---|---|
| Everything, nothing built before | 422 |
| Everything, dependencies built | 204 |
| The engine's unit tests, dependencies built | 112 |
| The cli's unit tests, dependencies built | 106 |
| All test programs of the cli, dependencies built | 90 |
| `stream_json`, dependencies built | 69 |

GitHub's runner compiles faster: 263 seconds against 422.

## Copies
jscpd 5.4.4, Rust, at least 5 lines and 70 tokens, mode `weak`. The first row leaves out `tests/` folders, `tests.rs` and `*_tests.rs`. Test modules inside a product file count in both.

| What | Files | Lines | Copies | Share |
|---|---|---|---|---|
| Without test files | 503 | 374,350 | 170 | 0.49% |
| With all tests | 897 | 749,000 | 1,179 | 1.64% |

- It takes about 1.3 seconds. With `--threshold` it exits 1 above the limit.
- jscpd 4 leaves out files above 1,000 lines without a word and then reports 0.23%.
- medicore allows 5% with the same settings.

## Unused dependencies
- cargo-machete 0.10.1 finds none in the root and the six packages under `tools/`, in under a second. With an unused `itoa` in `apps/cli` or in `tools/docs-check` it names it and exits 1.
- It exits 0 with the message "error when handling" when it cannot read a manifest.

## Complexity
- Clippy's `cognitive_complexity` with its default limit of 25 names 37 functions of the root workspace without the tests. They are the same ones on Linux and for the Windows target. With the tests there are 55 on Linux and on macOS, and 80 over all three systems.
- `tools/conpty-capture` has one, and the other five packages have none.
- Of the 37, 12 are above 50 and 2 above 100. The highest are the turn loop with 158 and the terminal's key handling with 120.
- lizard counts cyclomatic complexity, as medicore's linter does for Go, with a limit of 20 there. It finds 303 of 15,430 functions above 20 and the highest at 266. It counts each arm of a `match` and each `?`.
- 1,232 items are `pub` without being reachable from outside their crate (`unreachable_pub`).

## Not found
- How long the jobs take on GitHub with the caches in place. The first pull request after the merge shows it.
- Whether the Windows and macOS suites can come below 10 minutes.
