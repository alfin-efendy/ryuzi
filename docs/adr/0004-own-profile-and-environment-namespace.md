# 0004. Keep Ryuzi's profile in ~/.ryuzi and its variables under RYUZI_

- Status: accepted
- Date: 2026-12-06
- Decided by: under owner delegation
- Kind: parity, with identity substitution.
- Deviates from reference: yes: Ryuzi keeps its profile in ~/.ryuzi and reads its variables under RYUZI_
- Spec: f09/R2; f12/R52
- Amends: none
- Amended by: 0024
- Superseded by: none

## Context

The [parity decision](0001-parity-contract.md) gives Ryuzi its own global data directory but does not name it or Ryuzi's environment variables. The comparator keeps global data in `~/.claude/` and global state in `~/.claude.json`. With `CLAUDE_CONFIG_DIR` set, both live in that directory: [`auth status`](../../tests/fixtures/access/auth-status-no-key.json) writes `.claude.json` there and leaves home empty. Its own variables use the `CLAUDE_CODE_` and `CLAUDE_` prefixes, for example `CLAUDE_CODE_SIMPLE` and `CLAUDE_CODE_SAFE_MODE` in root help. It also reads provider-owned and generic variables. With a local settings file, an interactive launch writes `**/.claude/settings.local.json` to the global git ignore file ([model origin display](../../tests/fixtures/terminal/model-origin-display.json)).

## Decision

- Global data directory `~/.ryuzi/` and global state file `~/.ryuzi.json`, mirroring `~/.claude/` and `~/.claude.json`. `RYUZI_CONFIG_DIR` relocates both, the way `CLAUDE_CONFIG_DIR` does.
- Product variables `CLAUDE_CODE_<X>` and `CLAUDE_<X>` become `RYUZI_<X>`. Ryuzi never reads `CLAUDE_*` variables.
- Provider-owned variables (`ANTHROPIC_*`, `OPENAI_*`, `AWS_*`, `GOOGLE_*` and similar) and generic ones (`DISABLE_TELEMETRY`, `DISABLE_AUTOUPDATER`, `NO_COLOR`, `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`) are unchanged.
- The comparator's global git ignore append is matched with the path `**/.ryuzi/settings.local.json`.
- Credential storage stays as [ADR 0002](0002-user-bound-credentials.md) says.

**Amended 2027-01-01 (names outside both prefixes).** A variable of the comparator that has neither prefix and names no product keeps its name, as the generic ones above do. The names known today are `INK_SCREEN_READER`, `FALLBACK_FOR_ALL_PRIMARY_MODELS` and `DISABLE_BRIEF_MODE_STOP_HOOK`. A name that holds `CLAUDE` in another place, such as `CLAUDECODE` or `ENABLE_CLAUDEAI_MCP_SERVERS`, is still decided with the entry that first needs it. Kind: parity.

## Options not chosen

None recorded.

## Consequences

- Static reading of the comparator found one name under both prefixes: `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR`. Only `CLAUDE_CODE_TMPDIR` becomes `RYUZI_TMPDIR`. `CLAUDE_TMPDIR` does not move the comparator's temporary root, and a counterpart for the shell tool's temporary directory is named with that tool ([ADR 0024](0024-map-only-claude-code-tmpdir-to-ryuzi-tmpdir.md), which corrects this consequence).
- A variable that names the comparator's instruction file has the file name substituted too: `CLAUDE_CODE_DISABLE_CLAUDE_MDS` becomes `RYUZI_DISABLE_AGENTS_MDS`, and `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD` becomes `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` ([ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md)).
- Product variables outside both prefixes, such as `CLAUDECODE`, which the comparator sets for its child processes, are not covered. Each is decided with the entry that first needs it. [ADR 0046](0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) (D44) decides `CLAUDECODE`: Ryuzi sets `RYUZI=1` wherever the comparator sets `CLAUDECODE=1`.
- `RYUZI_CONFIG_DIR` gives differential probes the isolated Ryuzi profile that the wave 1 report found missing.
- `auth status` reports Ryuzi's directory where the comparator reports its own. `ANTHROPIC_API_KEY` is provider-owned, so its name and source label stay.
- The comparator chooses git's `core.excludesfile`, else `$XDG_CONFIG_HOME/git/ignore`, else `~/.config/git/ignore` (static reading). What triggers the write was not isolated.
- Ryuzi never reads `~/.claude/` or `~/.claude.json` (ADR 0001). Root help's identity rows follow this decision ([ADR 0003](0003-substitute-identity-in-root-help.md)).

## Evidence

Source: D2 in the wave 1 and wave 2 reports.
