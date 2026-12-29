//! The Bash tool's rules, in the comparator's wording (ADR 0025;
//! fixtures/authorization/bash-process-control-print.json, bash-failures-print.json): how long a
//! command may run, the sleeps it refuses, what an exit code means, and the texts of its results
//! and of a background command's notification, whose opening prose is Ryuzi's own.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::domain::action::Content;
use crate::domain::permission::split_command;
use crate::domain::turn::{duration, reminder};

/// The longest result a command that succeeded gets whole; a longer one is saved and previewed.
/// The comparator reads it from BASH_MAX_OUTPUT_LENGTH, which no fixture measures and Ryuzi does
/// not read.
pub const OUTPUT_LIMIT: usize = 30_000;
/// How much of a saved output the result previews, and of a moved command's its result keeps.
const PREVIEW: usize = 2_000;
/// What a failed command's text keeps of a long text: its first and last halves of this many
/// characters, once it is longer than this and [`CUT_SLACK`] together (evidence
/// c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0).
const CUT_KEEPS: usize = 10_000;
const CUT_SLACK: usize = 1_024;
/// The seconds from which a first `sleep` is refused.
const BLOCKED_SLEEP: f64 = 25.0;
/// The result of a command that succeeded without printing anything.
pub const NO_OUTPUT: &str = "(Bash completed with no output)";

/// Only a live foreground shell can take Ctrl+B. The Turn can run several calls in sequence.
pub struct Foreground {
    pub call: String,
    pub started: Instant,
    pub lines: usize,
    pub requested: Option<AfterMove>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AfterMove {
    Continue,
    Interrupt,
}

impl Foreground {
    // chunk-apeq4vjx.js, n8i (Jnr): progress starts after two seconds.
    pub fn progress(&self, now: Instant) -> Option<(Duration, usize)> {
        let elapsed = now.saturating_duration_since(self.started);
        (elapsed.as_secs() >= 2).then_some((elapsed, self.lines))
    }
}

/// The result of a sub-agent's command that a message moved to the background as `id`, its
/// output going to `file`: Ryuzi's own words (ADR 0025) for the facts of the comparator's
/// (send-message-delivery-120x40.json, t-ping, bashResult), but that it can be stopped with
/// TaskStop, which reaches no sub-agent's command here.
pub fn moved_for_message(id: &str, file: &Path) -> String {
    format!(
        "Command was moved to the background (ID: {id}) so that a message sent to you can reach \
         you; it was not interrupted. Its output goes on to {}. You are notified when it \
         completes. It is still running: do not start a second copy of it. To see its output so \
         far, use Read on that file.",
        file.display()
    )
}

pub fn moved(id: &str, file: &Path) -> String {
    format!(
        "Command was manually backgrounded by user with ID: {id}. Output is being written to: {}.",
        file.display()
    )
}

/// Whether print mode moves `command` to the background when it reaches its timeout instead of
/// ending it: unless the first word of its first part is `sleep` (chunk-apeq4vjx.js, `Y9i` and
/// `W9i`; fixtures/background/bg-switch-auto-print.json records the move,
/// fixtures/authorization/bash-failures-print.json the end of `sleep 8; echo c08-late`).
pub fn moves_at_timeout(command: &str) -> bool {
    let parts = split_command(command);
    let first = parts
        .first()
        .and_then(|part| part.split_whitespace().next());
    first != Some("sleep")
}

/// What a command moved to the background at its timeout printed until then, `output`, as its
/// result and its record keep it, without trailing white space: all of it, or, when it is longer
/// than [`PREVIEW`], the whole lines at its end within that, after a line that names `file`, which
/// holds everything (fixtures/background/bg-switch-long-output-print.json, long-lines).
pub fn so_far(output: &str, file: &Path) -> String {
    let end = utf16_suffix(output, PREVIEW);
    if end.len() == output.len() {
        return output.trim_end().to_owned();
    }
    let lines = match end.split_once('\n') {
        Some((_, lines)) if !lines.is_empty() => lines,
        _ => end,
    };
    format!(
        "[\u{2026} earlier output omitted; full output: {}]\n{}",
        file.display(),
        lines.trim_start_matches('\n').trim_end()
    )
}

/// The result of a command that reached its `limit` and was moved to the background as `id`, its
/// output going to `file`, after it printed `output` ([`so_far`]): that on a line of its own,
/// then the comparator's functional sentences, with the limit in whole
/// seconds rounded and at least 1, then Ryuzi's own guidance (ADR 0025, ADR 0079) with the
/// recorded facts: the end is notified, a command still running after the background limit is
/// stopped and notified, it must not be started a second time, TaskStop stops it and Read reads
/// its file (fixtures/background/bg-switch-auto-print.json, expect.moveResult).
pub fn moved_at_timeout(id: &str, file: &Path, limit: Duration, output: &str) -> String {
    let seconds = ((limit.as_millis() as f64 / 1000.0 + 0.5).floor() as u64).max(1);
    let minutes = background_timeout(None).as_secs() / 60;
    let before = match output {
        "" => String::new(),
        printed => format!("{printed}\n"),
    };
    format!(
        "{before}Command did not complete within its {seconds}s timeout and was moved to the \
         background (ID: {id}). Output is being written to: {}. The command goes on running, and \
         a notification will tell you when it has ended. A command still running {minutes} \
         minutes after this move is stopped, and the notification says so. Since it is running, \
         starting it again would run a second copy: do not. TaskStop ends it if you no longer \
         need it, and Read on its output file shows what it has printed so far.",
        file.display()
    )
}

/// How long a command may run: the default for a call that names no timeout and the most any
/// call gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub default_ms: u64,
    pub max_ms: u64,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts {
            default_ms: 120_000,
            max_ms: 600_000,
        }
    }
}

impl Timeouts {
    /// The timeouts the variables `var` reads set: BASH_DEFAULT_TIMEOUT_MS when above 0, else 2
    /// minutes; BASH_MAX_TIMEOUT_MS when above 0, but never below the default, else the larger of
    /// 10 minutes and the default. Both are read with the comparator's names and its integer
    /// reading (static reading of its bundle; the clamp measured in
    /// fixtures/authorization/bash-process-control-print.json).
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Timeouts {
        let read = |name| var(name).and_then(|value| leading_integer(&value));
        let default_ms = read("BASH_DEFAULT_TIMEOUT_MS")
            .filter(|ms| *ms > 0)
            .unwrap_or(120_000);
        let max_ms = match read("BASH_MAX_TIMEOUT_MS").filter(|ms| *ms > 0) {
            Some(max) => max.max(default_ms),
            None => default_ms.max(600_000),
        };
        Timeouts { default_ms, max_ms }
    }

