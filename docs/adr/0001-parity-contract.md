# Measure parity by observable behavior

Ryuzi matches observable behavior while keeping its own executable, branding, and global data directory. It reads project instructions only from `AGENTS.md` and does not depend on another application's installation, sessions, or credentials.

## Consequences

- Compare against the pinned external baseline in Windows Terminal. Given the same input, terminal size, and model responses, compare rendered terminal cells, keyboard interactions, screen transitions, command results, stdout, stderr, and exit codes. Use Ryuzi's own name and assets when checking branded regions. Untested behavior and platforms remain unverified.
- Multi-provider authentication is the functional exception. `/login [provider]` adds provider access without changing a usable active model. Only an empty session with no active model may adopt an available provider default. If there is no usable selection and no eligible default, direct the user to `/model`; login never chooses a destination for existing history.
- `/model` retains the reference interaction pattern. Model IDs come from provider catalogs or user configuration, not a built-in list. Display each ID unchanged and send the selected ID unchanged to its provider on the next request. In the CLI, use `--model <provider-id>::<model-id>` to disambiguate; only the first `::` separates the provider. An ambiguous bare ID fails without dispatch.
- In a session with history, selecting a different provider or selecting from no usable model requires informed consent. Name the destination and explain that the next explicitly submitted user prompt will include history. Cancellation keeps the current selection (possibly none). Confirmation changes routing only: no helper, fallback or delegated request can send session content to that destination before the prompt.
