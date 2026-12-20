---
id: f02-terminal-interaction/76
type: story
title: "Count Bash reads and searches in the grouped tool row"
status: ready-for-agent
blocked_by: [23, 24]
covers: [R79]
areas: [screen/grouped-tool-rows]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 76: Count Bash reads and searches in the grouped tool row

## Outcome

Demo path: Have a mock Provider request `cat sample.txt`. Compare the collapsed count and open the detailed transcript to inspect the Bash call.

## Why

The terminal currently puts every completed Bash call in the shell count. Ticket 43’s sample showed `Read 1 file` for this command. Spec: f02-terminal-interaction R79.

## Interfaces

Consumes (exists at this ticket's base):
- The tool rows (from 23) and detailed transcript (from 24).
- Existing Bash tool inputs, result handling and the terminal’s search grouping.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `grouped-bash-120x40.json` with the stock harness and a mock Provider in a synthetic Workspace. Run `cat sample.txt`, `grep needle sample.txt`, `ls` and `printf hello` separately. Include a read piped to a search, a read followed by an unrelated command, a failed read and consecutive Bash and native Read or Grep calls. Verify: inspect commands, results, active and collapsed rows, counts, order and Ctrl+O detail for each case.
- [ ] AC2 Classify the displayed command with `chunk-apeq4vjx.js` `isSearchOrReadCommand` and `U9i`. Use `Sor` for searches, `kor` for reads and `wor` for listings. Segments in `bor` alone supply no category. Verify: table-test each set and a nonmember. Test mixtures, skipped segments, invalid input and the initial command check (`H9i`, `O5t`).
- [ ] AC3 Follow `U9i` for redirection, a cat here-document, sort output and find actions. Verify: use string-only classifier tests for both sides of each guard, including `/dev/null` and an ordinary output file (`Sie`, `B9i`, `F9i` and `Bjn`). No command execution is needed for these branches.
- [ ] AC4 Count the recognised calls in the recorded groups. Use the recorded wording, order, failure treatment and group boundaries, including the mixed case. Retain the original command and result in detail. Verify: compare AC1 at AS2, including the `cat sample.txt` row, and check the mock Provider still sees the same tool names, inputs and results.
- [ ] AC5 Add the new proof and remaining gaps to R79. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use `terminal_tool_rows` and the terminal adapter’s group and collapse tests. Keep the existing `thinking-and-tool-blocks-120x40.json` and `bash-failures-120x40.json` controls. Derive the new expectations from AC1 independently of 43.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: screen/grouped-tool-rows.
Touches shared: the terminal adapter’s live and collapsed tool rows.
Out of scope: permission decisions, shell execution, tool definitions and Provider prose (F08, ADRs 0025 and 0079).

## Hints (may be stale)

Start in `apps/cli/src/adapters/input/tui/conversation/running.rs` at `record_run`, `expanded_result` and `ran`. Compare `chunk-d6s07s7y.js` at the `shell command` noun and the `isSearch` and `isRead` counters.

## Open questions

None.