    /// The time a call that asks for `requested` milliseconds gets: the default when it asks for
    /// none, and never more than the maximum.
    pub fn of(&self, requested: Option<&Value>) -> Duration {
        let requested = requested
            .and_then(Value::as_f64)
            .filter(|ms| ms.is_finite() && *ms >= 0.0)
            .map(|ms| ms as u64);
        Duration::from_millis(requested.unwrap_or(self.default_ms).min(self.max_ms))
    }
}

/// The whole number at the start of `text`, as JavaScript's parseInt reads it: after any leading
/// whitespace and a plus sign, the digits up to the first other character; a negative number is
/// none.
fn leading_integer(text: &str) -> Option<u64> {
    let text = text.trim_start();
    let text = text.strip_prefix('+').unwrap_or(text);
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    match digits.is_empty() {
        true => None,
        false => Some(digits.parse().unwrap_or(u64::MAX)),
    }
}

/// The refusal of a command whose first part is `sleep N` with N of 25 seconds or more, which
/// the comparator refuses before any permission check unless it runs in the background: the
/// sleep alone, or followed by the command's other parts.
pub fn blocked(command: &str) -> Option<String> {
    let parts = split_command(command);
    let seconds = sleep_seconds(parts.first()?)?;
    if seconds < BLOCKED_SLEEP {
        return None;
    }
    let what = match parts.len() {
        1 => format!("standalone sleep {seconds}"),
        _ => format!("sleep {seconds} followed by: {}", parts[1..].join(" ")),
    };
    Some(format!(
        "Blocked: {what}. To wait for a condition, use Monitor with an until-loop (e.g. `until \
         <check>; do sleep 2; done`). To wait for a command you started, use run_in_background: \
         true. Do not chain shorter sleeps to work around this block."
    ))
}

/// The seconds of a part that is only `sleep N`, N digits with an optional fraction.
pub fn sleep_seconds(part: &str) -> Option<f64> {
    let rest = part.trim_end().strip_prefix("sleep")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let number = rest.trim();
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits = |text: &str| text.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    number.parse().ok()
}

/// The exit code of a command from the status its shell's process ended with: the status's low
/// 8 bits, as the comparator's runtime reports it. On Windows a Git Bash that a signal ends
/// leaves the signal's number times 256 (512 after `kill -INT $$`, 3840 after `kill -TERM $$`),
/// which is exit code 0, a success (evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch s).
pub fn exit_code(status: i32) -> i32 {
    status & 0xff
}

/// Whether exit code `code` of `command` is an error. Exit code 1 of a search or a comparison
/// (grep, rg, egrep, fgrep, find, diff, test, `[`, git diff and git grep) only says that nothing
/// matched or differed, when it is the command line's last command, after any variable
/// assignments. Only grep and test were measured (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765,
/// batch b0); the other commands and the skipped assignments come from static reading of the
/// comparator's bundle (a clearance record, narrowed.quietExitList).
pub fn is_error(command: &str, code: i32) -> bool {
    if code == 0 {
        return false;
    }
    let parts = split_command(command);
    let mut words = parts
        .last()
        .map(|part| part.split_whitespace())
        .into_iter()
        .flatten()
        .skip_while(|word| is_assignment(word));
    let quiet = match words.next() {
        Some("grep" | "rg" | "egrep" | "fgrep" | "find" | "diff" | "test" | "[") => true,
        Some("git") => matches!(words.next(), Some("diff" | "grep")),
        _ => false,
    };
    !(quiet && code == 1)
}

/// Whether `command` is one the comparator expects to print nothing, its Bash result's
/// `noOutputExpected`: it has a part, and every part's first word names a file, folder or
/// shell-state command. The output plays no part (static reading of the comparator's code;
/// fixtures/extensions/posttooluse-other-tools-print.json, pt-bash-true and pt-bash-mkdir).
pub fn no_output_expected(command: &str) -> bool {
    const QUIET: [&str; 14] = [
        "mv", "cp", "rm", "mkdir", "rmdir", "chmod", "chown", "chgrp", "touch", "ln", "cd",
        "export", "unset", "wait",
    ];
    let parts = split_command(command);
    !parts.is_empty()
        && parts.iter().all(|part| {
            part.split_whitespace()
                .next()
                .is_some_and(|word| QUIET.contains(&word))
        })
}

/// Whether `word` assigns a variable: a name, then `=`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// What the output of a command that timed out after `limit` starts with: milliseconds under a
/// second, else the completion row's duration, whole seconds rounded down under a minute
/// (fixtures/authorization/bash-failures-print.json: 1500 ms as '1s'; evidence
/// c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0: '700ms').
pub fn timed_out(limit: Duration) -> String {
    let shown = match limit.as_millis() {
        ms if ms < 1000 => format!("{ms}ms"),
        _ => duration(limit),
    };
    format!("Command timed out after {shown}")
}

/// The result text of a command that succeeded, from what it printed: without its leading blank
/// lines and trailing whitespace, or the no-output text.
pub fn success_text(output: &str) -> String {
    match visible(output) {
        "" => NO_OUTPUT.to_owned(),
        text => text.to_owned(),
    }
}

/// What a success's result keeps of `output`: no leading blank lines and no trailing whitespace.
pub fn visible(output: &str) -> &str {
    without_leading_blank_lines(output).trim_end()
}

/// `text` from the line after its last blank line before the first visible character: the
/// leading whitespace up to its last line break goes, the indentation of the first line stays.
fn without_leading_blank_lines(text: &str) -> &str {
    let leading = text.len() - text.trim_start().len();
    match text[..leading].rfind('\n') {
        Some(at) => &text[at + 1..],
        None => text,
    }
}

/// What is kept of a longer `output`, or of one that no file holds: its first [`OUTPUT_LIMIT`]
/// characters.
pub fn head(output: &str) -> &str {
    utf16_prefix(output, OUTPUT_LIMIT)
}

/// The output of a command stopped at its `limit`: the line that says so, then the [`head`] of
/// what it printed.
pub fn stopped_output(limit: Duration, output: &str) -> String {
    match head(output) {
        "" => timed_out(limit),
        output => format!("{}\n{output}", timed_out(limit)),
    }
}

/// The `text` of a success too long to send whole that could not be saved: its [`head`] and
/// Ryuzi's own line (ADR 0025) that the rest is gone.
pub fn unsaved(text: &str) -> String {
    format!(
        "{}\n\n[The output is cut here. It was too long to send whole and could not be saved to a \
         file.]",
        head(text)
    )
}

/// Whether a success's text is too long to send whole.
pub fn too_long(text: &str) -> bool {
    utf16_len(text) > OUTPUT_LIMIT
}

/// The result text of a command that failed with exit code `code`: the exit code's line, then what
/// it printed, cut to the output limit ([`head`]) and without its trailing whitespace, or the
/// no-output line, with its middle cut ([`cut_middle`]).
pub fn failure_text(code: i32, output: &str) -> String {
    failure(code, head(output))
}

