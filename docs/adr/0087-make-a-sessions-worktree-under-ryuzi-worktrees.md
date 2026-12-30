# 0087. Make a Session's worktree under .ryuzi/worktrees on branch worktree-<name>

- Status: accepted
- Date: 2026-12-21
- Decided by: the implementer of ticket f12-background-and-delegated-work/22, under the owner's delegation (the spec leaves the place to the builder)
- Kind: parity, with identity substitution.
- Deviates from reference: yes: the worktree folder, the lock reason, the base file and the configuration key carry Ryuzi's name; a resumed Session locks its worktree again; the cleanup of agents' old worktrees keeps more of them
- Spec: f12/R56; f12/R59
- Amends: none
- Amended by: none
- Superseded by: none

## Context

`-w, --worktree [name]` makes a git worktree for the Session and runs the Session in it. The [F12 spec](../specs/2026-12-18-f12-background-and-delegated-work/spec.md) leaves the folder of that worktree to the builder, under "Left to the builder". [ADR 0005](0005-project-settings-under-ryuzi-directory.md) moves project settings and contributions to `.ryuzi/` but does not cover worktrees.

The reference makes the worktree in `<repository>\.claude\worktrees\<folder>`, where the folder is the name with each `/` as `+`. The branch is `worktree-<folder>`. git locks the worktree with the reason `claude session <name> (pid N)`, which keeps the name as given. The reference also writes the base commit to `CLAUDE_BASE` in the worktree's git directory. When it turns on git's per-worktree configuration for a sparse checkout, it sets `claude.enabledWorktreeConfigExtension` in the repository's configuration. Tickets 23 to 26 of F12 remove, reopen and list these worktrees, so they need the same names.

## Decision

Ryuzi makes a Session's worktree with these names:

- The folder is `<repository>\.ryuzi\worktrees\<folder>`. The folder is the name with each `/` as `+`. The repository is the nearest folder at or above the working directory that holds `.git`.
- The branch is `worktree-<folder>`. It is made with `git worktree add --no-track -B`, so a branch with that name moves to the new base.
- The git lock reason is `ryuzi session <name> (pid N)`. `<name>` is the name as given or generated, and `N` is the Session's process ID. The lock remains after print mode exits, as in the reference.
- The base commit is written to `RYUZI_BASE` in the worktree's git directory. If Ryuzi enables git's per-worktree configuration for a sparse checkout, it records that with `ryuzi.enabledWorktreeConfigExtension = true` in the repository's configuration.

The reference's other behaviour does not change: the name check and its refusal text, the generated name's form (adjective-gerund-noun), the base ref, the `worktree` settings and the refusal outside a git repository. A generated name uses Ryuzi's word lists, not the reference's.

**Note 2026-12-21 (the worktree of a sub-agent, ticket f12-background-and-delegated-work/26).** An Agent call with `isolation` `worktree`, or `remote` in a git repository, runs its sub-agent in a worktree named `agent-<agentId>`, where `<agentId>` is the sub-agent's ID (`a` and 16 hexadecimal digits). It uses the folder and branch rules above, the same as `-w` and EnterWorktree: the folder is `<repository>\.ryuzi\worktrees\agent-<agentId>` and the branch is `worktree-agent-<agentId>`. The base commit is written to `RYUZI_BASE`, and the `worktree` settings apply. The recorded differences from a Session's worktree are these. The branch is always new (`-b`, as for EnterWorktree), never moved. While the sub-agent runs, git locks the worktree with the reason `ryuzi agent agent-<agentId> (pid N)`; the reference's is `claude agent agent-<agentId> (pid N)`. When the sub-agent ends, the worktree and its branch are removed if `git status` lists no file and the branch has no commit after the base commit. Otherwise both stay and the lock is released, unlike a `-w` lock, which remains after print mode exits. The worktree is the sub-agent's alone: no other part of the Session removes it, and the sub-agent removes nothing else. Evidence: [subagent-worktree-print.json](../../tests/fixtures/background/subagent-worktree-print.json), cases `fg-noop`, `fg-write`, `fg-settings`, `fg-lock`, `bg-noop`, `bg-write` and `remote-git`; the tests in `apps/cli/tests/print/subagent_worktree.rs`. The paths, branch and lock reason after the substitution of this record match, with the generated ID normalized.

**Note 2026-12-25 (a sub-agent of the shell and a fork, ticket f12-background-and-delegated-work/78).** The note above holds for the shell's sub-agents too, and there for a fork with `isolation`, whose messages end with a note on the two folders and the environment update of a move into a worktree. A sub-agent that an isolated one starts without `isolation` works in the same worktree. When nothing changed there, the launcher's end removes it unless such a sub-agent still works in it, where the reference leaves it locked. Evidence: [agent-shell-offer-120x40.json](../../tests/fixtures/background/agent-shell-offer-120x40.json), cases `worktree-clean`, `worktree-changed`, `worktree-remote`, `fork-worktree` and `nested-worktree`.

