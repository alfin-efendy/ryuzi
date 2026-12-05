# Working on Ryuzi

## Making changes

- **Clarify the behavior.** Check the relevant code and decisions first. State assumptions that affect the result. If two interpretations lead to different behavior, explain the trade-off and ask before implementing either.
- **Choose the simplest design that fits.** Solve the current use case. Keep terminal rendering and provider I/O in adapters; add a port or configuration option only when the requested behavior needs it.
- **Keep the diff focused.** Follow the surrounding style. Remove imports or code made unused by your change. Report unrelated cleanup separately.
- **Define a check before editing.** For a bug, reproduce the failure and rerun the check after the fix. For a refactor, verify the same behavior before and after. For multi-step work, pair each step with a check and report anything left unverified.

For repository language and fixture conventions, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Agent skills

### Issue tracker

Track specs and tickets in local Markdown. See [issue tracker conventions](docs/agents/issue-tracker.md).

### Triage labels

For ticket status values, see [triage labels](docs/agents/triage-labels.md).

### Domain docs

For the project glossary and architecture decisions, see [domain documentation](docs/agents/domain.md).
