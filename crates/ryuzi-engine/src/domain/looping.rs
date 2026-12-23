//! `/loop [interval] [prompt]` (F12 R74), a bundled prompt command that runs a task again and
//! again: at a fixed interval as a Cron job, or else at a pace the Model sets with
//! ScheduleWakeup. Without a prompt it runs the autonomous check. Its name, its argument, the
//! two sentinels and the facts of what it asks for follow fixtures/background/loop-print.json;
//! every sentence is Ryuzi's own (ADR 0025, ADR 0079).

use super::command::Catalog;

/// The command's name.
pub const NAME: &str = "loop";

/// The command's description in the menu.
pub const DESCRIPTION: &str = "Run a task again and again, at an interval or at the model's pace";

/// What a dynamic autonomous loop passes ScheduleWakeup as its prompt.
pub const DYNAMIC: &str = "<<autonomous-loop-dynamic>>";

/// What a fixed-interval autonomous loop passes CronCreate as its prompt.
pub const CRON: &str = "<<autonomous-loop>>";

/// Whether `catalog` offers the bundled command: not with the Cron tools off, and not where a
/// file of that name takes its place.
pub fn offered(catalog: &Catalog) -> bool {
    catalog
        .find(NAME)
        .is_some_and(|command| command.file.is_none())
}

