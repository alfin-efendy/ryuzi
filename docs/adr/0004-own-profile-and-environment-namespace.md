# Keep Ryuzi's profile in ~/.ryuzi and its variables under RYUZI_

Accepted 2026-12-06 under owner delegation. Source: D2 in the [wave 1](../../.scratch/full-product/waves/w1.md#decisions) and [wave 2](../../.scratch/full-product/waves/w2.md#decisions) reports. Kind: parity, with identity substitution.

The [parity decision](0001-parity-contract.md) gives Ryuzi its own global data directory but does not name it or Ryuzi's environment variables. The comparator keeps global data in `~/.claude/` and global state in `~/.claude.json`. With `CLAUDE_CONFIG_DIR` set, both live in that directory: [`auth status`](../../fixtures/access/auth-status-no-key.json) writes `.claude.json` there and leaves home empty. Its own variables use the `CLAUDE_CODE_` and `CLAUDE_` prefixes, for example `CLAUDE_CODE_SIMPLE` and `CLAUDE_CODE_SAFE_MODE` in root help. It also reads provider-owned and generic variables. With a local settings file, an interactive launch writes `**/.claude/settings.local.json` to the global git ignore file ([model origin display](../../fixtures/terminal/model-origin-display.json)).

- Global data directory `~/.ryuzi/` and global state file `~/.ryuzi.json`, mirroring `~/.claude/` and `~/.claude.json`. `RYUZI_CONFIG_DIR` relocates both, the way `CLAUDE_CONFIG_DIR` does.
- Product variables `CLAUDE_CODE_<X>` and `CLAUDE_<X>` become `RYUZI_<X>`. Ryuzi never reads `CLAUDE_*` variables.
- Provider-owned variables (`ANTHROPIC_*`, `OPENAI_*`, `AWS_*`, `GOOGLE_*` and similar) and generic ones (`DISABLE_TELEMETRY`, `DISABLE_AUTOUPDATER`, `NO_COLOR`, `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`) are unchanged.
- The comparator's global git ignore append is matched with the path `**/.ryuzi/settings.local.json`.
- Credential storage stays as [ADR 0002](0002-user-bound-credentials.md) says.

## Consequences

- Static reading of the comparator found one name under both prefixes: `CLAUDE_CODE_TMPDIR` and `CLAUDE_TMPDIR`, read in that order. Both become `RYUZI_TMPDIR`.
- Product variables outside both prefixes, such as `CLAUDECODE`, which the comparator sets for its child processes, are not covered. Each is decided with the entry that first needs it.
- `RYUZI_CONFIG_DIR` gives differential probes the isolated Ryuzi profile that the wave 1 report found missing.
- `auth status` reports Ryuzi's directory where the comparator reports its own. `ANTHROPIC_API_KEY` is provider-owned, so its name and source label stay.
- The comparator chooses git's `core.excludesfile`, else `$XDG_CONFIG_HOME/git/ignore`, else `~/.config/git/ignore` (static reading). What triggers the write was not isolated.
- Ryuzi never reads `~/.claude/` or `~/.claude.json` (ADR 0001). Root help's identity rows follow this decision ([ADR 0003](0003-substitute-identity-in-root-help.md)).
