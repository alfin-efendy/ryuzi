# Keep protocol keys and shapes, and substitute only values that name the product

Accepted 2026-12-08 under owner delegation, as an owner ruling. Source: D34 in the [wave 7 report](../../.scratch/full-product/waves/w7.md#decisions). Kind: parity with identity substitution, by [ADR 0003](0003-substitute-identity-in-root-help.md)'s rule. Sending no header named after another product is a deliberate difference that follows [ADR 0017](0017-live-proof-against-a-local-ollama-server.md). It amends [ADR 0020](0020-require-a-configured-model-in-print-mode.md) for stream-json `system/init`.

Several fixtures leave Ryuzi's identity in protocol output as `identity.undecided`:

- [stream-json](../../fixtures/print/stream-json-two-deltas.json)'s `system/init`, evidence `727d90c9-94e7-4dd2-bbac-a2c9ab9fa941`. `apiKeySource` names the comparator's key variable, and `claude_code_version` holds its version. `analytics_disabled`, `product_feedback_disabled`, `served_by_anthropic`, `fast_mode_*`, `ultrathink_*`, `per_turn_effort_active` and `view_mode` are vendor feature state.
- [`mcp serve` over stdio](../../fixtures/protocols/mcp-serve-stdio.json), evidence `197d434b-4695-4aec-b541-a7f732f0e729`. `serverInfo` is `claude/tengu` 2.1.337, and `tools/list` offers 24 built-in tools with the comparator's metadata keys.
- [The MCP client lifecycle](../../fixtures/protocols/mcp-client-lifecycle-print.json) and [`--strict-mcp-config` with project servers](../../fixtures/protocols/mcp-strict-and-project-servers-print.json), evidence `a2299409-1af5-41ab-bfe9-f291291b1668`. A server inherits the comparator's environment plus 12 session names, and in print mode a project server starts in an untrusted workspace.
- [Custom header names](../../fixtures/settings/custom-header-names-print.json), evidence `1a28aa11-6819-498f-8f73-0a506a1f02e7`. `User-Agent`, `x-app` and `X-Claude-Code-Session-Id` carry the comparator's identity.
- [A provider-qualified model](../../fixtures/settings/provider-qualified-model-print.json). The comparator sends `anthropic::claude-opus-4-6` whole and keys `modelUsage` by that string.

**The rule.** Ryuzi keeps the comparator's JSON key names and message shapes unchanged, because they are protocol schema that programs parse. It substitutes only values that name the product, by ADR 0003's rule: versions, product names, and paths under [ADR 0004](0004-own-profile-and-environment-namespace.md).

- **stream-json `system/init`.** Every key stays, with its order and JSON type.
  - `claude_code_version` holds Ryuzi's version.
  - `apiKeySource` names the source Ryuzi used, and a provider-owned variable keeps its name (`ANTHROPIC_API_KEY`, ADR 0004).
  - A vendor feature key takes the value that describes Ryuzi. For a feature Ryuzi does not have, that is the comparator's own value with the feature off or unavailable, as ADR 0020 does for fast mode. Where the comparator has no such value, it is the type's zero value.
- **`mcp serve`.** `serverInfo` has the name `ryuzi` and Ryuzi's version, and the capabilities and protocol echo stay as measured. It serves the tools [ADR 0025](0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md) names, those Ryuzi implements, under the comparator's tool names and input keys. Their metadata keys stay, with Ryuzi's own values.
- **The environment of the MCP servers Ryuzi starts** uses ADR 0004's names. Session variables under `CLAUDE_CODE_` and `CLAUDE_` become `RYUZI_` names, such as `RYUZI_SESSION_ID` and `RYUZI_PROJECT_DIR`, and values that name the product are Ryuzi's. `CLAUDECODE`, outside both prefixes, is not set, because it would tell a child that another client runs it (ADR 0017). As with headers, a Ryuzi-named counterpart is added only when a Ryuzi feature needs one.
- **Project servers in untrusted print mode: parity.** In print mode a project server starts in an untrusted workspace as in a trusted one, and trust is neither asked nor recorded. `disabledMcpjsonServers` keeps it from starting, as measured.
- **Request headers.** Ryuzi sends the headers each Provider's API defines. For Anthropic those are `anthropic-version`, the `anthropic-beta` values for features Ryuzi actually uses, authentication and `content-type`. Ryuzi also sends `User-Agent: ryuzi/<version>`. It sends no header named after another product, such as `x-app` or `X-Claude-Code-Session-Id`, and adds a Ryuzi-named header only when a Ryuzi feature needs it. The custom-header rules of the fixture apply to the headers Ryuzi sends.
- **`modelUsage` for an `anthropic::<id>` Model** is keyed by the bare ID sent to the Provider, as the comparator keys it by the string it sends. `canonicalModel` is that ID (ADR 0020).

Rationale: programs written against the comparator parse these keys and shapes, so keeping them keeps those programs working. Values that name the product would misreport which program and version answered. A header or environment variable named after another product would present Ryuzi as that product to a Provider or a child process, which ADR 0017 rules out.

## Consequences

- ADR 0020 points here for `system/init`. P08's next cycle applies these values and lists each vendor feature key's value in its clearance.
- The rule covers the other protocol `identity.undecided` values when their entries are cleared, such as the MCP client's `clientInfo`, which then carries Ryuzi's name and version. Two items stay open, because a key or message named after the comparator and sent to a server is what ADR 0017 rules out: the `_meta` key `claudecode/toolUseId` and the `server/discover` probe. The MCP configuration file names (`.mcp.json` and the local settings file) are not decided here either.
- Ryuzi's Anthropic adapter already sends `User-Agent: ryuzi/<version>`, `anthropic-version`, `x-api-key`, `Content-Type` and `Accept`, and no product-named header (`src/adapters/output/anthropic.rs`).
- The register's stream-json, `mcp serve`, MCP client, project-server, custom-header and provider-qualified rows point here.
