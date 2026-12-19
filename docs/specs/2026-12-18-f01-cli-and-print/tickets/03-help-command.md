---
id: f01-cli-and-print/03
type: story
title: "The root treats help as a prompt"
status: ready-for-agent
blocked_by: []
covers: [R3]
areas: [cli/help-command]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The root treats help as a prompt

## Outcome

A script that pipes `ryuzi help nosuchcommand` to a reader gets the reply to the prompt `help`. Demo path: run it with a mock reply of `ok` and compare it with `ryuzi help` (R3).

## Why

The parser library adds `help [command]` only to a command with children and no action (D13). The root has an action. Ryuzi currently rejects multiple prompt operands in `apps/cli/src/adapters/input/cli.rs`.

## Interfaces

Consumes the existing root parser and print Session. The family of each command owns its `<command> --help` text. This ticket produces no interface for another ticket.

## Acceptance criteria

- [ ] AC1 Record first. In tests/fixtures/cli/help-command.json record `help`, `help help`, `help nosuchcommand` and the known-command control `help mcp`. Pipe stdout, supply immediate EOF and use the same successful mock reply for each. Record argv, the prompt in the request, request count, stdout and stderr bytes and exit status. Verify: check the four cases and the build pin in that file.
- [ ] AC2 Run those arguments through `apps/cli/tests/cli_root.rs`. For each prompt case compare the request and both streams with AC1. Expect just `help` as the prompt, the reply on stdout, empty stderr and exit 0 on success. If a case instead exits locally, compare its exact streams and status and assert zero requests. If the recording shows root help, use the renderer with ADR 0003 and ADR 0060 substitutions. If it selects a named command, delegate to that command’s `--help` path. Implement only the route each recording shows. Verify: run `./tools/test/test.ps1 --test cli_root`.
- [ ] AC3 Compare `ryuzi --help` and `ryuzi -h` with the existing root fixtures. Keep the command list unchanged. Verify: run `./tools/test/test.ps1 --test cli_root` for AC2 and AC3.
- [ ] AC4 In `../ledger.md` mark R3 `delivered` with the fixture and test as proof and no gap. Verify: run `make docs-index` and `make docs-check`.

## Test seam

This ticket records the comparator. Use AS1 and the stock `TASK-HEADER.md` harness for Claude Code 2.1.337 with a fresh profile, dummy key, loopback mock Provider and no sign-in. Use the format of `tests/fixtures/cli/root-help.json`. Keep raw captures outside the repository. Report the case file, command and build pin.

## Scope

Owns the root operand `help` and its optional second word.
Out of scope: unrelated multi-operand invocations and command-specific help.

## Hints (may be stale)

In chunk-ht86dyvc.js:19 `new ekt("help").argument("[command]")` needs `!this.#a`. Line 24 registers `.argument("[prompt]"` and `P.action(async(w,k)=>`. Line 17 defaults `this.#l=s?s.#l:!0`. Line 20 maps only registered arguments with `let E=e[v]` and calls `w(...M,this.#t,this)`. The library fallback for an unknown help target, `(k??this).#u(!k&&Boolean(_[1]))`, would write parent help to stderr and exit 1. The root skips that branch. The single-word suggestion check in chunk-8wnzpmd9.js:20 calls `ap(o,g)` on the first word. In chunk-w5hzhzjk.js:11 `maxEditDistance:s=1` rules out the commands in `tests/fixtures/cli/root-help.json`.

## Open questions

None.
