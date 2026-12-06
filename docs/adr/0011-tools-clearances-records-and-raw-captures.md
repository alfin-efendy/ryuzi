# Check the dev tools, name clearances per entry, correct stale records and redact raw captures

Accepted 2026-12-06 under owner delegation. Source: D9 in the [wave 1](../../.scratch/full-product/waves/w1.md#decisions) and [wave 2](../../.scratch/full-product/waves/w2.md#decisions) reports. Kind: process decision. It changes no product behavior, so it is neither parity nor a deliberate difference.

The waves committed `tools/conpty-capture` and `tools/mock-provider` as packages outside the root crate, whose checks do not cover them. P01 named its clearance files `P01-<slug>.json`, while the tracker said `<ID>.json`. The consolidations rewrote README and register prose; the rebuilt F04 block overstates the file-watch probe as removed "at most 1500 ms" after start. Tickets C05–C15 still said `Blocked by: [D0 approval]`. The `ae4adde` git note cites a raw capture, `cc1a687e`, that was not retained. Raw captures outside the repository hold the Windows account name, the host name or real-profile content, and wave 2 redacted 38 wave-1 directories without a plan.

- The `tools/` packages stay as dev-only packages. Each must pass `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and its tests.
- A ticket's first clearance is `<ID>.json`; later ones are `<ID>-<slug>.json`.
- The README and register prose is accepted. The F04 file-watch row says "about 1.5 s (static reading)".
- The stale `Blocked by` lines are updated.
- [P01](../../.scratch/full-product/issues/16-query-the-native-cli.md) records that `cc1a687e` was not retained and that `--version` is covered by `daa662b4`, `7d8ed2fb` and `0d2df03b`.
- Raw captures stay outside the repository. Uncited directories holding real-profile content are deleted. Every other capture has the account name and host name replaced by `<user>` and `<host>` in file contents, and by `user` and `host` in file and directory names, where Windows does not allow `<` and `>`. The change is recorded in a `REDACTIONS.md` inside the directory. Search terms naming real-profile files, plugins or memory are removed from driver scripts. This ratifies wave 2's earlier redactions.

## Consequences

- The tools' checks run alongside the root crate's; a failure blocks integration. The tools are never shipped.
- The [tracker conventions](../agents/issue-tracker.md) name clearances this way. The existing P01 files already follow it.
- A redaction of an earlier wave's captures needs a plan that names those directories, and each change is recorded inside the directory. Binary files that cannot be edited safely are listed rather than changed.
- Directories that a running wave is still writing are redacted by that wave.
