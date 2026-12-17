# 0045. Write nothing to the home's git ignore file before a print-mode input error

- Status: accepted
- Date: 2026-12-09
- Decided by: under owner delegation, as an owner ruling
- Kind: deliberate difference for runs that end in an input error, consistent with [ADR 0020](0020-require-a-configured-model-in-print-mode.md). Parity, with [ADR 0004](0004-own-profile-and-environment-namespace.md)'s rule, for runs that proceed.
- Deviates from reference: yes: nothing is written before a print-mode input error
- Spec: f09/R14
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Source: D43 in the wave 8 report.

settings-and-policy characterization entry 34, [the git ignore write before input errors](../../tests/fixtures/settings/git-ignore-write-before-input-errors-print.json) (evidence `8c15e0cd-2980-4dd9-959f-9f8e2ba8a423`), records the comparator with a valid local settings file in a trusted workspace. It creates `{home}\.config\git\ignore` holding `**/.claude/settings.local.json` and LF, then reports the no-input error (stdin at end of file, or an empty prompt argument), the whitespace-only error or `When using --print, --output-format=stream-json requires --verbose`, and exits 1 with no request. The earlier `--input-format=stream-json` check and a parser error stop the run before the write. Without a local file, with an untrusted workspace or with an invalid local file, nothing is written. On a run that proceeds, [the local settings write](../../tests/fixtures/settings/local-settings-git-ignore-write.json) (`ce8cb7d1-d8fa-4bd6-84f3-d4d9f65166d3`) appends the rule for a valid local file that git does not track, in print mode and interactively. ADR 0004 matches that write with `**/.ryuzi/settings.local.json`.

## Decision

**Before an input error: deliberate difference.** Ryuzi writes nothing to the home's git ignore file, or anywhere else, before it reports the no-input error, the whitespace-only error or the stream-json `--verbose` requirement. The message, the stream and the exit status stay as measured.

**On a run that proceeds: parity.** Ryuzi writes `**/.ryuzi/settings.local.json` only where the comparator writes its rule on a run that goes on: under the same conditions (as measured: a valid local file in a trusted workspace, and no write when git tracks the file), with the same file choice (git's `core.excludesFile`, else `$XDG_CONFIG_HOME/git/ignore`, else `~/.config/git/ignore`; ADR 0004).

Rationale: an input error means the call never started. ADR 0020 already reports such errors first and sends nothing, and the same reasoning covers files: a malformed call should not change the user's home configuration as a side effect. The write exists to keep a local settings file out of commits in a session that uses it, and a run that ends in an input error uses nothing. On runs that proceed, the comparator's rule keeps that protection, so Ryuzi keeps it with its own file name.

## Options not chosen

None recorded.

## Consequences

- The print-result ticket checks that its input errors leave the home directory unchanged. The fixture's `homeWrite` true cases are this deliberate difference, not mismatches.
- The fixture places the comparator's write after the `--input-format` check and before the input checks. Ryuzi makes the write only after its input checks have passed, so on a run that proceeds it comes at the same point relative to the session and the first request.
- The register's git ignore row points here.

## Evidence

The fixtures and evidence ids this decision rests on are cited in Context, Decision and Consequences.
