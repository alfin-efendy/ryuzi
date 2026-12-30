# 0061. Open Provider access and Model selection from two commands

- Status: accepted
- Date: 2026-12-16 (date of the first commit)
- Decided by: the owner
- Kind: deliberate difference (agent's call)
- Deviates from reference: yes: /connect opens Provider access, /model selects across Providers, and `--yolo` is a second name of an option
- Spec: f04/R6; f04/R8; f04/R24; f04/R34; f04/R46; f04/R51; f04/R53
- Amends: none
- Amended by: none
- Superseded by: none

## Context

On 2026-12-16 the owner chose two commands for work that had spread across nine. `/connect` opens Provider access and `/models` opens Model selection. The comparator's `/login` and `/model` are true aliases for those panels. They keep their menu and help entries, as do `/logout`, `/effort` and `/status`.

## Decision

Under [ADR 0001](0001-parity-contract.md) we deliberately add two rows to discovery and help. In the local alphabetical group, `/connect` follows `/config` with “Connect a Provider and manage its accounts”. The row after `/model` is `/models` with “Choose a Model, its effort or a Combo”. The other commands keep their relative order, matching, completion and argument hints as in `slash-menu-120x40.json`, `slash-menu-80x24.json`, `argument-rows-and-hidden-commands-120x40.json`, `argument-hints-and-tie-order-120x40.json` and `filter-and-help.json`.

Both Provider commands use the overline, Login title, numbered rows, wrapping focus and cancellation of `login-menu-cancel-120x40.json`. Esc goes back one screen or leaves the list with “Login interrupted”. Each Provider shows its state, account kind and saved count where applicable. We identify an account by its label and never display a credential or address. `/login PROVIDER` opens the same row as choosing that Provider. Accounts offer use, default, add, rename, local removal and a connection check without inference. Without access, choose a sign-in method, subscription first and API key last. Skip a single choice and explain an unavailable method. Public access needs no sign-in.

A successful sign-in saves the account in the user's protected store, uses it immediately for this Session and opens the picker at that Provider. It becomes the Provider default only if there was none. The current usable Model stays in place until a choice changes it. [ADR 0036](0036-one-model-resolver-for-print-and-interactive-modes.md) still governs history transfers. Declining leaves the saved sign-in available without switching recipients.

Both Model commands use the Select model frame, numbered rows, focus on the checked Model, one effort line and the warm switch question in `model-picker-empty-120x40.json`, `model-picker-effort-120x40.json`, `model-picker-populated-120x40.json` and `model-switch-confirmation-keys-120x40.json`. We group connected catalogs under unnumbered Provider headings with the current account. Up and Down move focus, Left and Right adjust effort, digits choose, `/` starts filtering and `r` reloads catalogs. Esc leaves a filter before it closes the picker. `/model NAME` keeps the typed form and results in `model-command-result-rows-120x40.json`. An operand on `/models` gets one line of guidance.

Enter applies and saves a user default. `s` applies only to this Session. This rule covers the Model, adjusted effort, `/effort`, a saved account and a Combo (`model-picker-digit-choices-120x40.json`, `model-picker-session-only-effort-120x40.json`, `effort-command-120x40.json`). Account defaults go to the protected store. Model and effort go to user settings under `model` and `modelSettings`, respecting project and local precedence. Max effort stays Session-only. The comparator's Ultracode workflow in `effort-levels-and-ultracode-120x40.json` is unavailable in this build.

Combos are rows under Combos. “New combo…” opens a builder for a name and ordered members. Priority follows that order. Advanced offers weighted, round robin, reset aware, quota share and quota weighted. Review the recipients and billing before saving the definition to user `combos`. Use `e` to edit and `d` to request removal. Selecting a Combo requires an empty Session. Enter saves `combo::NAME` as the Model default.

[ADR 0035](0035-log-out-of-the-active-provider-only.md) keeps the Provider-specific logout line and the open Session despite the comparator's exit in `status-and-logout-interactive-120x40.json`. That recording and `status-config-and-cost-120x40.json` fix the `Settings  Status   Config   Usage   Stats` strip and `←/→ to switch · Esc to close`. Tab also moves between tabs. Status reports version, Session, folder, Provider and account, Model and effort or Combo, servers and diagnostics without sending a request or changing settings. Usage shows the existing snapshot. Config and Stats say “Not available in this build yet.” Quota and reset actions belong to `/usage` and `ryuzi usage`.

This supersedes the terminal workflow and corresponding command mappings in the Provider accounts specification. We remove `/setup`, `/account`, `/test`, `/combo` and all old `/models` operands. Removed names follow ordinary command lookup, including contributed commands. Scripts keep `ryuzi auth setup|login|accounts|use|rename|move|status|logout|models|test`, `ryuzi combo [list]|set|delete` and `ryuzi usage`. Ordering remains in `auth move`. The possibly billable inference checks remain in `auth models` with `--test MODEL` or `--test-all`. Account and method flags, `--model` including Combo selectors, print `--account`, `--effort`, `--fallback-model` and `setup-token` stay available.

The owner confirmed these decisions on 2026-12-16: the one rule for Enter and `s`, the new sign-in in use at once, the recorded frames for `/login` and `/model`, and the waiting Config and Stats tabs. `/setup` stays removed and gets no alias to `/connect`: typed, it meets the command menu like any other query, as `no-match-row-and-unled-filters-120x40.json` records for the comparator.

Bare `/logout` and `/logout PROVIDER` log out the account that is in use in this Session for that Provider. Since a sign-in through the panel puts its account in use for the Session, that is the account the user sees as connected. Its local credential is removed and the Provider's access in this Session goes; the Provider's other saved accounts stay saved, and none of them is put in use in its place. `/logout PROVIDER LABEL` still removes the named account.

**Corrections after review.** In a Provider's account list, the row `Environment key · VARIABLE` is a numbered row that can be focused. Enter puts the environment's key in use for this Session (it cannot be a saved default; the hint row reads `Enter to use this Session`), behind the same question about sending the history when a conversation is under way; `c` checks the connection; rename and remove do nothing on it. A Provider with only an environment key opens this list with that row and `Add account`. The variable's name is shown and never its value. A Provider's row in the Provider list states what this Session uses: the label and kind of the account in use here, else `Not in use here` with the saved count, and `Not signed in` only when nothing is saved and no environment key exists. `/status` shows `Saved account` when the store gives no label for the account in use; an account's internal ID is never drawn. The Combo rows of the Model picker are read again after a refusal: a Combo removed in another session gives `Combo no longer exists.`, and an edit of a Combo that another session changed is refused with `Combo changed in another session. Open it again.`; the comparison is made inside the locked change that writes.

**Amended 2026-12-17 (keep /model as the only name of the Model picker).** The two Model commands of 2026-12-16 are superseded (owner decision, 2026-12-17). `/model` alone opens the picker. Its menu row reads “Choose a Model, its effort or a Combo” and `/model NAME` keeps its typed form. Ryuzi removes `/models`, its menu and help row and its operand guidance. `/connect` and `/login` still open Provider access.

**Add `--yolo` (owner decision, 2026-12-17).** Ryuzi adds its own second name for `--dangerously-skip-permissions`. Both select the same permission mode. Root help lists `--yolo` immediately after it with “Same as --dangerously-skip-permissions.” The comparator has no such option (`tests/fixtures/cli/root-help.json`).

## Options not chosen

None recorded.

## Consequences

None recorded.

## Evidence

The Login recording stops before choosing a method. It does not measure sign-in completion, account management or the transition to Models. Provider grouping, catalog reload, filtering, Combo editing and the added rows are Ryuzi decisions. Saving Max through the Model picker was not measured.
