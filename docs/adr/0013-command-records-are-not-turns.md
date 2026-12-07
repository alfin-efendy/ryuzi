# Keep /login and /model out of Conversation History

Accepted 2026-12-06 under owner delegation. Source: D11 in the [wave 2](../../.scratch/full-product/waves/w2.md#decisions) report. Kind: deliberate difference.

The comparator stores `/login` and `/model`, with their results, as user-role session records ([cancelled /login](../../fixtures/access/login-menu-cancel-120x40.json)). In a populated session, the next prompt's request carried both `/model` records, the cancelled one included ([model picker, populated](../../fixtures/selection/model-picker-populated-120x40.json)).

`/login` and `/model` appear in the transcript as the comparator shows them. They are stored in the session journal as non-turn events and never included in Provider requests.

Rationale: the [glossary](../../GLOSSARY.md) says signing in and choosing a Model are not conversation turns. The [parity decision](0001-parity-contract.md) keeps login and selection from sending Session content, and the [multi-provider scenario](../../.scratch/multi-provider-chat/spec.md) requires slash commands to be absent from the conversation payload.

## Consequences

- The transcript rows match the comparator after identity substitution, and a resumed Session shows them again.
- A request after `/model` differs from the comparator's by the absence of those records.
- The system message that names a newly selected model, and records of other commands such as `/clear`, are decided with their own entries. Extended so far by [ADR 0026](0026-read-agents-md-where-the-comparator-reads-claude-md.md) for `/memory`, `/context` and `/compact` and by [ADR 0027](0027-record-fork-ancestry-as-the-comparator-does.md) for `/clear` and `/export`: their records are command records under this decision. The compaction summary is content, not a command record.
