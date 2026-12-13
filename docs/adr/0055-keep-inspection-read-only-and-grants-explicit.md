# Keep inspection read-only and grants explicit

The owner confirmed the short-credential treatment, read-only inspection and skill permission policy on 2026-12-13. These decisions cover the P15, P17, P25 and P29 branch review. The notes about transport and display below document the limits of those entries.

## Session records and exports

[ADR 0054](0054-mask-known-credentials-in-new-session-records.md) applies to known values at least 16 bytes long wherever they appear. Shorter known values require a clear credential context, such as a credential field, a key assignment or an authorization header. A local endpoint may use a single letter or an ordinary word as its key. Replacing that letter throughout the journal would permanently change the history. Mask only matching spans. A standalone short value in prose may therefore survive. Resume uses the saved text and leaves older journals alone.

The owner also chose to preserve ordinary prose in exports. Match a web token at a token boundary, so that a dotted identifier such as `key_management_service.encryption_keys.rotation_policy` remains readable. Mask authorization headers and credential-shaped values. The words “bearer” and “basic” alone are insufficient evidence in prose. The command-argument and prompt-history rules have separate contracts.

The recipient check serves a separate purpose. For an environment key, derive the saved recipient from a random per-profile secret, Provider, endpoint, credential and Session ID. The journal cannot serve as a portable verifier or identify equal environment keys across Sessions. Use the existing transfer gate when a binding cannot be established, including after a profile reset or with an older environment binding. A fork needs its own binding. Saved accounts still use their account identity and revision.

## Memory, counting and compaction

[ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md) applies to the read-only viewer. Show actual launch sources in load order, with the user label in the selector and platform paths in the expanded tree. Support selection and scrolling. Omit the comparator's automatic memory switch, folder launcher and documentation link. No editing, folder opening or automatic memory service is offered.

The [measured display](../../fixtures/context/memory-and-context-120x40.json) supplies the 400k **reference** scale for Anthropic `claude-opus-5-5`. This is neither a negotiated Provider limit nor an automatic compaction trigger. Other Models show totals without a capacity estimate. Each nonempty category occupies at least one cell. The numeric share uses its measured or explicitly estimated token count. Free space subtracts the active categories from the reference scale. Ryuzi reserves no automatic compaction buffer. Show the available skill count on the same basis as reload. Omit bundled skill costs, inactive tool schemas and comparator-only system sections from the total.

In both views the shell shows `Reference window: 400k tokens` in place of the measured `Auto-compact window:  auto (400k tokens)` row. In `/context all` it also inserts a `Deferred tools` section ahead of `Memory files · /memory` when separately counted schemas are available. This makes each additional cost visible without charging it against current free space. The fixture proceeds directly to the file tree.

When a manual summary precedes the first prompt after a restart, append any repairs before the summary. Pending titles still wait for a prompt. Cancelled, stopped and rejected requests remain local commands. Only a complete, unambiguous summary can replace history. The owner chose to retain the introduction and closing prose after the repeat comparison. Drop the analysis before writing or resending the result. A summary request or its result never releases a pending transfer. The [compaction fixture](../../fixtures/context/compact-120x40.json) has four extra startup rows. The shell keeps the result immediately below the command. The Anthropic adapter keeps effort at request level when configured and omits the comparator's per-message `output_config` and auto-mode reminder.

## Permissions

Under [ADR 0053](0053-require-explicit-permission-for-anthropic-web-search.md), only explicit permission can release the isolated Anthropic query. The WebSearch dialog shows Esc to cancel. The fixture's Tab amendment is deferred with the interactive amendment control. The dialog advertises only available actions.

[ADR 0042](0042-fetch-without-the-hosted-domain-check.md) still omits a hosted WebFetch domain check. An approved destination can be local. Follow only same-origin redirects. The [comparison](../../.scratch/full-product/waves/p25-webfetch-differential.md) identified an unmeasured exception in the reference for some changes between a host and its `www.` variant. A changed host requires a fresh decision in Ryuzi. WebFetch remembers the optional `SSL_CERT_FILE` path at launch. When it first initializes TLS it reads the file and adds usable PEM certificates to the platform roots. Failure to load that optional file leaves normal trust in place. Test clocks and short deadlines belong to adapter tests.

Use the [measured domain rule syntax](../../fixtures/settings/webfetch-domain-wildcards-print.json), such as `WebFetch(domain:example.org)`. An unprefixed argument such as `WebFetch(example.org)` matches no host. The owner chose to match deny, ask and allow rules against both Unicode and Punycode on 2026-12-13. This extends automatic grants as well as restrictions. For example, `*cher.example` matches `bücher.example` even when the transport uses `xn--bcher-kva.example`. Existing rule precedence and label boundaries still apply.

## User contributions

[ADR 0004](0004-own-profile-and-environment-namespace.md) puts user skills under `~/.ryuzi/skills` and prompt commands under `~/.ryuzi/commands`. A configured `RYUZI_CONFIG_DIR` replaces `~/.ryuzi`. Earlier builds incorrectly scanned `~/skills` and `~/commands`. To keep using a contribution from one of those folders, copy the intended skill directory or command file into the corresponding profile folder and run `/reload-skills`. No automatic migration scans or moves files from unrelated home directories. If a Workspace includes the profile directory, count each shared root once under its user origin.

The [front matter fixture](../../fixtures/extensions/skill-front-matter-print.json) shows a temporary grant through `allowed-tools`. Ryuzi treats that declaration as metadata. Files supplied by a workspace, user or plugin cannot approve their own Actions. Existing policy still decides when to ask, permit or deny, including after reload and a transfer. An unreadable or malformed UTF-8 contribution remains ineligible. Never submit a prompt with silently substituted characters. The [extension names](0046-keep-the-comparators-extension-vocabulary-under-ryuzis-names.md) remain unchanged.