/// The result text of a command ended at its timeout `limit`: a failure's with exit code 143, for
/// its [`stopped_output`].
pub fn stopped_text(limit: Duration, output: &str) -> String {
    failure(143, &stopped_output(limit, output))
}

fn failure(code: i32, output: &str) -> String {
    let text = match output.trim_end() {
        "" => format!("Exit code {code}\n\n\n(Bash returned no output)"),
        output => format!("Exit code {code}\n{output}"),
    };
    cut_middle(text)
}

/// The record of `command`, which ran and did not fail: what `run` printed up to the limit, without
/// its trailing line breaks, and the file that holds the whole output, with its size in bytes, when
/// the result names one (fixtures/extensions/bash-long-output-hook-print.json, hook-end). A stream
/// record and a PostToolUse hook's input both give it. Standard output and standard error are one
/// stream, which the comparator reports as stdout (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765,
/// batch b0: they interleave in the order written; no fixture records it yet).
pub fn ran_record(command: &str, run: &super::ShellRun) -> Value {
    let mut record = serde_json::json!({
        "stdout": head(&run.output).trim_end_matches(['\n', '\r']),
        "stderr": "",
        "interrupted": run.interrupted,
        "isImage": false,
        "noOutputExpected": no_output_expected(command),
    });
    if let Some((file, bytes)) = &run.saved {
        record["persistedOutputPath"] = serde_json::json!(file);
        record["persistedOutputSize"] = Value::from(*bytes);
    }
    // fixtures/extensions/bash-file-diff-print.json.
    if let Some(diff) = &run.diff {
        record["bashEditDiff"] = diff.record();
    }
    record
}

/// `text`, or, when it is longer than [`CUT_KEEPS`] and [`CUT_SLACK`], its first and last halves
/// of [`CUT_KEEPS`] around a line naming how many characters were cut (evidence
/// c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0; chunk-48dbct1s.js `Mb`).
pub(crate) fn cut_middle(text: String) -> String {
    let length = utf16_len(&text);
    if length <= CUT_KEEPS + CUT_SLACK {
        return text;
    }
    let head = utf16_prefix(&text, CUT_KEEPS / 2);
    let tail = utf16_suffix(&text, CUT_KEEPS - CUT_KEEPS / 2);
    format!(
        "{head}\n\n... [{} characters truncated] ...\n\n{tail}",
        length - CUT_KEEPS
    )
}

/// The tags around the text of a saved output.
const PERSISTED: &str = "<persisted-output>";
const PERSISTED_END: &str = "</persisted-output>";

/// The result of a success too long to send whole, whose whole output was saved at `path`: its
/// `size`, in bytes for a command's, and a preview of `text`, what of it is held: the first 2000
/// characters, cut at the last line break after the first 1000 of them (fixtures/authorization/bash-failures-print.json, the 40000-line case).
pub fn persisted(path: &Path, size: usize, text: &str) -> String {
    let (preview, more) = match utf16_len(text) <= PREVIEW {
        true => (text, false),
        false => {
            let first = utf16_prefix(text, PREVIEW);
            let cut = first
                .rfind('\n')
                .filter(|at| utf16_len(&first[..*at]) > PREVIEW / 2)
                .map_or(first, |at| &first[..at]);
            (cut, true)
        }
    };
    let end = if more { "\n...\n" } else { "\n" };
    format!(
        "{PERSISTED}\nOutput too large ({}). Full output saved to: {}\n\nPreview (first \
         2KB):\n{preview}{end}{PERSISTED_END}",
        self::size(size),
        path.display()
    )
}

/// A size in the comparator's units: bytes under 1 KB, else KB, MB or GB with one decimal, a
/// whole number without it ('29.3KB' for 30001, '223.5KB' for 228894).
pub fn size(bytes: usize) -> String {
    let one_decimal = |value: f64| {
        let text = format!("{value:.1}");
        text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
    };
    let kb = bytes as f64 / 1024.0;
    if kb < 1.0 {
        return format!("{bytes} bytes");
    }
    if kb < 1024.0 {
        return format!("{}KB", one_decimal(kb));
    }
    let mb = kb / 1024.0;
    if mb < 1024.0 {
        return format!("{}MB", one_decimal(mb));
    }
    format!("{}GB", one_decimal(mb / 1024.0))
}

/// The result of a command started in the background as `id`, its output going to `file`: what
/// print mode says of the notification to come, or the interactive shell's words
/// (fixtures/authorization/bash-failures-print.json, bash-failures-120x40.json).
pub fn started(id: &str, file: &Path, interactive: bool) -> String {
    let after = match interactive {
        false => {
            "You will be notified when it completes. To check interim output, use Read on that \
             file path."
        }
        true => {
            "You will be notified when it completes \u{2014} do not poll that file or sleep while \
             waiting. Read the file only if the user asks for progress, or if you need a line it \
             prints before you can go on, such as a server's ready line or port."
        }
    };
    format!(
        "Command running in background with ID: {id}. Output is being written to: {}. {after}",
        file.display()
    )
}

/// A shell exit code is always in 0..=255. A deadline is a stop that still
/// sends a notification, unlike a TaskStop call.
pub const BACKGROUND_TIMEOUT: i32 = -1;

/// What the notification of a command stopped at its background limit says after its summary:
/// whether to start it again, and to report the stop. Ryuzi's own words (ADR 0025) for the
/// comparator's note (its timeout-stream-json recording, the third request).
pub const DEADLINE_NOTE: &str = "If the work still needs this command, run it in the background \
                                 again with a longer timeout; if it already had the longest \
                                 timeout allowed, do not run it again. Either way, say that it \
                                 was stopped.";

/// Print mode's background limit is independent of the foreground timeout.
/// The recorded Bash offer gives a ten minute default and a two hour maximum.
pub fn background_timeout(requested: Option<&Value>) -> Duration {
    let ms = requested.and_then(Value::as_f64).filter(|n| *n >= 0.0);
    Duration::from_millis(ms.unwrap_or(600_000.0).min(7_200_000.0) as u64)
}

/// How a background command described as `description` ended, as its notification's summary and
/// the shell's row say it: completed with exit code 0, or failed with another
/// (fixtures/authorization/bash-failures-print.json and bash-failures-120x40.json; evidence
/// c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0, for a failure).
pub fn summary(description: &str, code: i32) -> String {
    match code {
        BACKGROUND_TIMEOUT => format!("Background command \"{description}\" was stopped after reaching its background time limit"),
        0 => format!("Background command \"{description}\" completed (exit code 0)"),
        code => format!("Background command \"{description}\" failed with exit code {code}"),
    }
}

