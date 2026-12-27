//! `/batch <instruction>`, a bundled prompt command only the user starts
//! (fixtures/background/batch-command-print.json, batch-command-120x40.json; chunk-q28p4etq.js,
//! `name:"batch"`, with `userInvocable` true and `disableModelInvocation` true). Its name, its
//! argument and the facts of what it asks for are the comparator's; every sentence is Ryuzi's own
//! (ADR 0025, ADR 0079).

/// The command's name.
pub const NAME: &str = "batch";

/// What the menu and /help say of it (fixtures/background/batch-command-120x40.json).
pub const DESCRIPTION: &str = "Plan a large change; background agents each open a PR";

/// What a filter of the menu searches, by the words the recorded filters list /batch for
/// (fixtures/discovery/filter-tie-order-classic-120x40.json); no person reads it.
pub const SEARCHED: &str = "Research and plan a large change, then execute it in parallel across \
isolated worktree agents that each open a PR";

/// The fewest and the most units the change is split into (chunk-q28p4etq.js, `Ht` and `Wt`).
pub const FEWEST: usize = 5;
pub const MOST: usize = 30;

/// What a prompt `/batch` with no instruction asks for: the instruction, with examples of the
/// kinds the comparator gives (a framework migration, a library replaced by native code, type
/// annotations added everywhere).
pub const USAGE: &str = "/batch was started without an instruction. Ask the user which large \
change to carry out across the codebase, given after the command, for example:\n  /batch move \
every component from React to Vue\n  /batch swap the lodash helpers for built-in JavaScript\n  \
/batch annotate the types of every untyped function parameter";

/// What `/batch` sends where no worktree can be made: the working directory is in no git
/// repository, and Ryuzi has no WorktreeCreate hook to make one otherwise.
pub const NO_WORKTREES: &str =
    "/batch cannot run here: it gives every agent a git worktree of its \
own, and none can be made in this folder, which is not in a git repository. Tell the user to run \
/batch again from inside a git repository.";

/// The prompt `/batch <instruction>` sends from a git repository: research and plan first, in
/// plan mode, then one background agent in a worktree of its own for each of 5 to 30
/// independent units, each opening a pull request, then a table of their progress.
pub fn prompt(instruction: &str) -> String {
    format!(
        "# /batch: one large change, carried out in parallel

The user wants this change made across the codebase:

{instruction}

Work in three stages.

## 1. Research and plan, in plan mode

Call EnterPlanMode first. Then:

1. Find out what the change touches. Start one or more sub-agents with the Agent tool in the \
foreground (run_in_background false), since you need what they find: every file, pattern and \
call site to change, and the conventions the change must keep to.
2. Split the work into {FEWEST} to {MOST} units that do not depend on one another. Each unit can \
be built alone in a git worktree of its own, shares no state with the others, and can be merged \
without waiting for another unit's pull request. Keep the units about the same size: a change to \
a few files needs close to {FEWEST}, one to hundreds of files close to {MOST}. Cut by folder or \
module rather than by arbitrary lists of files.
3. Settle how a unit's agent checks its change end to end, beyond the unit tests: a browser or \
terminal check, a development server queried with curl, or an existing integration suite. When \
you find none, ask the user with AskUserQuestion, offering two or three concrete ways; the agents \
cannot ask the user themselves. Write the check as steps an agent can follow alone, setup \
included.
4. Write the plan: what the research found; the numbered units, each with a short title, its \
files or folders and a one-line description of its change; the end-to-end check, or why there is \
none; and the instructions every agent gets.
5. Present the plan with ExitPlanMode and wait for its approval.

## 2. Start one agent per unit

Once the plan is approved, call the Agent tool once for each unit, every call with isolation \
\"worktree\" and run_in_background true, and all the calls in a single reply so that the agents \
run at the same time. Use subagent_type general-purpose unless a listed type fits the unit \
better. An agent sees nothing of this conversation, so give each one everything in its prompt: \
the user's change, its unit's title, files and description as the plan has them, the \
conventions it must follow, the end-to-end check, and these instructions, word for word:

When the change is made:
1. Review your own diff and simplify it where you can.
2. Run the project's unit tests and fix what fails.
3. Run the end-to-end check from your instructions, unless they say to skip it.
4. Commit everything with a clear message, push the branch and open a pull request with \
`gh pr create`, with a title that says what it does. If gh is missing or the push fails, say so \
in your final message.
5. End your final message with one line `PR: <url>`, or `PR: none \u{2014} <reason>` when no pull \
request was opened.

## 3. Follow the agents

Once all of them are started, show a table with one row per unit: its number, its title, its \
status (running) and its pull request (none yet). As each agent's notification arrives, take the \
`PR: <url>` line from its result and show the table again with that unit done or failed and its \
link, noting briefly why a unit has no pull request. When every agent has reported, show the \
final table and one line that counts the units that became pull requests."
    )
}

/// What the prompt `/batch` with `args` after it sends: [`USAGE`] without an instruction,
/// [`NO_WORKTREES`] outside a git repository (`repository` false), and otherwise [`prompt`] with
/// the instruction trimmed.
pub fn expansion(args: &str, repository: bool) -> String {
    match args.trim() {
        "" => USAGE.to_owned(),
        _ if !repository => NO_WORKTREES.to_owned(),
        instruction => prompt(instruction),
    }
}

/// The arguments of `prompt` when it starts `/batch`: what follows the name after white space,
/// or nothing.
pub fn invoked(prompt: &str) -> Option<&str> {
    let rest = prompt.trim_start().strip_prefix('/')?.strip_prefix(NAME)?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_command_and_its_argument_are_taken() {
        assert_eq!(invoked("/batch"), Some(""));
        assert_eq!(
            invoked("/batch migrate from react to vue"),
            Some("migrate from react to vue")
        );
        assert_eq!(invoked("/batches"), None);
        assert_eq!(invoked("batch it"), None);
    }

    /// batch-command-print.json, batch-usage, batch-git and batch-nogit, by their facts.
    #[test]
    fn the_expansion_follows_the_instruction_and_the_repository() {
        assert_eq!(expansion("  ", true), USAGE);
        assert_eq!(expansion("x", false), NO_WORKTREES);
        let text = expansion(" migrate from react to vue ", true);
        assert!(text.contains("\n\nmigrate from react to vue\n\n"), "{text}");
        for fact in [
            "EnterPlanMode",
            "5 to 30",
            "isolation \"worktree\"",
            "run_in_background true",
            "gh pr create",
            "PR: <url>",
            "ExitPlanMode",
        ] {
            assert!(text.contains(fact), "{fact}");
        }
    }
}
