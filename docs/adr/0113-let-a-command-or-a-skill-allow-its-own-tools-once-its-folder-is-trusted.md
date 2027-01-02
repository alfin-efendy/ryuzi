# 0113. Let a command or a skill allow its own tools once its folder is trusted

- Status: accepted
- Date: 2027-01-02
- Decided by: the owner
- Kind: parity in a trusted folder; deliberate difference in a folder that is not trusted
- Deviates from reference: yes: in a folder that is not trusted, print mode withholds what a project's command or skill allows itself
- Spec: f10/R35; f10/R45
- Amends: 0055 (its sentences on `allowed-tools` only)
- Amended by: none
- Superseded by: none

## Context

The front matter key `allowed-tools` of a command or a skill names the tools that may run without a question while it is active. [ADR 0055](0055-keep-inspection-read-only-and-grants-explicit.md) made the key metadata on 2026-12-13: a file could not approve its own Actions. The F10 spec of 2026-12-18 follows the reference and lets the key grant (R35, R45), and did not name that decision.

The reference build 2.1.358 grants the named tools in every folder, also in print mode in a folder that was never trusted. There it ignores the allow rules of the project's settings file with a notice. A command of the same project still allows itself `Bash` ([recorded runs](../../tests/fixtures/extensions/command-allowed-tools-and-model-print.json), cases `untrusted-allowed` and `untrusted-project-allow-rule`). [ADR 0052](0052-do-not-run-untrusted-hooks-or-project-servers-in-print-mode.md) says that print mode runs nothing that an untrusted folder's own files declare, and that the same rule covers what later tickets deliver.

## Decision

- **The grant.** `allowed-tools` lets the named tools run without a rule and without a question, as the reference does. The grant begins with the load of the command or skill and ends with its turn. A deny rule, an ask rule and `--disallowedTools` win over it.
- **Where it holds.** It holds for the user's own commands and skills, for bundled ones, and for those of a plugin that the user or managed settings enable or that `--plugin-dir` names. It holds for a project's commands and skills when the folder is trusted.
- **In a folder that is not trusted**, print mode withholds the grant of the project's commands and skills. The same goes for an added folder, and for a plugin that only the project or local settings enable. The command or skill runs, and its tool calls are judged as if the key were not there. One line on stderr says so, once for each file whose command or skill runs: `Ignoring {n} allowed-tools entries from {file}: ` and the remedy of ADR 0052. `{n}` counts the entries of the key, and the noun is `entry` for one.
- **A search.** `allowed-tools` never releases WebSearch. [ADR 0057](0057-send-web-search-to-a-named-search-service-for-every-model.md) asks for the consent of a person there, and a file is none.
- **The Model of such a file.** In a folder that is not trusted, a `model` of another Provider is not used, as [ADR 0006](0006-ignore-untrusted-routing-settings-in-print-mode.md) says for settings. Its notice names the key and the file.

## Options not chosen

- **Keep ADR 0055 as it was.** Commands and skills written for the reference would ask again and again, and fail in print mode.
- **Follow the reference in every folder.** A fresh clone could run any shell command as soon as the person types the name of one of its commands, before they agreed to anything.

## Consequences

- A command of a repository that the person trusts can run `Bash` without a question. Trust covers that, as it covers the repository's hooks.
- The rest of ADR 0055 stands, its rules on user contributions among them.
- The case `untrusted-allowed` of the fixture is this difference. The other cases of `allowed-tools` are contracts.

## Evidence

- `tests/fixtures/extensions/command-allowed-tools-and-model-print.json`, recorded from 2.1.358 on 2027-01-02.
- The owner's answers of 2027-01-02: first that the grant waits for the trust, then, with ADR 0055 named, that it holds after it.
