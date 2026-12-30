//! `/loop [interval] [prompt]` (F12 R74), a bundled prompt command that runs a task again and
//! again: at a fixed interval as a Cron job, or else at a pace the Model sets with
//! ScheduleWakeup. Without a prompt it runs the tasks of the user's loop.md, or else the
//! autonomous check. Its name, its argument, the sentinels and the facts of what it asks for
//! follow fixtures/background/loop-print.json and loop-lifetime-print.json; every sentence is
//! Ryuzi's own (ADR 0025, ADR 0079).

use super::command::Catalog;
use super::session::Message;

/// The command's name.
pub const NAME: &str = "loop";

/// The command's description in the menu.
pub const DESCRIPTION: &str = "Run a task again and again, at an interval or at the model's pace";

/// What a dynamic autonomous loop passes ScheduleWakeup as its prompt.
pub const DYNAMIC: &str = "<<autonomous-loop-dynamic>>";

/// What a fixed-interval autonomous loop passes CronCreate as its prompt.
pub const CRON: &str = "<<autonomous-loop>>";

/// What a dynamic loop over the tasks of loop.md passes ScheduleWakeup as its prompt.
pub const FILE_DYNAMIC: &str = "<<loop.md-dynamic>>";

/// What a fixed-interval loop over the tasks of loop.md passes CronCreate as its prompt.
pub const FILE_CRON: &str = "<<loop.md>>";

/// The name of the file that holds a loop's tasks, in the Workspace's `.ryuzi` folder or in the
/// profile.
pub const FILE: &str = "loop.md";

/// How many UTF-16 units of the file are sent (loop-lifetime-print.json, bare-long).
pub const FILE_LIMIT: usize = 25_000;

/// The tasks a loop.md holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tasks {
    path: String,
    text: String,
}

impl Tasks {
    /// The tasks `text`, the content of the file at `path`, holds; none when it is blank. A long
    /// one is cut after its last whole line within the limit, and says so.
    pub fn of(path: String, text: &str) -> Option<Tasks> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut units = 0;
        let end = text.char_indices().find_map(|(at, c)| {
            units += c.len_utf16();
            (units > FILE_LIMIT).then_some(at)
        });
        let text = match end {
            None => text.to_owned(),
            Some(end) => {
                // A line that ends right at the limit is whole.
                let within = &text[..end];
                let whole = match text[end..].starts_with('\n') {
                    true => end,
                    false => within.rfind('\n').filter(|at| *at > 0).unwrap_or(end),
                };
                format!(
                    "{}\n\n> loop.md is longer than {FILE_LIMIT} characters: what follows here \
                     was left out. Tell the user to shorten it.",
                    &text[..whole]
                )
            }
        };
        Some(Tasks { path, text })
    }

    /// The tasks as a run is given them.
    fn given(&self) -> String {
        format!(
            "{GIVEN}{}\n\nThe user keeps the tasks of this loop in that file. Work through them: \
             they are what this run and every later one does, until the file changes. A later run \
             refers back to this message.\n\n---\n\n{}\n\n---",
            self.path, self.text
        )
    }

    /// Whether the last tasks a run was given in `history` are these. A run that found no file
    /// ends what the runs before it were given.
    fn known(&self, history: &[Message]) -> bool {
        let given = history.iter().rev().find_map(|message| match message {
            Message::User(text) | Message::ExpandedPrompt { body: text, .. } => {
                (text.starts_with(GIVEN) || text.contains(FILE_GONE)).then_some(text)
            }
            _ => None,
        });
        // Only how to go on may follow them: what a longer file had after these is a change.
        let rest = given.and_then(|text| text.strip_prefix(&self.given()));
        rest.is_some_and(|rest| [AFTER_FILE_DYNAMIC, AFTER_FILE_CRON].contains(&rest.trim_start()))
    }
}

/// How the message that gives a run its tasks begins; the file's path follows.
const GIVEN: &str = "# The tasks of this loop, from ";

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
/// of them it sends follows chunk-05a8fhbe.js, `getPromptForCommand`: `tasks` reads the user's
/// loop.md, whose tasks take the place of the autonomous check where `args` name no task.
pub fn expansion(args: &str, persistent: bool, tasks: impl FnOnce() -> Option<Tasks>) -> String {
    let args = args.trim();
    let interval = alone(args);
    if !args.is_empty() && interval.is_none() {
        return format!("{TASK}\n\n## Input\n\n{args}");
    }
    let tasks = tasks();
    let instruction = match (&interval, &tasks) {
        (None, None) => AUTONOMOUS_DYNAMIC,
        (None, Some(_)) => TASKS_DYNAMIC,
        (Some(_), None) => AUTONOMOUS_CRON,
        (Some(_), Some(_)) => TASKS_CRON,
    };
    let instruction = instruction.replace("{interval}", &interval.unwrap_or_default());
    match tasks {
        // The file's own text comes last, so that no placeholder in it is filled.
        Some(Tasks { path, text }) => format!(
            "{}\n\n## The tasks, from {path}\n\n{text}",
            instruction.replace("{path}", &path)
        ),
        None => format!("{instruction}\n\n{}", autonomous(persistent)),
    }
}

