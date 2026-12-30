# Verification: F04 Provider access and models

The second agent's check of the draft (R10 of the docs-restructure-parity-audit spec), on 2026-12-18. The agent started with a fresh context. It read only this folder, the reference (the `modules/` folder of the reference build 2.1.337, searched and never run) and the code of the repository. No report of the first author existed.

## Method

- Every reference evidence quote of `spec.md` and `research/surface.md` (255 distinct quotes) was searched as fixed text in the chunk it names.
- Every proof of `ledger.md` was looked up: each `<file>::<function>` as a `fn` in that file, and each fixture path as a file of `tests/fixtures/`. All exist.
- The extraction method's searches were run again. The counts equal the root spec's: 124 and 121 options, 101 slash-command names, 237 setting-key members, and 1427 and 390 env-var names. The env-var names not in the surface list that match a filter word of spec D11 were compared with "Not reached"; each is named there.
- The slash-command descriptors of the family were read for `isEnabled:()=>!1` (product-parity/D46). None of the family's commands is disabled that way.
- `docs/adr` and the old plans folder under `docs/` were searched for a ruling that withdraws or defers the cloud platforms (`bedrock`, `vertex`, `foundry`, `mantle`, `cloud platform`, `AWS`, `Google Cloud`, `Azure`, `third-party provider`).
- The rows below were then read one by one against the reference and the code.

## Rows checked

26 requirement rows, D3, and the surface list's completeness.

