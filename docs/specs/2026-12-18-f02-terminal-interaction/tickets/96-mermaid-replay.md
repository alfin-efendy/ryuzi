---
id: f02-terminal-interaction/96
type: task
title: "Verify Mermaid replies with both diagram kinds active"
status: ready-for-agent
blocked_by: [92, 95]
covers: [R82, R83, R84, R85, R86]
areas: [screen/mermaid-replay]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 96: Verify Mermaid replies with both diagram kinds active

## Outcome

Demo path: Read both drawings around Between in `pair`. Submit `mixed`, then `verify` and inspect the Provider request.

## Why

The separate branches cannot prove ordering, refusal and preservation of the whole reply together. Spec: f02-terminal-interaction R82, R83, R84, R85, R86, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- `sequence(statements, available cells) → complete sequence rows or decline` (from 92)
- `flow(statements, available cells) → graph rows with returns and summaries or decline` (from 95)

Produces:
- The combined AS2 comparison and the remaining gaps for R82–R86.

## Acceptance criteria

- [ ] AC1 Replay the complete `matrix` in order in a new Session without a Mermaid control. Use `seed-full-*` and `seed-classic-*` for `flow`, `sequence`, `branch`, `exchange`, `unsupported`, `malformed`, `wide`, `fit`, `list`, `pair` and `ordinary`. Verify: compare section 1 at both sizes. Keep `default-full-*`, `default-classic-*` and `stock` as source evidence for the D28 difference. Compare `seed-reader-*` and `default-reader-*` separately for the entire matrix with Ryuzi’s identity and original source (`Vm/Ke`, section 2).
- [ ] AC2 Replay `more80` and `more120` in `more-full-*` and `more-classic-*` for `notes`, `twice`, `self`, `group`, `cycle`, `compact`, `edge`, `over`, `mixed` and `verify`. Verify: match visible cells for the complete runs. At 80 compare only visible suffixes of visual `exchange` and `pair` and of `more-classic-80/self` and `more-classic-80/cycle`.
- [ ] AC3 Prove independent replacement with both `Ie` and `Ge` active (sections 3–5, `Fe/xe`). Verify: check both drawings around Between in `pair` and the original capitalisation and tilde fence in `mixed` alongside the successful drawing and text control. Assert each adjacent main request includes the prior reply verbatim, delimiters included. Use `verify` to check `mixed`. Claim no follow-up after the last input.
- [ ] AC4 Check `Pt/mr` labels and plain drawing cells, including the actual space styles in `seed-classic-120/pair` and after the bullet in `flow`. Verify: compare `list` at column 2, `fit` switching to source at 80, `compact`, `edge` and `over` at both sizes. Use only the pre-prompt resize in section 1.
- [ ] AC5 Exercise the traced refusals with real parsers (`Ke/Fe/xe`, section 3). Verify: repeat 90’s unfinished input and the `malformed` case and the `Xe/je/qe` boundary triples with the table’s actual bodies. Check adjacent success, refusal and a later success with no error row. Keep these unit results separate from AS2 proof.
- [ ] AC6 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC7 Update R82–R86 with named tests. Close only behaviour proved at AS2 after review of the default difference. Keep unmeasured cases and residuals explicit with the next open ticket or the last contributor under product-parity/D48. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-replay. Prove the complete recorded conditions in the terminal adapter.
Touches shared: The reader from 89, the display path from 90 and the replays from both branches.
Out of scope: Streaming redraws, resizing a visible drawing and Windows Terminal certification. Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Most work extends `apps/cli/tests/terminal_theme.rs` and the reader from 89. Section 1 lists the clipped cases. Section 8 gives the closing checks.

## Open questions

None.