/// What a background command's notification says before its task: that Ryuzi sent it and that
/// it is no user input. Ryuzi's own words (ADR 0025's prose); the comparator's longer reminder
/// (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0) is not copied while the owner has not
/// classed it as a short functional message (a clearance record, registerNotes.notificationReminder).
pub const NOTICE: &str = "A background command ended. Ryuzi sent this notice on its own: no \
                          user wrote it, and it neither answers a question nor approves anything.";

/// What a monitor's event says before its task, in the place of [`NOTICE`]: Ryuzi's own words,
/// as those are.
const EVENT_NOTICE: &str = "A monitor sent an event. Ryuzi sent this notice on its own: no user \
                            wrote it, and it neither answers a question nor approves anything.";

/// What a background task's end tells the model: the `sentence` that says what ended, [`NOTICE`]
/// for a command, then the comparator's <task-notification> with the task, the call that started
/// it, its output file, its `status` and its `summary`
/// (fixtures/authorization/bash-failures-print.json, the third request;
/// bash-failures-120x40.json, expected.notification), and after the summary the lines `after`:
/// the event a monitor's end carries (fixtures/background/bg-monitor-print.json,
/// expected.notifications[3], has none), or a sub-agent's note, result and usage. A Turn still
/// running carries it as it is, a system message (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa,
/// o19); otherwise it is the prompt of a Turn of its own, as a system reminder
/// ([`notification`]). A task that no call started, /subtask's fork, names no call
/// (fixtures/background/subtask-command-120x40.json, notified).
pub fn notice(
    sentence: &str,
    task: &str,
    call: &str,
    file: &Path,
    status: &str,
    summary: &str,
    after: &[String],
) -> String {
    let after: String = after.iter().map(|line| format!("\n{line}")).collect();
    let call = match call {
        "" => String::new(),
        call => format!("\n<tool-use-id>{call}</tool-use-id>"),
    };
    format!(
        "{sentence}\n\n<task-notification>\n<task-id>{task}</task-id>{call}\n<output-file>{}\
         </output-file>\n<status>{status}</status>\n<summary>{summary}</summary>{after}\n\
         </task-notification>",
        file.display()
    )
}

/// What an event of monitor `task` tells the model: [`EVENT_NOTICE`], then the comparator's
/// <task-notification> with the task, the event's `summary` and the `event` itself
/// (fixtures/background/bg-monitor-print.json, expected.notifications[0]). It is carried as a
/// background command's [`notice`] is.
pub fn event_notice(task: &str, summary: &str, event: &str) -> String {
    format!(
        "{EVENT_NOTICE}\n\n<task-notification>\n<task-id>{task}</task-id>\n<summary>{summary}\
         </summary>\n<event>{event}</event>\n</task-notification>"
    )
}

/// How a background command that ended by itself with exit code `code` ended, as its
/// notification's status names it: completed with 0, failed with another.
pub fn status(code: i32) -> &'static str {
    match code {
        BACKGROUND_TIMEOUT => "killed",
        0 => "completed",
        _ => "failed",
    }
}

/// What a Bash call that started `command` in the background as `id`, its output going to
/// `file`, gives besides its result text: the shell result's object with nothing printed yet, the
/// task's ID and its output file, in the recorded order
/// (fixtures/background/bg-start-1-print.json, expected.toolUseResult).
pub fn background_record(id: &str, file: &Path, command: &str) -> Value {
    serde_json::json!({
        "stdout": "",
        "stderr": "",
        "interrupted": false,
        "isImage": false,
        "noOutputExpected": no_output_expected(command),
        "backgroundTaskId": id,
        "backgroundOutputPath": file.display().to_string(),
    })
}

/// What a Bash call whose command print mode moved to the background at its `timeout_ms` gives
/// besides its result text: the start's object with what the command printed until then,
/// `output` ([`so_far`]), and that timeout last (fixtures/background/bg-switch-auto-print.json,
/// stdout.userRecords).
pub fn moved_record(id: &str, file: &Path, command: &str, output: &str, timeout_ms: u64) -> Value {
    let mut record = background_record(id, file, command);
    record["stdout"] = Value::from(output);
    record["timedOutAfterMs"] = Value::from(timeout_ms);
    record
}

/// The prompt a background command's [`notice`] sends when no Turn runs: a system reminder.
pub fn notification(notice: &str) -> String {
    reminder(notice)
}

/// The summary of a background command's notification `prompt`, of a monitor's event or of a
/// background sub-agent's end, which a reopened transcript shows in the prompt's place; none for
/// any other prompt.
pub fn summary_of(prompt: &str) -> Option<&str> {
    let rest = prompt.strip_prefix("<system-reminder>\n")?;
    let rest = [
        NOTICE,
        EVENT_NOTICE,
        super::agent::NOTICE,
        super::workflow::NOTICE,
        super::workflow::unfinished::NOTICE,
        super::mcp_task::NOTICE,
        super::left_behind::NOTICE,
    ]
    .into_iter()
    .find_map(|sentence| rest.strip_prefix(sentence))?
    .strip_prefix("\n\n<task-notification>\n")?;
    element(rest, "summary")
}

/// What the monitor's event that the notification `prompt` tells of says, or none when it tells
/// of something else.
pub fn event_of(prompt: &str) -> Option<&str> {
    let rest = prompt.strip_prefix("<system-reminder>\n")?;
    element(rest.strip_prefix(EVENT_NOTICE)?, "event")
}

fn element<'a>(notice: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = notice.split_once(&format!("<{name}>"))?;
    Some(rest.split_once(&format!("</{name}>"))?.0)
}

/// TaskStop, which ends a background task of the running Session: a command, a monitor, a
/// sub-agent or a workflow. The comparator's name and input schema, `shell_id` its deprecated
/// spelling of `task_id` (fixtures/context/bg-select-print.json, expected.definitions.TaskStop;
/// no member is required), with Ryuzi's own descriptions, whose texts the fixtures do not record.
pub const STOP: super::ToolSpec = super::ToolSpec {
    name: "TaskStop",
    description: "Stops a background task of this session that is still running: a command, a \
                  monitor, a sub-agent or a workflow. Give the task ID that the result of the \
                  call that started it named.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"task_id":{"description":"The ID of the background task to stop, as the result of the call that started it named it","type":"string"},"shell_id":{"description":"Deprecated: use task_id instead","type":"string"}},"additionalProperties":false}"#,
};

/// The task a TaskStop `input` names: its `task_id`, or else its `shell_id`. An input that names
/// none, or names an empty one, gets the comparator's error text
/// (fixtures/background/background-task-stop-print.json, bs-stop-empty); one the schema refuses,
/// a member it does not name or one that is no string, gets none.
pub fn stop_target(input: &serde_json::Map<String, Value>) -> Result<&str, Option<&'static str>> {
    if input
        .iter()
        .any(|(key, value)| !matches!(key.as_str(), "task_id" | "shell_id") || !value.is_string())
    {
        return Err(None);
    }
    ["task_id", "shell_id"]
        .into_iter()
        .find_map(|key| input.get(key).and_then(Value::as_str))
        .filter(|id| !id.is_empty())
        .ok_or(Some(NO_ID))
}