**Note 2026-12-26 (a resumed Session, ticket f12-background-and-delegated-work/81).** A Session that is resumed in a worktree it made locks the worktree again, with the reason above and its new process ID, unless another running process holds it. The reference leaves the lock of the ended process there. Such a lock holds nobody off: `-w` with that name, or `ryuzi rm` of a job that names the worktree, could take it from the Session that works in it. A worktree entered with `path` has no lock of its Session. ExitWorktree and the end of the shell therefore keep a worktree in which another running Session works, by the folder that Session's registration in the profile names. A print run has no registration, so a worktree that one entered with `path` is not protected. Evidence: [worktree-resume-print.json](../../tests/fixtures/background/worktree-resume-print.json), case `print-kept-twice`, for the reference; the tests in `apps/cli/tests/print/worktree_tools/sharing.rs` and `a_worktree_another_session_works_in_stays` in `apps/cli/tests/terminal_exit/worktree.rs` for Ryuzi.

**Note 2026-12-29 (the cleanup of old worktrees, ticket f12-background-and-delegated-work/100).** A Session that starts in a trusted repository removes the worktrees that Ryuzi made for agents there and that nobody uses any more, in the background and at most once a day. `worktree-cleanup.json` in Ryuzi's data folder holds the time of the last run for each repository. A worktree goes with its branch when all of this holds: it is under `.ryuzi/worktrees`; its name is exactly `agent-a` and 16 hexadecimal digits, or a workflow agent's; neither its folder, nor any file or folder in it, nor a file that git keeps about it (its HEAD, its index, its lock) changed within `cleanupPeriodDays`; it has no lock, or that of an ended process for that very agent; and git finds nothing in it that could be work. Any answer that is not clear keeps it, also a mere warning of `git status` and a file that git says nothing of.

The reference goes by the time of the worktree's folder alone, as recorded: the seeds had only that one set back. A change in a subfolder, a commit and a new lock do not touch that time, and the process ID in a lock says nothing on another machine that shares the folder. So Ryuzi looks at all of it. The reference takes more in these cases too, as recorded: a worktree on another branch or with a detached HEAD, whose branch it then leaves; one in an unfinished merge; one with an entry in the stash; one with another repository among its ignored files (Ryuzi also counts those of Mercurial, Jujutsu and Subversion, and a mounted volume); one whose base file is missing; one whose commit nothing else has; every one of an untrusted repository; and the files of a worktree that a process works in. Ryuzi keeps all of these, because the removal asks nobody and cannot be undone.

Three names are Ryuzi's own. `.ryuzi/worktrees/.removing-<name>` is the folder of a worktree while it is removed: it is moved there in one step, which Windows refuses while a process works in it, it is checked once more there, and its HEAD is detached before the branch goes. Then the ignored files go, the tracked ones and last the folder. Before anything goes, the debug log names the branch, its commit and the first ten names that git ignores there. The next run goes on with one that is left there, and moves it back when somebody changed it. The empty files `ryuzi-worktree-cleanup.lock` and `ryuzi-worktree-entering.lock` in the common git directory carry the system's file locks, for one cleanup at a time and between a cleanup and whoever enters or makes an agent's worktree. Entering one again, by an agent, `-w`, `--resume` or EnterWorktree, also makes its folder count as changed. One that a cleanup is looking at, or that a killed one left aside with nothing gone, goes back to its place for that; who enters another one waits at most 3 seconds. A sub-agent that a message resumes locks its worktree until that run is over. Evidence: [worktree-cleanup-print.json](../../tests/fixtures/background/worktree-cleanup-print.json); the tests in `apps/cli/tests/print/worktree_cleanup.rs` and `crates/ryuzi-engine/src/adapters/output/git/worktree/cleanup/tests.rs`.

## Options not chosen

- Keep the reference's `.claude\worktrees`. Ryuzi does not write to `.claude`, and ADR 0005 already moves the project folder.
- Use a folder outside the repository, such as the profile. The reference keeps a worktree inside the repository it belongs to, and the recordings compare paths and `git status` output in that layout.

## Consequences

Worktrees appear as `?? .ryuzi/worktrees/<folder>/` in the main checkout. Neither Ryuzi nor the reference adds an ignore entry. Tickets 23 to 26 use the folder, branch and lock reason above. Worktrees that the reference made under `.claude\worktrees` are outside this layout. The tests in `apps/cli/tests/print/worktree.rs` assert the folder, branch and lock reason from the recordings after this substitution.

## Evidence

- [worktree-print.json](../../tests/fixtures/background/worktree-print.json): `named` (folder, branch, lock and base file), `slash` (`feat/c12` gives `feat+c12`, and the lock keeps `feat/c12`), `unnamed`, `taken`, `nogit` and `backslash`.
- [worktree-settings-print.json](../../tests/fixtures/background/worktree-settings-print.json): `sparse` shows the configuration key, and `symlink` and the `baseref-*` cases show the settings.
- [bg-worktree-permission.json](../../tests/fixtures/background/bg-worktree-permission.json), `expected.launch.worktree`: the same folder, branch and lock in a background Session.
- `chunk-nxp9v23a.js`: the folder (`replaceAll("/","+")`), the branch (`worktree-`), the lock reason (`claude <kind> <name> (pid N)`), `CLAUDE_BASE` and `claude.enabledWorktreeConfigExtension`, by static reading.