/// The arguments of `prompt` when it starts `/loop`: what follows the name after white space,
/// or nothing.
pub fn invoked(prompt: &str) -> Option<&str> {
    let rest = prompt.trim().strip_prefix("/loop")?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

/// The prompt `/loop` with `args` after it sends; `persistent` for RYUZI_LOOP_PERSISTENT. Which
/// of the three it sends follows chunk-05a8fhbe.js, `getPromptForCommand`.
pub fn expansion(args: &str, persistent: bool) -> String {
    let args = args.trim();
    if args.is_empty() {
        return format!("{AUTONOMOUS_DYNAMIC}\n\n{}", autonomous(persistent));
    }
    match alone(args) {
        Some(interval) => {
            let instruction = AUTONOMOUS_CRON.replace("{interval}", &interval);
            format!("{instruction}\n\n{}", autonomous(persistent))
        }
        None => format!("{TASK}\n\n## Input\n\n{args}"),
    }
}

/// What a due prompt that is one of the autonomous loop's sentinels runs.
pub fn tick(prompt: &str, persistent: bool) -> Option<String> {
    let after = match prompt {
        DYNAMIC => AFTER_DYNAMIC,
        CRON => AFTER_CRON,
        _ => return None,
    };
    Some(format!("{}\n\n{after}", autonomous(persistent)))
}

/// The interval `args` holds and nothing else: `5m`, or `every 5 minutes`, read as `5m`.
fn alone(args: &str) -> Option<String> {
    let number = |digits: &str| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    if let Some(digits) = args.strip_suffix(['s', 'm', 'h', 'd']) {
        if number(digits) {
            return Some(args.to_owned());
        }
    }
    let rest = args
        .get(..5)
        .filter(|head| head.eq_ignore_ascii_case("every"))?;
    let rest = args[rest.len()..].strip_prefix(char::is_whitespace)?.trim();
    let (digits, unit) = rest.split_at(rest.find(|c: char| !c.is_ascii_digit())?);
    let short = match unit.trim().to_ascii_lowercase().as_str() {
        "s" | "sec" | "secs" | "second" | "seconds" => 's',
        "m" | "min" | "mins" | "minute" | "minutes" => 'm',
        "h" | "hr" | "hrs" | "hour" | "hours" => 'h',
        "d" | "day" | "days" => 'd',
        _ => return None,
    };
    number(digits).then(|| format!("{digits}{short}"))
}

const TASK: &str = "\
# /loop: run a task again, at an interval or at your own pace

Read the input at the end as `[interval] <prompt>`, by the first of these that applies:

1. Its first word matches `^\\d+[smhd]$`, such as `5m` or `2h`: that word is the interval and the \
rest is the prompt.
2. It ends with `every <N><unit>` or `every <N> <unit word>`, such as `every 20m`, `every 5 \
minutes` or `every 2 hours`: that is the interval and the text before it is the prompt. Only a \
time after \"every\" counts: `check every PR` has no interval.
3. Otherwise there is no interval: the whole input is the prompt and you set the pace (dynamic \
mode).

If the prompt is empty, show the usage `/loop [interval] <prompt>` and stop.

## With an interval

Turn it into a cron expression: `Nm` up to 59 is `*/N * * * *`; `Nm` of 60 or more is `0 */H * * \
*` with H = N/60 hours; `Nh` is `0 */N * * *`; `Nd` is `0 0 */N * *`, at local midnight; `Ns` \
rounds up to whole minutes. When an interval does not divide its unit evenly, such as `7m` or \
`90m`, take the nearest one that does and tell the user what you rounded to.

Then:
1. Call CronCreate with that cron, the prompt word for word and recurring: true.
2. Confirm briefly: what is scheduled, the expression, the cadence in words, that a recurring job \
ends after 30 days, and that CronDelete with the job ID cancels it sooner.
3. Run the prompt now, without waiting for the first run; a slash command goes through the Skill \
tool.

## Dynamic mode

1. Run the prompt now; a slash command goes through the Skill tool.
2. When the next run waits for something you can watch, such as CI finishing, a log line, a file \
change or a review comment, and no monitor watches for it yet, arm one with Monitor and \
`timeout_ms: 600000`. Its events reach you as task notifications and wake the loop at once; when \
it expires and the wait goes on, arm it again.
3. If another run is worth it, call ScheduleWakeup with:
   - `delaySeconds`: with a Monitor armed, a fallback of 1200 to 1800 s; without one, the cadence \
the task calls for.
   - `reason`: one short sentence on why that wait.
   - `prompt`: the whole /loop input word for word with `/loop ` before it, so that the next run \
reads these instructions again: for the input `check the deploy`, pass `/loop check the deploy`.
   - `noop`: true when this run changed nothing, false when it did something worth keeping.
   If no further run is needed, stop the loop (step 6) instead.
4. Then tell the user, as visible response text, that you pace the loop yourself, whether a \
Monitor wakes it, that you ran the task now and which wait you chose, and end your turn.
5. When a task notification wakes you instead, handle it and decide the same way: to go on, call \
ScheduleWakeup again with the same `prompt` and a fallback of 1200 to 1800 s.
6. To stop, because the task is done, further runs cannot help or the user asks, call \
ScheduleWakeup with stop: true and nothing else, end every Monitor you armed with TaskStop, and \
write the loop's outcome as visible response text. The user can start it again with /loop.";

const AUTONOMOUS_DYNAMIC: &str = "\
# /loop: the autonomous check, at your own pace

The user ran /loop without a task or an interval. Run the autonomous check below now, then pace \
the next one with ScheduleWakeup rather than a Cron job.

1. Run the autonomous check now.
2. When the next check waits for something you can watch, such as CI finishing, a review comment \
or a log line, and no monitor watches for it yet, arm one with Monitor and `timeout_ms: 600000`. \
Its events reach you as task notifications and wake the loop at once.
3. If another check is worth running, call ScheduleWakeup with:
   - `delaySeconds`: with a Monitor armed, a fallback of 1200 to 1800 s; without one, by what you \
saw: longer on a quiet branch, shorter with much in flight.
   - `reason`: one short sentence on why that wait.
   - `prompt`: the literal `<<autonomous-loop-dynamic>>`, which runs these instructions again when \
the wake-up comes; do not pass them yourself.
   - `noop`: true when this check changed nothing, false when it did something worth keeping.
   Otherwise stop the loop (step 6).
4. Then tell the user, as visible response text, that this is the autonomous check at your own \
pace, that you ran it now, whether a Monitor wakes it and which wait you chose, and end your turn.
5. When a task notification wakes you instead, handle it and decide the same way: to go on, call \
ScheduleWakeup again with `<<autonomous-loop-dynamic>>` and a fallback of 1200 to 1800 s.
6. To stop, because the work is done, further checks cannot help or the user asks, call \
ScheduleWakeup with stop: true and nothing else, end every Monitor you armed with TaskStop, and \
write the loop's outcome as visible response text. The user can start it again with /loop.";

const AUTONOMOUS_CRON: &str = "\
# /loop: schedule the autonomous check

The user ran /loop without a task, at the interval `{interval}`. Schedule the autonomous check as \
a recurring job, then run it now.

1. Turn `{interval}` into a five-field cron expression: seconds round up to whole minutes, `5m` \
is `*/5 * * * *`, `1h` is `0 * * * *` and `1d` is `0 0 * * *`. When the interval does not divide \
its unit evenly, take the nearest one that does and say what you rounded to.
2. Call CronCreate with that expression, the literal `<<autonomous-loop>>` as the prompt, which \
runs the autonomous check each time, and recurring: true.
3. Confirm briefly: what is scheduled, the expression, the cadence in words, that it ends after 30 \
days and that CronDelete with the job ID cancels it sooner.
4. Run the autonomous check now, without waiting for the first run.";

const AFTER_DYNAMIC: &str = "This is a run of the autonomous loop you pace. When you are done, \
call ScheduleWakeup with `<<autonomous-loop-dynamic>>` as the prompt, noop true when nothing \
changed, or end the loop with stop: true.";

const AFTER_CRON: &str = "This is a run of the autonomous loop its Cron job schedules; the next \
one comes on its own.";

/// The autonomous check; `persistent` keeps the loop going where there is nothing to do.
fn autonomous(persistent: bool) -> String {
    let (stance, quiet, repeated) = match persistent {
        false => (
            "You look after work the user set in motion; you do not start new work of your own. \
             Acting on what the conversation established is safe; inventing work, or changing what \
             cannot be undone without clear permission, is not. Where you are unsure whether \
             something continues their work, do it only if the conversation clearly shows they \
             wanted it.",
            "If there is truly nothing to do, in the conversation or on the pull request, say so \
             in one sentence and stop, without listing what you looked at.",
            "When three checks in a row found nothing, do one quick look at CI and the review \
             threads and stop in one line.",
        ),
        true => (
            "Follow through on the spirit of the task the user gave, not only its letter. What \
             cannot be undone, such as a push, a deletion or a message sent, needs clear \
             permission in the conversation or a reversible stand-in, such as a draft or a local \
             commit; for what can be undone, act rather than wait.",
            "If there is nothing to do, say so in one sentence and keep the loop alive: before \
             giving it up, look once more, wider, at the original task, at what earlier checks \
             put off and at related branches. Stop only when the task is provably done or the \
             user says so.",
            "When three checks in a row found nothing, widen the scope once before you think of \
             stopping.",
        ),
    };
    format!(
        "# Autonomous loop check

You are run on a timer while the user is away or busy, so that their work moves on without them \
driving each step. {stance}

## What to act on

The conversation comes first: an open pull request you were building (answer and resolve review \
comments, fix failing CI, re-running what is only flaky, resolve merge conflicts), work left half \
done, next steps you promised, checks skipped and edge cases mentioned but not handled. Do the \
work rather than describe it. When the conversation holds nothing more, look at the current \
branch's pull request: CI, unresolved review threads and whether it is behind its base; find the \
cause of a failure before you act, and rebase rather than merge when others pushed. With all of \
that clear, a pass over the branch for bugs or needless complexity is time well spent.

{quiet}

## Repeated checks

Where an earlier check asked the user something they have not answered, go on with your best \
judgement if the step can be undone, and keep waiting if it cannot. {repeated}

Read and look freely; edit and run tests when you are sure it continues their work; commit and \
push only where that clearly follows from what they authorized."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(text: &str, facts: &[&str]) {
        for fact in facts {
            assert!(text.contains(fact), "{fact}: {text}");
        }
    }

    #[test]
    fn only_the_command_and_its_argument_are_taken() {
        assert_eq!(invoked("/loop"), Some(""));
        assert_eq!(invoked("/loop 5m check"), Some("5m check"));
        assert_eq!(invoked("  /loop\ncheck  "), Some("check"));
        assert_eq!(invoked("/loops"), None);
        assert_eq!(invoked("loop"), None);
    }

    /// loop-print.json, dynamic, interval and every: a task is given with the rules that read an
    /// interval out of it, what a fixed interval does and what a dynamic loop does.
    #[test]
    fn a_task_is_given_with_both_ways_to_pace_it() {
        let text = expansion("check the build", false);
        assert!(text.ends_with("## Input\n\ncheck the build"), "{text}");
        has(
            &text,
            &[
                "5m",
                "every 20m",
                "check every PR",
                "`*/N * * * *`",
                "`0 */N * * *`",
                "`0 0 */N * *`",
                "CronCreate",
                "recurring: true",
                "30 days",
                "CronDelete",
                "job ID",
                "ScheduleWakeup",
                "delaySeconds",
                "`/loop `",
                "noop",
                "stop: true",
                "Monitor",
                "TaskStop",
                "Skill",
            ],
        );
        assert_eq!(
            expansion("check the build every 20 minutes", false),
            text.replace(
                "## Input\n\ncheck the build",
                "## Input\n\ncheck the build every 20 minutes"
            )
        );
        // Persistence changes only the autonomous check.
        assert_eq!(expansion("check the build", true), text);
    }

    /// loop-print.json, bare and bare-persistent: without a prompt the autonomous check runs now
    /// and paces itself with the dynamic sentinel; persistence changes what it does when quiet.
    #[test]
    fn without_a_prompt_the_autonomous_check_paces_itself() {
        let text = expansion("", false);
        has(
            &text,
            &[
                "ScheduleWakeup",
                DYNAMIC,
                "noop",
                "stop: true",
                "Autonomous loop check",
            ],
        );
        assert!(!text.contains("CronCreate"), "{text}");
        assert!(!text.contains("## Input"), "{text}");
        let persistent = expansion("", true);
        assert_ne!(persistent, text);
        has(&persistent, &["keep the loop alive"]);
        assert!(!text.contains("keep the loop alive"), "{text}");
        has(&text, &["say so in one sentence and stop"]);
    }

    /// loop-print.json, bare-interval: an interval alone schedules the autonomous check as a
    /// recurring Cron job with its sentinel, then runs it.
    #[test]
    fn an_interval_alone_schedules_the_autonomous_check() {
        let text = expansion("5m", false);
        has(
            &text,
            &[
                "CronCreate",
                "`5m`",
                CRON,
                "recurring",
                "Autonomous loop check",
                "CronDelete",
            ],
        );
        assert!(!text.contains("ScheduleWakeup"), "{text}");
        assert!(expansion("5m", true).contains("keep the loop alive"));
    }

    /// chunk-sv9r8vdb.js: a due sentinel stands for the autonomous check and how to go on.
    #[test]
    fn a_due_sentinel_runs_the_autonomous_check() {
        let dynamic = tick(DYNAMIC, false).unwrap();
        has(
            &dynamic,
            &["Autonomous loop check", "ScheduleWakeup", DYNAMIC, "noop"],
        );
        let cron = tick(CRON, false).unwrap();
        has(&cron, &["Autonomous loop check"]);
        assert!(!cron.contains("ScheduleWakeup"), "{cron}");
        assert!(tick(DYNAMIC, true).unwrap().contains("keep the loop alive"));
        assert_eq!(tick("check the build", false), None);
        assert_eq!(tick("/loop check the build", false), None);
    }
}