/// The error a TaskStop input that names no task gets.
const NO_ID: &str = "Missing required parameter: task_id";

/// The error a TaskStop call gets whose `id` names no background command the Session holds: one
/// it never started, one that ended, or one it stopped already
/// (fixtures/background/bg-unknown-stop-print.json, bk-stop-ended-print.json).
pub fn no_task(id: &str) -> String {
    format!("No task found with ID: {id}")
}

/// The result of a TaskStop call that stopped the background command `id`, which ran `command`:
/// a JSON object as text (fixtures/background/bk-stop-print.json, the fourth request).
pub fn stopped(id: &str, command: &str) -> String {
    serde_json::json!({
        "message": format!("Successfully stopped task: {id} ({command})"),
        "task_id": id,
        "task_type": "local_bash",
        "command": command,
    })
    .to_string()
}

/// What a Session's journal keeps of a TaskStop result `content`: the stopped command's object,
/// or one of TaskStop's own errors as its text after `Error: `, without the error's tags
/// (fixtures/background/bk-stop-print.json, bg-unknown-stop-print.json and
/// background-task-stop-print.json, the journals). Any other result keeps none, as before.
pub fn stop_record(content: &str, ran: bool) -> Option<Value> {
    if ran {
        return serde_json::from_str(content).ok().filter(Value::is_object);
    }
    let text = content
        .strip_prefix("<tool_use_error>")?
        .strip_suffix("</tool_use_error>")?;
    (text.starts_with(&no_task("")) || text == NO_ID)
        .then(|| Value::String(format!("Error: {text}")))
}

/// What a command the user ran in the composer's shell mode ended with: what it printed, no more
/// than is sent, and its exit code; the preview of a success too long to send whole
/// ([`shell_preview`]); the text of its move to the background, an interrupt, or why it could not
/// start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserCommand {
    Ran { output: String, code: i32 },
    Saved(String),
    Moved(String),
    Interrupted,
    Failed(String),
}

/// What opens the blocks of a command the user ran in shell mode when no request answers it at
/// once (respondToBashCommands off, an interrupt, a move to the background). The tags are the
/// comparator's functional markers (fixtures/terminal/composer-shell-tab-and-silent-120x40.json,
/// silent); the words between them are Ryuzi's own (ADR 0025). The line break joins it to the
/// command's block.
pub const LOCAL_CAVEAT: &str = "<local-command-caveat>The user typed the command below in \
                                Ryuzi's shell mode, and Ryuzi ran it directly: it is no request \
                                for you to act on. Its output was shown straight to the user. \
                                It stays here as context for the later messages.\
                                </local-command-caveat>\n";

/// The block of a command the user ran in shell mode, as the comparator sends it: the command as
/// typed, then the line break that joins it to its output's block
/// (fixtures/terminal/composer-shell-mode-120x40.json, cx-bang).
pub fn shell_input(command: &str) -> String {
    format!("<bash-input>{command}</bash-input>\n")
}

/// The block of what a command the user ran in shell mode printed, `&`, `<` and `>` escaped: on
/// exit code 0 as its standard output, without leading blank lines and trailing whitespace; on
/// any other code as its standard error, whole (fixtures/terminal/composer-shell-exit-code-120x40
/// .json, composer-shell-escape-120x40.json). Ryuzi's shell gives one stream.
pub fn shell_output(output: &str, code: i32) -> String {
    match code {
        0 => shell_streams(visible(output), ""),
        _ => shell_streams("", output),
    }
}

/// The [`persisted`] text of a success as shell mode sends it: unescaped, so that a backslash after
/// each `<` and before each `>` of the preview keeps the output from closing or opening a tag, and
/// Ryuzi's own sentence (ADR 0025) says so where there is one
/// (fixtures/terminal/shell-mode-long-output-120x40.json, shell-end and shell-marks).
pub fn shell_preview(persisted: &str) -> String {
    let inner = persisted
        .strip_prefix(PERSISTED)
        .and_then(|text| text.strip_suffix(PERSISTED_END))
        .unwrap_or(persisted);
    let marked = inner.replace('<', "<\\").replace('>', "\\>");
    let note = match marked == inner {
        true => "",
        false => {
            "Ryuzi put a backslash after each opening and before each closing angle bracket of this \
             preview. Neither the output nor the saved file has those backslashes.\n"
        }
    };
    format!("{PERSISTED}{marked}{note}{PERSISTED_END}")
}

/// The block of a success whose output was saved: its `preview` ([`shell_preview`]) as it is.
pub fn shell_saved(preview: &str) -> String {
    format!("<bash-stdout>{preview}</bash-stdout><bash-stderr></bash-stderr>")
}

/// A `preview` ([`shell_preview`]) as the shell shows it, without its tags.
pub fn shown_preview(preview: &str) -> &str {
    let text = preview.strip_prefix(PERSISTED).unwrap_or(preview);
    text.strip_suffix(PERSISTED_END).unwrap_or(text)
}

/// The block of a command the user moved to the background: the move's text as its output
/// (fixtures/terminal/composer-shell-background-120x40.json, block 3).
pub fn shell_moved(text: &str) -> String {
    shell_streams(text, "")
}

/// The block of a command that could not start: why, as its standard error.
pub fn shell_failed(why: &str) -> String {
    format!("<bash-stderr>{}</bash-stderr>", escaped(why))
}

/// The command the user ran in shell mode and what it ended with, from the `blocks` of its prompt:
/// that of [`shell_input`] and that of [`shell_output`], [`shell_saved`] or [`shell_failed`], which
/// says of an exit code only whether it was 0.
pub fn user_command(blocks: &[Content]) -> Option<(String, UserCommand)> {
    let [.., Content::Text(input), Content::Text(output)] = blocks else {
        return None;
    };
    let command = input
        .strip_prefix("<bash-input>")?
        .strip_suffix("</bash-input>\n")?;
    let errors = output.strip_suffix("</bash-stderr>")?;
    let ended = match errors.strip_prefix("<bash-stderr>") {
        Some(why) => UserCommand::Failed(super::monitor::unescape(why)),
        None => {
            let streams = errors.strip_prefix("<bash-stdout>")?;
            match streams.split_once("</bash-stdout><bash-stderr>")? {
                (preview, "") if preview.starts_with(PERSISTED) => {
                    UserCommand::Saved(preview.to_owned())
                }
                (output, "") => UserCommand::Ran {
                    output: super::monitor::unescape(output),
                    code: 0,
                },
                (_, errors) => UserCommand::Ran {
                    output: super::monitor::unescape(errors),
                    code: 1,
                },
            }
        }
    };
    Some((command.to_owned(), ended))
}