/// What a due prompt that is one of the loops' sentinels runs. `tasks` reads the user's loop.md
/// for the file's own sentinels: its tasks are sent whole when `history`, the conversation so
/// far, does not hold them as they are now, and are only referred to when it does; without the
/// file, the autonomous check stands in (loop-lifetime-print.json, changing).
pub fn tick(
    prompt: &str,
    persistent: bool,
    tasks: impl FnOnce() -> Option<Tasks>,
    history: &[Message],
) -> Option<String> {
    let after = match prompt {
        DYNAMIC => AFTER_DYNAMIC,
        CRON => AFTER_CRON,
        FILE_DYNAMIC => AFTER_FILE_DYNAMIC,
        FILE_CRON => AFTER_FILE_CRON,
        _ => return None,
    };
    let of_file = matches!(prompt, FILE_DYNAMIC | FILE_CRON);
    let run = match of_file.then(tasks) {
        None => autonomous(persistent),
        Some(None) => format!("{}\n\n{FILE_GONE}", autonomous(persistent)),
        Some(Some(tasks)) if tasks.known(history) => FILE_UNCHANGED.to_owned(),
        Some(Some(tasks)) => tasks.given(),
    };
    Some(format!("{run}\n\n{after}"))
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

const TASKS_DYNAMIC: &str = "\
# /loop: the tasks of loop.md, at your own pace

The user ran /loop without a task or an interval and keeps the tasks of the loop in `{path}`. Work \
through the tasks below now, then pace the next run with ScheduleWakeup rather than a Cron job.

1. Work through the tasks now.
2. When the next run waits for something you can watch, such as CI finishing, a review comment or a \
log line, and no monitor watches for it yet, arm one with Monitor and `timeout_ms: 600000`. Its \
events reach you as task notifications and wake the loop at once.
3. If another run is worth it, call ScheduleWakeup with:
   - `delaySeconds`: with a Monitor armed, a fallback of 1200 to 1800 s; without one, by what you \
saw: longer when little moves, shorter with much in flight.
   - `reason`: one short sentence on why that wait.
   - `prompt`: the literal `<<loop.md-dynamic>>`, which stands for the file's tasks as they are \
when the wake-up comes; do not pass the tasks yourself.
   - `noop`: true when this run changed nothing, false when it did something worth keeping.
   Otherwise stop the loop (step 6).
4. Then tell the user, as visible response text, that you run the tasks of `{path}` at your own \
pace, that you ran them now, whether a Monitor wakes the loop and which wait you chose, and end \
your turn.
5. When a task notification wakes you instead, handle it and decide the same way: to go on, call \
ScheduleWakeup again with `<<loop.md-dynamic>>` and a fallback of 1200 to 1800 s.
6. To stop, because the tasks are done, further runs cannot help or the user asks, call \
ScheduleWakeup with stop: true and nothing else, end every Monitor you armed with TaskStop, and \
write the loop's outcome as visible response text. The user can start it again with /loop.";

const TASKS_CRON: &str = "\
# /loop: schedule the tasks of loop.md

The user ran /loop without a task, at the interval `{interval}`, and keeps the tasks of the loop in \
`{path}`. Schedule them as a recurring job, then work through them now.

1. Turn `{interval}` into a five-field cron expression: seconds round up to whole minutes, `5m` \
is `*/5 * * * *`, `1h` is `0 * * * *` and `1d` is `0 0 * * *`. When the interval does not divide \
its unit evenly, take the nearest one that does and say what you rounded to.
2. Call CronCreate with that expression, the literal `<<loop.md>>` as the prompt, which stands for \
the file's tasks as they are at each run, and recurring: true.
3. Confirm briefly: what is scheduled, the expression, the cadence in words, that it runs the tasks \
of `{path}`, that it ends after 30 days and that CronDelete with the job ID cancels it sooner.
4. Work through the tasks below now, without waiting for the first run.";

const FILE_UNCHANGED: &str = "\
# The tasks of this loop, unchanged

Work through the tasks of loop.md that this conversation holds from an earlier run. If you cannot \
find them, this run changes nothing.";

const FILE_GONE: &str =
    "loop.md, which held the tasks of this loop, is not there now, so this run \
does the autonomous check in their place.";

const AFTER_FILE_DYNAMIC: &str = "This is a run of the loop over loop.md you pace. When you are \
done, call ScheduleWakeup with `<<loop.md-dynamic>>` as the prompt, which takes up the file as it \
is then, and noop true when nothing changed, or end the loop with stop: true.";

const AFTER_FILE_CRON: &str = "This is a run of the loop over loop.md its Cron job schedules; the \
next one comes on its own.";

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

    fn no_file() -> Option<Tasks> {
        None
    }

    fn file(text: &str) -> impl FnOnce() -> Option<Tasks> + '_ {
        move || Tasks::of(r"D:\p\.ryuzi\loop.md".into(), text)
    }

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
        let text = expansion("check the build", false, no_file);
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
            expansion("check the build every 20 minutes", false, no_file),
            text.replace(
                "## Input\n\ncheck the build",
                "## Input\n\ncheck the build every 20 minutes"
            )
        );
        // Persistence changes only the autonomous check.
        assert_eq!(expansion("check the build", true, no_file), text);
    }

    /// loop-print.json, bare and bare-persistent: without a prompt the autonomous check runs now
    /// and paces itself with the dynamic sentinel; persistence changes what it does when quiet.
    #[test]
    fn without_a_prompt_the_autonomous_check_paces_itself() {
        let text = expansion("", false, no_file);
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
        let persistent = expansion("", true, no_file);
        assert_ne!(persistent, text);
        has(&persistent, &["keep the loop alive"]);
        assert!(!text.contains("keep the loop alive"), "{text}");
        has(&text, &["say so in one sentence and stop"]);
    }

    /// loop-print.json, bare-interval: an interval alone schedules the autonomous check as a
    /// recurring Cron job with its sentinel, then runs it.
    #[test]
    fn an_interval_alone_schedules_the_autonomous_check() {
        let text = expansion("5m", false, no_file);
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
        assert!(expansion("5m", true, no_file).contains("keep the loop alive"));
    }

    /// chunk-sv9r8vdb.js: a due sentinel stands for the autonomous check and how to go on.
    #[test]
    fn a_due_sentinel_runs_the_autonomous_check() {
        let dynamic = tick(DYNAMIC, false, no_file, &[]).unwrap();
        has(
            &dynamic,
            &["Autonomous loop check", "ScheduleWakeup", DYNAMIC, "noop"],
        );
        let cron = tick(CRON, false, no_file, &[]).unwrap();
        has(&cron, &["Autonomous loop check"]);
        assert!(!cron.contains("ScheduleWakeup"), "{cron}");
        assert!(tick(DYNAMIC, true, no_file, &[])
            .unwrap()
            .contains("keep the loop alive"));
        assert_eq!(tick("check the build", false, no_file, &[]), None);
        assert_eq!(tick("/loop check the build", false, no_file, &[]), None);
    }

    /// loop-print.json, bare-loop-md, and loop-lifetime-print.json, bare-interval and
    /// task-with-file: a loop.md takes the place of the autonomous check with its path, its
    /// tasks and a sentinel of its own; a task in the input leaves it unread.
    #[test]
    fn the_tasks_of_loop_md_take_the_place_of_the_autonomous_check() {
        let dynamic = expansion("", true, file(" tidy the {interval} notes\n"));
        has(
            &dynamic,
            &[
                r"`D:\p\.ryuzi\loop.md`",
                "`<<loop.md-dynamic>>`",
                "ScheduleWakeup",
                "stop: true",
            ],
        );
        assert!(
            dynamic.ends_with("\n\ntidy the {interval} notes"),
            "{dynamic}"
        );
        let fixed = expansion("every 5 minutes", false, file("tidy the notes"));
        has(
            &fixed,
            &["`5m`", "CronCreate", "`<<loop.md>>`", "CronDelete"],
        );
        assert!(fixed.ends_with("\n\ntidy the notes"), "{fixed}");
        for text in [dynamic, fixed] {
            assert!(!text.contains("utonomous"), "{text}");
        }
        let unread = || panic!("read");
        let task = expansion("check the build", false, unread);
        assert!(task.ends_with("## Input\n\ncheck the build"), "{task}");
    }

    /// loop-lifetime-print.json, bare-empty and bare-long: a blank file holds no tasks; one over
    /// 25,000 characters is cut after its last whole line within them, and says so.
    #[test]
    fn a_blank_file_holds_no_tasks_and_a_long_one_is_cut() {
        assert_eq!(Tasks::of("p".into(), " \n\t\n"), None);
        let text = |file: &str| Tasks::of("p".into(), file).unwrap().text;
        let whole = "é".repeat(FILE_LIMIT);
        assert_eq!(text(&whole), whole);
        // Two UTF-16 units each.
        let wide = "😀".repeat(FILE_LIMIT / 2);
        assert_eq!(text(&wide), wide);
        assert!(text(&format!("{wide}a")).starts_with(&format!("{wide}\n\n> loop.md")));
        let line = "a".repeat(99);
        let lines = |n: usize| vec![line.as_str(); n].join("\n");
        let cut = text(&lines(300));
        let (kept, note) = cut.split_once("\n\n> ").unwrap();
        assert_eq!(kept, lines(250));
        assert!(note.contains("25000 characters"), "{note}");
        // A line whose end is the first character over the limit is whole.
        let first = "a".repeat(FILE_LIMIT);
        let cut = text(&format!("{first}\nb"));
        assert_eq!(cut.split_once("\n\n> ").unwrap().0, first);
    }

    /// loop-lifetime-print.json, changing: a run is given the tasks when the conversation does not
    /// hold them as the file has them now, else it is referred to them; without the file it does
    /// the autonomous check and keeps the file's sentinel, so that a new file is taken up.
    #[test]
    fn a_due_file_sentinel_runs_the_tasks_as_the_file_has_them() {
        let run = |text: &str, history: &[Message]| {
            tick(FILE_DYNAMIC, false, file(text), history).unwrap()
        };
        // The command's own message holds the tasks and is no run.
        let mut history = vec![Message::ExpandedPrompt {
            line: "/loop".into(),
            metadata: String::new(),
            body: expansion("", false, file("one")),
        }];
        let first = run("one", &history);
        has(&first, &[r"D:\p\.ryuzi\loop.md", "\n\none\n\n"]);
        has(&first, &["ScheduleWakeup", "`<<loop.md-dynamic>>`", "noop"]);
        history.push(Message::User(first.clone()));
        let again = run("one\n", &history);
        has(&again, &["earlier run", "`<<loop.md-dynamic>>`"]);
        assert!(!again.contains("\n\none\n\n"), "{again}");
        history.push(Message::User(again));
        // Behind the note that counts quiet ticks, a run is an expanded prompt.
        let changed = run("two", &history);
        has(&changed, &["\n\ntwo\n\n"]);
        history.push(Message::ExpandedPrompt {
            line: FILE_DYNAMIC.into(),
            metadata: "[1 earlier]\n".into(),
            body: changed,
        });
        assert!(!run("two", &history).contains("\n\ntwo\n\n"));
        // The first tasks came back: the last ones given are others.
        assert_eq!(run("one", &history), first);
        // A compaction left none of them.
        let summary = [Message::Summary("Summary.".into())];
        assert_eq!(run("one", &summary), first);
        let gone = tick(FILE_DYNAMIC, false, no_file, &history).unwrap();
        has(&gone, &["Autonomous loop check", "`<<loop.md-dynamic>>`"]);
        assert!(!gone.contains(DYNAMIC), "{gone}");
        history.push(Message::User(gone));
        has(&run("two", &history), &["\n\ntwo\n\n"]);
        let fixed = tick(FILE_CRON, false, file("one"), &[]).unwrap();
        has(&fixed, &["\n\none\n\n", "Cron job"]);
        assert!(!fixed.contains("ScheduleWakeup"), "{fixed}");
    }

    /// loop-lifetime-print.json, shrinking: a file cut down to what it began with holds other
    /// tasks than before, also where the part left ends before a `---` of its own.
    #[test]
    fn a_file_cut_down_to_its_first_tasks_is_given_again() {
        let run = |text: &str, history: &[Message]| {
            tick(FILE_DYNAMIC, false, file(text), history).unwrap()
        };
        let both = run("one\n\n---\n\ntwo", &[]);
        has(&both, &["two"]);
        let history = [Message::User(both)];
        let first = run("one", &history);
        has(&first, &["\n\none\n\n"]);
        assert!(!first.contains("earlier run"), "{first}");
        // The Cron job's run and the paced one stand for the same tasks.
        let history = [Message::User(first)];
        let fixed = tick(FILE_CRON, false, file("one"), &history).unwrap();
        assert!(!fixed.contains("\n\none\n\n"), "{fixed}");
    }
}
