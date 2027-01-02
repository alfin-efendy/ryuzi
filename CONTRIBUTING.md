# Contributing to Ryuzi

Use English for repository content and filenames.

Use project-owned fixtures and assets. Keep reference binaries, machine-specific paths, and raw captures out of version control. Preserve required third-party license notices.

## Building and testing

Use `make run -- --yolo -p hello` for simple arguments. `ARGS` comes first and supports shell quoting, as in `make run ARGS='-p "hello world"'`. Use it with appropriate escaping for `=`, `$` and `#`.
`make install` installs the release binary in Cargo's bin folder (keep it on PATH), also while Ryuzi runs: open Sessions keep the old version until you restart them. `make uninstall` removes it. On Windows, when Ryuzi still runs, it names the files to delete after you close it.

Run `./tools/test/test.ps1` on Windows or `./tools/test/test.sh` on Linux (extra arguments go to `cargo test`). Both set the environment a build needs; do not build from a plain shell on Windows.

- Windows: the script finds Visual Studio with `vswhere` and enters its developer shell — bindgen (btls-sys, through wreq) needs the MSVC header paths only that shell sets — and points CMake at `tools/cmake/no-asm-toolchain.cmake`. A fresh BoringSSL configure otherwise fails with CMake 4.x whether nasm is present (it rejects `CMAKE_MSVC_RUNTIME_LIBRARY` for the ASM_NASM language) or absent (`enable_language(ASM_NASM)` finds no compiler). LLVM (for libclang) and CMake must be installed.
- Linux: needs clang/libclang, CMake, Ninja or Make, Go, Perl, libssl-dev and binutils (`nm`/`objcopy`, for btls-sys's symbol prefixing; see the target-specific `wreq` features in `crates/ryuzi-engine/Cargo.toml`); the script picks up a user-local LLVM under `~/local/llvm18` when present.

The suite refuses a test root inside the home directory, at a drive root, or below a folder holding a workspace marker; the scripts default `RYUZI_TEST_ROOT`, `TEMP` and `TMP` outside the home directory. Set `RYUZI_TEST_ROOT` to override. The unit tests get a scratch home folder of the test process, so no unit test reads or writes the home or the profile of the person who runs them; a test that needs something there puts it there (`crates/ryuzi-engine/src/adapters/output/profile.rs`, `test_home`).

## Checks on a pull request

A pull request into `main` starts the workflow `.github/workflows/ci.yml`. Its result is one check, "CI Gate", which is green only when every job that had to run passed. A new push cancels the older run. Nothing repeats a failed test: a test that fails now and then is a defect to fix.

A pull request whose changed paths all lie under `docs/specs/` runs only the job Checks. The old path of a moved file counts too. A pull request may be merged when its branch lacks newer commits of `main`. A push to `main` therefore runs the same jobs as a code change on a branch of this repository, whatever it changed. Its jobs also save the build caches when they pass. Pull requests restore these and never write them. When this run is red, repair `main` or revert the merge before the next merge.

rustup installs the Rust version that `rust-toolchain.toml` names when you first run `cargo` in the repository. Run the same checks from the root of the repository, in a POSIX shell:

| Job | What it checks | Command |
|---|---|---|
| Checks | Formatting of the root | `cargo fmt --all --check` |
| Checks | Formatting of each package in `tools/` | `(for m in tools/*/Cargo.toml; do cargo fmt --check --manifest-path "$m" \|\| exit; done)` |
| Checks | Specs, ledgers and decisions | `make docs-check` |
| Lint | Clippy without warnings for the root | `cargo clippy --all-targets --locked -- -D warnings` |
| Lint | Clippy without warnings for each package in `tools/` | `(for m in tools/*/Cargo.toml; do cargo clippy --all-targets --locked --manifest-path "$m" -- -D warnings \|\| exit; done)` |
| Lint | The same for the root as it ships, without the engine's feature `testing`, with the limit on cognitive complexity | `cargo clippy --locked -- -D warnings -D clippy::cognitive_complexity` |
| Lint | The same for each package in `tools/` | `(for m in tools/*/Cargo.toml; do cargo clippy --locked --manifest-path "$m" -- -D warnings -D clippy::cognitive_complexity \|\| exit; done)` |
| Lint | Duplicated code | `jscpd` |
| Lint | Unused dependencies | `cargo-machete --with-metadata` |
| Lint | The tests of the scripts in `tools/ci/` | `node --test tools/ci/test/*.test.mjs` |
| Windows code | The same for the Windows code of the root | `cargo clippy --all-targets --locked --target x86_64-pc-windows-gnu -- -D warnings` |
| Windows code | The same for the Windows code of each package in `tools/` | `(for m in tools/*/Cargo.toml; do cargo clippy --all-targets --locked --target x86_64-pc-windows-gnu --manifest-path "$m" -- -D warnings \|\| exit; done)` |
| Windows code | The same for the Windows code of the root as it ships, with the limit on cognitive complexity | `cargo clippy --locked --target x86_64-pc-windows-gnu -- -D warnings -D clippy::cognitive_complexity` |
| Windows code | The same for the Windows code of each package in `tools/` | `(for m in tools/*/Cargo.toml; do cargo clippy --locked --target x86_64-pc-windows-gnu --manifest-path "$m" -- -D warnings -D clippy::cognitive_complexity \|\| exit; done)` |
| Linux suite | Every test of the root that is not ignored by default | `./tools/test/test.sh --no-fail-fast` |
| Linux suite | The tests of `clipboard-stand-in`, `docs-check`, `mcp-peer`, `mock-provider` and `spell-peer` | `cargo test --locked --no-fail-fast --manifest-path tools/<name>/Cargo.toml` for each |

The Linux suite runs as four jobs side by side, so that "CI Gate" answers sooner. Each job runs a part of the tests of the root, `stream-json`, `background`, `cli-root` or `rest`, and `rest` also runs the tests of the tools. [The Windows suite](#the-windows-and-macos-suites) is divided in the same way, and the macOS suite into two jobs of two parts each. To run one part on the system you work on (needs Node.js):

```bash
node tools/ci/suite.mjs <part>   # arguments after the part go to cargo test
```

`tools/ci/suite.mjs` says which programs each part runs. A new test program needs no entry there: `rest` runs what no other part names. A test must pass with other tests running beside it: the Linux suite runs 16 at once (`RUST_TEST_THREADS=16`), the other two as many as the runner has processors.

Clippy checks the code of the system that it builds for. The commands for the Windows code need `rustup target add x86_64-pc-windows-gnu` and a MinGW-w64 compiler with nasm; on Ubuntu these are the packages `gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix nasm`. `--all-targets` turns the engine's feature `testing` on, so only the command without it compiles what the shipped build alone has. CI adds `--keep-going`, so that one run names more faults, and checks the cli alone (`-p ryuzi --no-deps`) when a command for the root fails.

The tests of `mcp-peer` need `RYUZI_TEST_ROOT` to name an existing folder. `tools/conpty-capture` links on Windows only, so its tests run on neither Linux nor macOS.

The scripts in `tools/ci/` decide which jobs run and whether the gate is green. The comment at the top of `ci.yml` says what a new job needs.

### Copies, unused dependencies and complex functions

CI runs jscpd 5.4.4 and cargo-machete 0.10.1, which their releases on GitHub offer for each system. Run `jscpd` and `cargo-machete --with-metadata` from the root. A run of CI goes on after a finding of one of these checks or of Clippy, so that it names the faults of all three.

**Copies.** At most 1% of the lines of the Rust code under `apps/`, `crates/` and `tools/` may be copies of one another. `.jscpd.json` says what counts: a copy has at least 5 lines and 70 tokens, comments do not count, and `tests/` folders, `tests.rs` and `*_tests.rs` are left out. A test module inside a product file counts. Above 1% jscpd names both places of every copy, the older ones too, so look for those that your branch brought and move what they share into one place. A copy that is right as it is, for example two Providers' requests that only look alike today, is left out with `// jscpd:ignore-start` and `// jscpd:ignore-end` around each of its places, with the reason in a comment beside the first line.

**Unused dependencies.** `cargo-machete --with-metadata` reads each `Cargo.toml` below the root, those in `tools/` too, and checks what each package names under `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]` and their `[target.….]` forms. It takes the name that the code uses from `cargo metadata`, so a renamed dependency (`package = …`) and a library named differently from its crate are found. It looks for that name, as a path (`name::`) or in `use` or `extern crate`, in the Rust files of the package's targets (`src/`, `tests/`, `benches/` and `examples/`), all of them together: a normal dependency that only a test uses is not reported. It does not read `build.rs`, nor a file that `#[path]` takes in from outside those folders. It runs `cargo metadata` without `--locked`, which writes a `Cargo.lock` that is behind its `Cargo.toml` again, so CI first runs `cargo metadata --locked` for the root and each package under `tools/` and fails if one of them cannot. A name under `[workspace.dependencies]` that no member takes over, written `name.workspace = true` or `name = { workspace = true, … }`, fails the tests of the CI scripts, because cargo-machete does not see it.

Remove a dependency that it names. One that is used all the same, such as one that only `build.rs`, a macro's output or a file from outside the package names, is listed in its package's `Cargo.toml` with the reason beside it:

```toml
[package.metadata.cargo-machete]
# Only the code that the macro of `other-crate` writes names it.
ignored = ["name"]
```

The check also fails when cargo-machete logs `error when handling` for a manifest, or the metadata of a package, that it could not read.

**Cognitive complexity.** Clippy's `cognitive_complexity` may be at most 25 (`clippy.toml`) for a function of the product code, as counted for Linux and for the Windows target. Only the commands without `--all-targets` switch it on, so tests are not held to it. Split a function that is above it. A new mark is acceptable only when splitting would harm, for example one `match` with a short arm for each kind of thing, or steps in a fixed order that share much state, and the reviewer decides whether the reason is good enough:

```rust
#[expect(
    clippy::cognitive_complexity,
    reason = "why this function is as long as it is"
)]
```

Use `expect`, never `allow`: once the function is at 25 or less, Clippy says that the expectation is unfulfilled, and the mark goes. When code for one system makes the number differ, mark it with `cfg_attr` for the systems where the function is above 25. CI compiles code for macOS alone without the limit.

### The Windows and macOS suites

The repository variable `CI_ALL_SYSTEMS` says which of these two suites a pull request runs beside the Linux suite: `true` for both, `windows` or `macos` for that one, and neither with any other value. "CI Gate" needs each suite that runs. A fork's pull request runs both whenever it runs the Linux suite. To start them for a branch, use the Actions page (workflow CI, "Run workflow", then choose the branch and `systems`) or the GitHub CLI:

```bash
gh workflow run ci.yml --ref <branch> -f systems=windows   # or macos, or both
```

The run has only the chosen suites and "CI Gate". A macOS job that GitHub cancels after about 15 minutes, with "The job was not acquired by Runner", got no runner: start it again. Windows suite runs `./tools/test/test.ps1 --no-fail-fast` and the tests of `tools/conpty-capture`. macOS suite runs `./tools/test/test.sh --no-fail-fast` and `cargo clippy --all-targets --locked -- -D warnings`.

Until `CI_ALL_SYSTEMS` is `true`, GitHub also runs the macOS suite on `main` every day at 03:17 UTC or later.

Only the macOS suite compiles code for macOS alone (`cfg(target_os = "macos")`). A branch that changes such code needs a run with `systems=macos` when its pull request does not run that suite.

### The security checks

[The Security workflow](.github/workflows/security.yml) ends in the check "Security Gate".

The job Dependencies runs cargo-deny 0.22.3 with `deny.toml` over the root and each package under `tools/`. If the job could not download cargo-deny, the advisory database or the crate index, start it again. To run the same on your computer:

```bash
for m in Cargo.toml tools/*/Cargo.toml; do cargo deny --manifest-path "$m" --locked --config deny.toml check -W unmaintained -W unsound -D index-failure; done
```

The job Workflows runs actionlint 1.7.12 and zizmor 1.34.0 over every workflow file, and zizmor also over every `action.yml`. To run the same, with shellcheck installed (without it actionlint skips the shell of each `run:` without a word):

```bash
actionlint -pyflakes=
zizmor --no-config --strict-collection --persona=auditor $(git ls-files '.github/workflows/*.yml' '.github/workflows/*.yaml' ':(glob)**/action.yml' ':(glob)**/action.yaml')
```

A `WARN` or `ERROR` line of zizmor counts as a failure. zizmor asks GitHub only with a token of yours in `GH_TOKEN`; without one it leaves out impostor-commit, known-vulnerable-actions, ref-confusion, ref-version-mismatch and stale-action-refs, and says so in a `WARN` line. If the job says that a call to GitHub failed, start it again.

Repair a finding. One that cannot be repaired is accepted at its line with the reason: for zizmor with `# zizmor: ignore[<rule>]`, for shellcheck with `# shellcheck disable=SC<number> # <reason>` in the `run:` above the line. Any other finding of actionlint cannot be accepted, because `.github/actionlint.yaml` may hold only the runner labels, so write the line in another way.

The job CodeQL analyses the Rust code and the workflows on each pull request, every Saturday and in a run by hand. It takes 10 to 17 minutes, which makes it the slowest job of this workflow. In a private repository the job is skipped, because GitHub offers CodeQL to public ones only. A finding does not turn the job red, and "Security Gate" stays green too: look for it on the pull request and on the Security page.

The job Secrets runs Gitleaks 8.30.1 over the tree and over the commits that a pull request adds. The log names the file, the line and the rule of a finding, never the value. It does not read commit messages, and it skips archives, some other binary files and the paths that the default rules of Gitleaks leave out, such as `node_modules/` and `.gitleaks.toml` itself. To see the same on your computer (it reads ignored folders such as `target/` too, so use a fresh clone if they are full):

```bash
gitleaks dir --config .gitleaks.toml --ignore-gitleaks-allow --redact \
  --report-format template --report-template tools/ci/gitleaks.tmpl --report-path - .
```

- A real secret: revoke it, then rewrite the branch. Removing it in a later commit is not enough.
- A made-up value: add it to `.gitleaks.toml` under its rule, with the reason. A `gitleaks:allow` comment has no effect, and a `.gitleaksignore` file turns the check red.
- A test that needs a value of a forbidden form builds it from two parts.

## Where things live

The module comments under `apps/cli/src/` and `crates/ryuzi-engine/src/` give the boundaries. [ADR 0057](docs/adr/0057-send-web-search-to-a-named-search-service-for-every-model.md) shows how they work for web search.

- `crates/ryuzi-engine/src/domain/` holds decisions and the data they use. Keep terminal, network and file I/O out.
- `crates/ryuzi-engine/src/application/` orders the work and defines the ports it needs. Leave the concrete I/O to adapters.
- `apps/cli/src/adapters/` and `crates/ryuzi-engine/src/adapters/` connects the application to the outside world. Keep policy decisions in the domain.
- `apps/cli/src/adapters/input/` turns commands and keystrokes into requests and presents replies. Leave Provider I/O to output adapters.
- `crates/ryuzi-engine/src/adapters/output/` talks to Providers, files and other processes. Keep screen drawing out.

Follow an existing example when adding something.

- For a subcommand, parse it in `apps/cli/src/adapters/input/cli.rs`, dispatch it in `apps/cli/src/main.rs` and follow `apps/cli/src/adapters/input/cli/doctor.rs` for the command itself.
- For a tool, add its entry in `crates/ryuzi-engine/src/application/tools/specs.rs` and follow `crates/ryuzi-engine/src/application/tools/web_search.rs` for its arguments and result.
- For a Provider, put the adapter in `crates/ryuzi-engine/src/adapters/output/`. Implement the port defined in `crates/ryuzi-engine/src/application/chat.rs`, as the test Provider in `crates/ryuzi-engine/src/adapters/output/recording.rs` does. Wire the new Provider into `apps/cli/src/main.rs`. A Provider's wire identity is changed in that Provider's `identity.rs`, and the golden tests and the guard test `wire_identity_stays_home` say when a request changed.
- For a client, choose its `Entrypoint` in `crates/ryuzi-engine/src/domain/session.rs`, open its Session with `open` in `crates/ryuzi-engine/src/application/assembly.rs`, declare its answers with `crates/ryuzi-engine/src/application/client.rs` and word the notices it returns in the client. Pass a `Submission` to the Session's `turns` handle in `crates/ryuzi-engine/src/application/driver.rs`, as print mode does in `apps/cli/src/adapters/input/print.rs`.
- For a shell screen, follow `apps/cli/src/adapters/input/tui/help.rs`. Write each new sentence a person sees in full in the file that draws the screen. Never assemble it from fragments across files.
- Put unit tests beside the code and tests that run the program in `apps/cli/tests/`, as in `apps/cli/tests/cli_doctor.rs`. The recordings of the comparator's behavior live in `tests/fixtures/`.

`docs/adr/` records decisions and `docs/specs/` holds the specs, their ledgers and their tickets. `tools/` holds the test programs and build helpers, including the scripts in `tools/test/`.

[ADR 0063](docs/adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md) moves the terminal program and engine into separate crates. Update this section with that move.