fn shell_streams(stdout: &str, stderr: &str) -> String {
    format!(
        "<bash-stdout>{}</bash-stdout><bash-stderr>{}</bash-stderr>",
        escaped(stdout),
        escaped(stderr)
    )
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The length of `text` in UTF-16 code units, as the comparator's strings count it.
pub(crate) fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The longest start of `text` of at most `units` UTF-16 code units, no character split.
pub(crate) fn utf16_prefix(text: &str, units: usize) -> &str {
    let mut counted = 0;
    for (at, c) in text.char_indices() {
        counted += c.len_utf16();
        if counted > units {
            return &text[..at];
        }
    }
    text
}

/// The longest end of `text` of at most `units` UTF-16 code units, no character split.
pub(crate) fn utf16_suffix(text: &str, units: usize) -> &str {
    let mut counted = 0;
    for (at, c) in text.char_indices().rev() {
        counted += c.len_utf16();
        if counted > units {
            return &text[at + c.len_utf8()..];
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_shell_mode_command_sends_a_success_as_stdout_and_a_failure_as_stderr() {
        assert_eq!(
            shell_output("\n\nLINE_1\r\nLINE_2\r\n", 0),
            "<bash-stdout>LINE_1\r\nLINE_2</bash-stdout><bash-stderr></bash-stderr>"
        );
        assert_eq!(
            shell_output("  File \"<string>\" & more\r\n", 1),
            "<bash-stdout></bash-stdout><bash-stderr>  File \"&lt;string&gt;\" &amp; more\r\n\
             </bash-stderr>"
        );
        assert_eq!(shell_input("echo a"), "<bash-input>echo a</bash-input>\n");
    }

    #[test]
    fn a_shell_mode_commands_blocks_give_it_back() {
        let ran = |output: &str, code| UserCommand::Ran {
            output: output.into(),
            code,
        };
        let path = Path::new("out.txt");
        let preview = shell_preview(&persisted(path, 30, "a <b>\n</bash-stdout>"));
        for (output, ended) in [
            (shell_output("a & <b>\n\nc\n", 0), ran("a & <b>\n\nc", 0)),
            (shell_output("&lt;\n", 3), ran("&lt;\n", 1)),
            (shell_output("", 0), ran("", 0)),
            (shell_saved(&preview), UserCommand::Saved(preview)),
            (
                shell_failed("No <shell>."),
                UserCommand::Failed("No <shell>.".into()),
            ),
        ] {
            let blocks = [shell_input("cat <in"), output.clone()].map(Content::Text);
            assert_eq!(
                user_command(&blocks),
                Some(("cat <in".into(), ended)),
                "{output}"
            );
        }
        let typed = ["<bash-input>x", "y"].map(|text| Content::Text(text.into()));
        assert_eq!(user_command(&typed), None);
        assert_eq!(user_command(&typed[1..]), None);
    }

    /// Only the preview is marked: the tags and the output that no bracket is in stay.
    #[test]
    fn a_saved_outputs_preview_in_shell_mode_cannot_close_its_block() {
        let path = Path::new("out.txt");
        let text = "</bash-stdout> & a\n";
        let marked = shell_preview(&persisted(path, text.len(), text));
        let begin = "<persisted-output>\nOutput too large (19 bytes). Full output saved to: \
                     out.txt\n\nPreview (first 2KB):\n<\\/bash-stdout\\> & a\n\n";
        let note = marked.strip_prefix(begin).unwrap();
        let note = note.strip_suffix("\n</persisted-output>").unwrap();
        assert!(note.starts_with("Ryuzi put a backslash"), "{note}");
        assert_eq!(note.lines().count(), 1);
        assert_eq!(
            shown_preview(&marked).lines().nth(1).unwrap(),
            "Output too large (19 bytes). Full output saved to: out.txt"
        );
        let plain = persisted(path, 5, "a & b");
        assert_eq!(shell_preview(&plain), plain);
        assert_eq!(
            shell_saved(&plain),
            format!("<bash-stdout>{plain}</bash-stdout><bash-stderr></bash-stderr>")
        );
    }

    #[test]
    fn a_stopped_commands_output_follows_the_timeouts_line_up_to_the_limit() {
        let limit = Duration::from_secs(3);
        let x = "x".repeat(OUTPUT_LIMIT);
        let line = "Command timed out after 3s";
        assert_eq!(stopped_output(limit, ""), line);
        assert_eq!(stopped_output(limit, &x), format!("{line}\n{x}"));
        assert_eq!(
            stopped_output(limit, &(x.clone() + "y")),
            format!("{line}\n{x}")
        );
    }

    fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        move |name| {
            vars.iter()
                .find(|(other, _)| other == name)
                .map(|(_, value)| value.clone())
        }
    }

    /// Evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch s: a shell ended by INT, TERM, KILL
    /// or HUP is a success on the comparator, and `exit 130`, `exit 137`, `exit 143` and
    /// `exit 144` keep their code.
    #[test]
    fn an_exit_status_keeps_its_low_8_bits() {
        for signal in [1, 2, 9, 15] {
            assert_eq!(exit_code(signal * 256), 0, "signal {signal}");
        }
        for code in [0, 1, 3, 127, 130, 137, 143, 144, 255] {
            assert_eq!(exit_code(code), code);
        }
        assert_eq!(exit_code(257), 1);
        assert_eq!(exit_code(-1), 255);
    }

    #[test]
    fn no_output_is_expected_only_when_every_part_is_a_quiet_command() {
        for name in [
            "mv", "cp", "rm", "mkdir", "rmdir", "chmod", "chown", "chgrp", "touch", "ln", "cd",
            "export", "unset", "wait",
        ] {
            assert!(no_output_expected(&format!("{name} a")), "{name}");
            assert!(no_output_expected(name), "{name}");
        }
        for command in [
            "mkdir a && touch b",
            "cd x || rm y",
            "mkdir a\ntouch b",
            "cp a b | mv c d",
        ] {
            assert!(no_output_expected(command), "{command}");
        }
        for command in [
            "true",
            ":",
            "echo x",
            "mkdir a && echo b",
            "cd x; ls",
            "",
            "  ",
            "/bin/mkdir a",
            "MKDIR a",
            "mkdirs a",
        ] {
            assert!(!no_output_expected(command), "{command:?}");
        }
    }

    #[test]
    fn a_timeout_is_cut_to_the_maximum() {
        let default = Timeouts::from_env(env(&[]));
        assert_eq!(default, Timeouts::default());
        assert_eq!(
            default.of(Some(&Value::from(700_000))),
            Duration::from_millis(600_000)
        );
        assert_eq!(default.of(None), Duration::from_millis(120_000));
        assert_eq!(
            default.of(Some(&Value::from(1500))),
            Duration::from_millis(1500)
        );
        // bash-process-control-print.json, case 3: 5000 ms cut to BASH_MAX_TIMEOUT_MS.
        let clamped = Timeouts::from_env(env(&[
            ("BASH_DEFAULT_TIMEOUT_MS", "1000"),
            ("BASH_MAX_TIMEOUT_MS", "2000"),
        ]));
        assert_eq!(clamped.of(Some(&Value::from(5000))), Duration::from_secs(2));
        assert_eq!(clamped.of(None), Duration::from_secs(1));
        // The maximum is never below the default, and values read as parseInt reads them.
        let low = Timeouts::from_env(env(&[
            ("BASH_DEFAULT_TIMEOUT_MS", " 3000ms"),
            ("BASH_MAX_TIMEOUT_MS", "2000"),
        ]));
        assert_eq!(
            low,
            Timeouts {
                default_ms: 3000,
                max_ms: 3000
            }
        );
        let unset = Timeouts::from_env(env(&[
            ("BASH_DEFAULT_TIMEOUT_MS", "-5"),
            ("BASH_MAX_TIMEOUT_MS", "0"),
        ]));
        assert_eq!(unset, Timeouts::default());
        let long = Timeouts::from_env(env(&[("BASH_DEFAULT_TIMEOUT_MS", "900000")]));
        assert_eq!(long.max_ms, 900_000);
    }

    #[test]
    fn a_long_first_sleep_is_blocked_unless_it_runs_in_the_background() {
        let tail = ". To wait for a condition, use Monitor with an until-loop (e.g. `until \
                    <check>; do sleep 2; done`). To wait for a command you started, use \
                    run_in_background: true. Do not chain shorter sleeps to work around this \
                    block.";
        assert_eq!(
            blocked("sleep 25"),
            Some(format!("Blocked: standalone sleep 25{tail}"))
        );
        assert_eq!(
            blocked("sleep 25; echo c08-after"),
            Some(format!(
                "Blocked: sleep 25 followed by: echo c08-after{tail}"
            ))
        );
        assert_eq!(
            blocked("sleep 30.5"),
            Some(format!("Blocked: standalone sleep 30.5{tail}"))
        );
        assert_eq!(blocked("sleep 24.5 && echo c08-short"), None);
        assert_eq!(blocked("echo x; sleep 30"), None);
        assert_eq!(blocked("sleep 1m"), None);
        assert_eq!(blocked("sleeper 30"), None);
        assert_eq!(sleep_seconds("sleep 25."), Some(25.0));
    }

    #[test]
    fn exit_code_1_of_a_search_is_a_success() {
        assert!(!is_error("grep zzz /dev/null", 1));
        assert!(!is_error("test -f nothing-here", 1));
        assert!(!is_error("LC_ALL=C grep x y", 1));
        assert!(!is_error("cd src && git diff --quiet", 1));
        assert!(is_error("grep zzz /dev/null", 2));
        assert!(is_error("git status", 1));
        assert!(is_error("echo c08-out; echo c08-err >&2; exit 3", 3));
        assert!(!is_error("exit 0", 0));
    }

    #[test]
    fn a_failed_commands_text_keeps_its_leading_lines_and_is_cut_in_the_middle() {
        assert_eq!(
            failure_text(3, "c08-out\nc08-err\n"),
            "Exit code 3\nc08-out\nc08-err"
        );
        assert_eq!(failure_text(1, "\n\nx\ny\n"), "Exit code 1\n\n\nx\ny");
        assert_eq!(
            failure_text(4, ""),
            "Exit code 4\n\n\n(Bash returned no output)"
        );
        // Evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0: 11000 characters stay whole,
        // 12000 keep 5000 at each end.
        assert_eq!(failure_text(2, &"x".repeat(11_000)).len(), 11_012);
        let cut = failure_text(2, &"x".repeat(12_000));
        let marker = "\n\n... [2012 characters truncated] ...\n\n";
        assert_eq!(cut.len(), 10_000 + marker.len());
        assert_eq!(cut.find(marker), Some(5000));
        assert!(cut.starts_with("Exit code 2\nxxx"));
        // Past the output limit the output is cut to it first.
        let long = failure_text(2, &"x".repeat(30_001));
        assert!(long.contains("\n\n... [20012 characters truncated] ...\n\n"));
    }

    #[test]
    fn large_output_is_saved_with_a_preview() {
        let file = PathBuf::from(r"D:\p\tool-results\abc.txt");
        let x = "x".repeat(30_001);
        assert!(too_long(&x));
        assert!(!too_long(&x[1..]));
        assert_eq!(
            persisted(&file, x.len(), &x),
            format!(
                "<persisted-output>\nOutput too large (29.3KB). Full output saved to: \
                 D:\\p\\tool-results\\abc.txt\n\nPreview (first 2KB):\n{}\n...\n\
                 </persisted-output>",
                "x".repeat(2000)
            )
        );
        // The 40000-line case: the preview ends at line 527, the last line break of the first
        // 2000 characters.
        let lines: String = (1..=40_000).map(|n| format!("{n}\n")).collect();
        let text = success_text(&lines);
        let preview: String = (1..=527).map(|n| format!("{n}\n")).collect();
        assert_eq!(
            persisted(&file, lines.len(), &text),
            format!(
                "<persisted-output>\nOutput too large (223.5KB). Full output saved to: \
                 D:\\p\\tool-results\\abc.txt\n\nPreview (first 2KB):\n{preview}...\n\
                 </persisted-output>"
            )
        );
    }

    /// Both sides of the bound, and what no recording holds, by the source's rule
    /// (chunk-apeq4vjx.js, `Ixr`): a last line longer than the bound keeps its end.
    #[test]
    fn a_moved_commands_long_output_keeps_its_last_whole_lines() {
        let file = Path::new("b1.output");
        let omitted = "[\u{2026} earlier output omitted; full output: b1.output]";
        let x = "x".repeat(2_000);
        assert_eq!(so_far(&x, file), x);
        assert_eq!(so_far(&format!("a{x}"), file), format!("{omitted}\n{x}"));
        assert_eq!(
            so_far(&format!("a{x}\n"), file),
            format!("{omitted}\n{}", &x[1..])
        );
        let lines = format!("{x}\n\nlast one\nlast two\n");
        assert_eq!(
            so_far(&lines, file),
            format!("{omitted}\nlast one\nlast two")
        );
        assert_eq!(so_far("\n", file), "");
    }

    #[test]
    fn sizes_read_as_the_comparator_writes_them() {
        assert_eq!(size(500), "500 bytes");
        assert_eq!(size(1024), "1KB");
        assert_eq!(size(30_001), "29.3KB");
        assert_eq!(size(228_894), "223.5KB");
        assert_eq!(size(3 * 1024 * 1024), "3MB");
    }

    #[test]
    fn timeouts_read_in_milliseconds_or_seconds() {
        assert_eq!(
            timed_out(Duration::from_millis(700)),
            "Command timed out after 700ms"
        );
        assert_eq!(
            timed_out(Duration::from_millis(1500)),
            "Command timed out after 1s"
        );
        assert_eq!(
            timed_out(Duration::from_secs(2)),
            "Command timed out after 2s"
        );
    }

    #[test]
    fn a_background_command_notifies_with_its_end() {
        let file = PathBuf::from(r"D:\t\ryuzi\0123456789abcdef\s\tasks\b1.output");
        let completed = summary("Wait", 0);
        assert_eq!(
            completed,
            "Background command \"Wait\" completed (exit code 0)"
        );
        let within = notice(NOTICE, "b1", "toolu_1", &file, status(0), &completed, &[]);
        assert_eq!(
            within,
            format!(
                "{NOTICE}\n\n<task-notification>\n<task-id>b1</task-id>\n<tool-use-id>toolu_1\
                 </tool-use-id>\n<output-file>{}</output-file>\n<status>completed</status>\n\
                 <summary>Background command \"Wait\" completed (exit code 0)</summary>\n\
                 </task-notification>",
                file.display()
            )
        );
        let done = notification(&within);
        assert_eq!(
            done,
            format!("<system-reminder>\n{within}\n</system-reminder>")
        );
        assert_eq!(summary_of(&done), Some(completed.as_str()));
        assert_eq!(summary_of(&within), None);
        let failed_summary = summary("Fail in the background", 3);
        let failed = notice(
            NOTICE,
            "b1",
            "toolu_1",
            &file,
            status(3),
            &failed_summary,
            &[],
        );
        let failed = notification(&failed);
        assert!(failed.contains(
            "<status>failed</status>\n<summary>Background command \"Fail in the background\" \
             failed with exit code 3</summary>\n</task-notification>\n</system-reminder>"
        ));
        assert_eq!(summary_of(&failed), Some(failed_summary.as_str()));
        assert_eq!(summary_of("Run the background command."), None);
        assert_eq!(summary_of("<summary>typed</summary>"), None);
        // A monitor's end carries the lines that waited, and each of its events is a notice of
        // its own (fixtures/background/bg-monitor-print.json, expected.notifications).
        let ended = notice(
            NOTICE,
            "b1",
            "toolu_1",
            &file,
            status(0),
            "Monitor \"m\" stream ended",
            &["<event>X</event>".to_owned()],
        );
        assert!(ended.ends_with(
            "<summary>Monitor \"m\" stream ended</summary>\n<event>X</event>\n\
             </task-notification>"
        ));
        let event = event_notice("b1", "Monitor event: \"m\"", "MON_1");
        assert_eq!(
            event,
            format!(
                "{EVENT_NOTICE}\n\n<task-notification>\n<task-id>b1</task-id>\n<summary>Monitor \
                 event: \"m\"</summary>\n<event>MON_1</event>\n</task-notification>"
            )
        );
        assert_eq!(
            summary_of(&notification(&event)),
            Some("Monitor event: \"m\"")
        );
        assert_eq!(event_of(&notification(&event)), Some("MON_1"));
        assert_eq!(event_of(&notification(&ended)), None);
        assert_eq!(event_of(&event), None);
        let agent = notice(
            super::super::agent::NOTICE,
            "a0123456789abcdef",
            "toolu_1",
            &file,
            "completed",
            "Agent \"x\" finished",
            &["<result>done</result>".to_owned()],
        );
        assert_eq!(
            summary_of(&notification(&agent)),
            Some("Agent \"x\" finished")
        );
        assert!(started("b1", &file, false).ends_with("use Read on that file path."));
        assert!(started("b1", &file, true).ends_with("such as a server's ready line or port."));
    }

    /// TaskStop's schema has the recorded members, types and keys, with no required member
    /// (fixtures/context/bg-select-print.json); its answers and journal values are the recorded
    /// ones (fixtures/background/bk-stop-print.json, bg-unknown-stop-print.json,
    /// background-task-stop-print.json).
    #[test]
    fn task_stop_has_the_recorded_schema_and_answers() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/context/bg-select-print.json"
        ))
        .unwrap();
        let recorded = &recorded["expected"]["definitions"]["TaskStop"]["input_schema"];
        let schema: Value = serde_json::from_str(STOP.schema).unwrap();
        let keys = |value: &Value| {
            value
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&schema), keys(recorded));
        assert_eq!(schema["$schema"], recorded["$schema"]);
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(keys(&schema["properties"]), keys(&recorded["properties"]));
        for (name, property) in recorded["properties"].as_object().unwrap() {
            assert_eq!(
                schema["properties"][name]["type"], property["type"],
                "{name}"
            );
        }
        assert_eq!(STOP.name, "TaskStop");

        let input = |text: &str| serde_json::from_str::<serde_json::Map<String, Value>>(text);
        let target = |text: &str| stop_target(&input(text).unwrap()).map(str::to_owned);
        assert_eq!(target(r#"{"task_id":"b1"}"#), Ok("b1".into()));
        assert_eq!(target(r#"{"shell_id":"b2"}"#), Ok("b2".into()));
        assert_eq!(
            target(r#"{"task_id":"b1","shell_id":"b2"}"#),
            Ok("b1".into())
        );
        assert_eq!(
            target(r#"{"task_id":"","shell_id":"b2"}"#),
            Err(Some(NO_ID))
        );
        assert_eq!(
            target("{}"),
            Err(Some("Missing required parameter: task_id"))
        );
        assert_eq!(target(r#"{"task_id":7}"#), Err(None));
        assert_eq!(target(r#"{"id":"b1"}"#), Err(None));

        let command = "for i in 1 2 3 4 5 6; do echo TICK_$i; sleep 1; done";
        let text = stopped("b0123abcd", command);
        assert_eq!(
            text,
            format!(
                "{{\"message\":\"Successfully stopped task: b0123abcd ({command})\",\"task_id\":\
                 \"b0123abcd\",\"task_type\":\"local_bash\",\"command\":\"{command}\"}}"
            )
        );
        let journal = stop_record(&text, true).unwrap();
        assert_eq!(
            keys(&journal),
            ["message", "task_id", "task_type", "command"]
        );
        let error = |text: &str| format!("<tool_use_error>{text}</tool_use_error>");
        assert_eq!(
            stop_record(&error(&no_task("bgunknown01")), false),
            Some(Value::String(
                "Error: No task found with ID: bgunknown01".into()
            ))
        );
        assert_eq!(
            stop_record(&error(NO_ID), false),
            Some(Value::String(
                "Error: Missing required parameter: task_id".into()
            ))
        );
        let other = error("Error: No such tool available: TaskStop");
        assert_eq!(stop_record(&other, false), None);
    }
}