| Row | Checked against | Result |
|---|---|---|
| R1 | `tests/fixtures/access/auth-status-no-key.json`, `auth-status-env-key.json`: `loggedIn`, `authMethod`, `apiProvider`, `apiKeySource` | matches |
| R2 | `apps/cli/tests/cli_auth.rs::auth_status_as_text` | matches |
| R4 | `chunk-7v9jayet.js`: the logout line | matches |
| R5 | `apps/cli/src/adapters/input/cli/hidden.rs`, `apps/cli/src/adapters/input/cli.rs` | mismatch 2 |
| R8 | `chunk-apeq4vjx.js` and `crates/ryuzi-engine/src/domain/command.rs`: the same `/status` description | matches |
| R9 | `apps/cli/src/adapters/input/tui/view.rs`: the environment-key question | matches |
| R10 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: `apiKeyHelper` only in help and the known-key list; `ANTHROPIC_AUTH_TOKEN` only in environment lists of git probes and the workspace | matches |
| R13 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no `ANTHROPIC_UNIX_SOCKET` | matches |
| R14 | `apps/cli/src/adapters/input/selection.rs`, `apps/cli/src/adapters/input/tui/conversation/submit.rs`: the refusal line | matches |
| R16 | `crates/ryuzi-engine/src/adapters/output/settings.rs`: the three keys known only; no `DISABLE_LOGIN_COMMAND` | matches |
| R17 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no cloud-platform variable read; `docs/adr`, the old plans folder under `docs/` | matches (D3 rewritten, mismatch 5) |
| R18 | `chunk-apeq4vjx.js`: `get isHidden(){return!r.CLAUDE_CODE_USE_BEDROCK}` | matches |
| R20 | `apps/cli/src/adapters/input/cli.rs`: an unknown option of print mode is `Invocation::Unsupported` | mismatch 2 |
| R24 | `chunk-apeq4vjx.js`: the `/model` descriptor | mismatch 1 |
| R26 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no `ANTHROPIC_DEFAULT_*_MODEL` | matches |
| R27 | `crates/ryuzi-engine/src/adapters/output/anthropic/client.rs`: reads `ANTHROPIC_SMALL_FAST_MODEL` | matches |
| R29 | `chunk-48dbct1s.js`: the ladder is off for either variable | matches |
| R30 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no unknown-Model warning, no `DISABLE_1M` | matches |
| R35 | `chunk-ht86dyvc.js`; `apps/cli/src/` and `crates/ryuzi-engine/src/`: no effort variable | mismatch 1 |
| R38 | `apps/cli/src/adapters/input/cli.rs`, `hidden.rs` | mismatch 2 |
| R39 | `chunk-apeq4vjx.js`; `crates/ryuzi-engine/src/domain/command.rs` lists `/fast` | mismatches 1 and 2 |
| R40 | `apps/cli/src/` and `crates/ryuzi-engine/src/`: no `ANTHROPIC_BETAS`; `--betas` read in print mode | matches |
| R41 | `crates/ryuzi-engine/src/domain/command.rs`: `usage` with aliases `cost` and `stats` | matches |
| R43 | `chunk-apeq4vjx.js` (each descriptor's `isHidden`), `chunk-w5hzhzjk.js`, ADR 0038 | mismatch 3 |
| R44 | ADR 0038 names `/advisor` | matches |
| R45 | ADR 0014: the login flows are Ryuzi's own | matches |
| R16 surface row `allowedProviders` | `chunk-w5hzhzjk.js` | mismatch 1 |
| Surface env-var rows | the F05 and F07 drafts on their branches | mismatch 4 |
| Current state | `apps/cli/src/adapters/input/cli.rs` | mismatch 2 |

## Mismatches and fixes

1. **Four quotes with the wrong quote mark.** The reference writes a backtick where the quotes of `--effort` (R35), `/fast` (R39), `/model` and `allowedProviders` have `'`. Fixed: each quote now ends before the template string, for example `new wi("--effort <level>"`, in `spec.md` and the surface rows.
2. **"Parses without an effect" is not what Ryuzi does.** Print mode returns `Invocation::Unsupported` for an option it does not handle (`apps/cli/src/adapters/input/cli.rs`), and the hidden options and `setup-token` end the same way. Ryuzi therefore refuses `--thinking`, `--max-thinking-tokens`, `--fast-mode`, `--enable-auth-status` and `setup-token` with `ryuzi: unsupported invocation`, as the spec's own Behaviour section says. Fixed: Current state and the gaps of R5, R20, R38 and R39.
3. **R43 withdrew two settings that no source withdraws.** ADR 0038 reports hidden built-ins that serve the vendor's hosted service, and names `/upgrade`, `/usage-credits` and `/rate-limit-options`. `/extra-usage`, `/pro-trial-expired`, `/low-priority` and `/limit-reset` are hidden built-ins of that kind (`isHidden:!0`). `autoContinueAtUsageLimit` and `switchModelsOnFlag` are settings, not commands, and act in the client of a user signed in to a Claude subscription. Fixed: R43 keeps the commands and `DISABLE_EXTRA_USAGE_COMMAND`; the two settings are the new `in` rows R54 and R55, with `unmeasured` ledger rows (decision D13).
4. **Two Bedrock variables of other families.** `CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK` is the stream watchdog (F05, streaming) and `ENABLE_PROMPT_CACHING_1H_BEDROCK` is prompt caching, which spec D11 already leaves to other families. Fixed: both rows removed from the surface list and named in "Not reached"; the env-var count is 169.
5. **D3's source.** D3 said the cloud platforms stay `in` and left the question to the owner. The orchestrator's ruling of 2026-12-18 keeps them `in` under product-parity/D1, D3 and D4. The search found no ruling that withdraws or defers them: ADR 0003 only quotes the reference's `--bare` help, and the compatibility register lists `/setup-bedrock` and `/setup-vertex` as hidden. Fixed: D3 cites that search and is decided by the orchestrator under the owner's delegation.
6. **`/access` was not placed.** The slash-command search returns `access` ("View the verification programs your account is in"), and the surface list did not say which family takes it. Fixed: D9, "Ownership in this family" and the completeness statement leave it to F14 with `/privacy-settings` and `/passes`.

No `in` row became `not-copied`, and no row moved to another family's spec.

## Boundary items

Items the family leaves to another family, or holds while another family's draft also lists them. The orchestrator settles these when it compares the fifteen surface lists.

| Item | Here | Other family | Note |
|---|---|---|---|
| `CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK` | left | F05 | stream watchdog; the F05 draft lists it |
| `ENABLE_PROMPT_CACHING_1H_BEDROCK` | left | F05 or F07 | prompt caching; both drafts list it |
| `/access`, `/privacy-settings`, `/passes` | left | F14 | account services of the vendor (D9) |
| `--thinking`, `--max-thinking-tokens`, `alwaysThinkingEnabled`, `MAX_THINKING_TOKENS`, `CLAUDE_CODE_DISABLE_THINKING`, `CLAUDE_CODE_DISABLE_ADAPTIVE_THINKING`, `CLAUDE_CODE_DISABLE_ULTRATHINK`, `DISABLE_INTERLEAVED_THINKING` | held (R38) | F05 draft also lists them | F05's scope names thinking display only; thinking mode is a request parameter of the Model (D7) |
| `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK`, `CLAUDE_CODE_NO_MODEL_FALLBACK` | held (R29) | F05 draft also lists them | the Model-access ladder (`chunk-48dbct1s.js`), not the overload fallback (D12) |
| the 13 root options of "Ownership in this family" | held | F01 | the run notes give F01 every root option, but the approved F01 spec takes only the options whose effect is the invocation and leaves the others to their families, as the root spec's F01 scope says |
| `gateway`, `xaa`, `CLAUDE_GATEWAY_*` | left | F14, F11 | D10 |
| sub-agent, workflow, classifier and auto-mode Model variables | left | F12, F08 | "Ownership in this family" |
| the control subtypes `set_model`, `claude_authenticate` and the others | left | F11 | completeness statement |
