# Ledger: F14 Hosted capabilities

Requirements: [spec.md](spec.md). Rules: product-parity R8 and R14.

The ticket cell names the work ticket of each open row. Every other row of spec.md is `deferred` (held by ticket 03) or withdrawn and has no ledger row.

| Requirement | State | Proof or gap | Ticket |
|---|---|---|---|
| R32 | unmeasured | gap: nothing records what the reference exports to an OpenTelemetry collector, and Ryuzi exports no metrics, logs or traces. Ticket 02 builds the export, 04 what its events and spans say, and 05 its headers, certificates and retries | f14-hosted-capabilities/02 |
