//! ScheduleWakeup (F12 R74): the Model paces a dynamic /loop, one wake-up at a time, or ends it.
//! The pending wake-up is a job of the Session beside the Cron tools' ([`cron::Job`]), so CronList
//! lists it, the shell runs its prompt when it is due and a print run waits for it. A loop past
//! its longest age gets no wake-up more. A process that takes over a background Session takes
//! over its pending wake-up (loop-lifetime-120x40.json). The name, the input members, the errors
//! and the words of a result that say what was done follow fixtures/background/wakeup-print.json;
//! the description and the guidance are Ryuzi's own (ADR 0025, ADR 0079).
use std::sync::atomic::Ordering;

use serde_json::{json, Map, Value};

use super::bash;
use super::cron::{self, Fired, Job};
use super::monitor::holds_number;
use super::search::switch;
use super::{Actions, Effects, Grant, Judgement, Report, ToolResult, ToolSpec, ToolUse};
use crate::domain::session::Message;
use crate::domain::turn;
use crate::domain::wakeup::{delay, due, Chain, Pending, TakenOver};

pub const SPEC: ToolSpec = ToolSpec {
    name: "ScheduleWakeup",
    description: "Sets when a dynamic /loop, one started without an interval, runs next: after the \
                  wait, the prompt you pass runs again, in place of any wake-up already pending. Do \
                  not wake yourself to poll work that reports back on its own, such as a background \
                  command, an agent, a workflow or a monitor: each sends a task notification, so \
                  give such a wait a long fallback of 1200 s or more. Poll only what nothing \
                  reports, such as a CI run, a deploy or a queue outside this session. Pass in \
                  `prompt` the same /loop input every time, word for word; for a /loop without a \
                  task, pass the literal its instructions name, <<autonomous-loop-dynamic>> or \
                  <<loop.md-dynamic>>. To end the loop, call with stop: true \
                  alone. Say whether the tick changed anything: noop: true when you checked and \
                  there is nothing to report, noop: false when something is worth keeping; \
                  consecutive noop ticks collapse in the user's view. To choose the wait: the \
                  prompt cache lasts 5 minutes, so a wait under 300 s keeps it warm (60 to 270 s \
                  suits active polling), 300 s itself misses the cache without buying much, and \
                  1200 to 1800 s suits an idle check. The wait is kept within [60, 3600] seconds. \
                  Give a short, specific reason.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"delaySeconds":{"description":"Seconds from now to wake up, kept within [60, 3600]. Needed unless stop is true","type":"number"},"reason":{"description":"One short, specific sentence on why this wait. Needed unless stop is true","type":"string"},"prompt":{"description":"The /loop input to run on wake-up, the same every time; for a /loop without a task <<autonomous-loop-dynamic>>, or <<loop.md-dynamic>> when loop.md holds its tasks. Needed unless stop is true","type":"string"},"stop":{"description":"true ends the dynamic loop now instead of scheduling a wake-up; every other member is ignored","type":"boolean"},"noop":{"description":"true: nothing changed and there is nothing to report. false: something is worth keeping, such as an edit, a message, progress or a finding","type":"boolean"}},"additionalProperties":false}"#,
};

pub const NAME: &str = SPEC.name;

/// The wait of the wake-up the keepalive sets, in seconds.
const FALLBACK_SECONDS: i64 = 1200;

const NO_WAIT: &str = "`delaySeconds` and `reason` are required when `stop` is not true.";
const NO_PROMPT: &str = "`prompt` is required when `stop` is not true.";

/// What a result that scheduled a wake-up says to do now.
const SCHEDULED: &str = "If the user should hear about this tick, give them the update now as \
                         ordinary response text, then end your turn: you are called again when \
                         the wake-up fires or a task notification arrives.";

/// What a call gets whose loop is past its longest age (chunk-706v46py.js, the result with
/// `scheduledFor` 0).
const ENDED: &str = "Wakeup not scheduled. This loop has run for 30 days, the longest a loop may, \
                     and has ended: do not call ScheduleWakeup for it again. Tell the user as \
                     ordinary text in your response that the loop ended and that a minute from now \
                     they can start it again with the /loop command it was started with, which you \
                     write out whole, its prompt included. Then end your turn.";

/// What a result that stopped the loop says after what it did.
const STOPPED: &str = "If you armed a Monitor for this loop, stop it with TaskStop now. Then tell \
                       the user the loop's outcome as ordinary text in your response and end your \
                       turn.";

/// A wake-up whose time passed while no process had its Session: it does not run.
#[derive(Debug, PartialEq, Eq)]
pub struct Passed {
    /// What the transcript says of it (loop-lifetime-120x40.json, job-due).
    pub summary: String,
    /// What tells the Model, with the next prompt.
    pub notice: String,
}

/// What is said at `now` of `pending`, whose time passed: to the person in the recording's words,
/// to the Model in the comparator's <task-notification> with Ryuzi's own.
fn passed(pending: &Pending, now: i64) -> Passed {
    let call = &pending.call;
    let minutes = (now - pending.at + 30_000).div_euclid(60_000).max(0) as u64;
    let ago = match now - pending.at {
        ..60_000 => "less than a minute".to_owned(),
        _ => {
            // Whole minutes, without the units that are zero at the end (chunk-k1v8mcjf.js `hS`).
            let ago = turn::duration(std::time::Duration::from_secs(minutes * 60));
            let units = [" 0s", " 0m", " 0h"];
            let short = units.iter().fold(ago.as_str(), |ago, unit| {
                ago.strip_suffix(unit).unwrap_or(ago)
            });
            short.to_owned()
        }
    };
    let summary = format!(
        "This session restarted {ago} after its next /loop wakeup was due, so that wakeup will \
         not fire. The loop stays stopped until Ryuzi schedules it again: reply to continue it."
    );
    let notice = format!(
        "A loop's wake-up passed. Ryuzi sent this notice on its own: no user wrote it, and it \
         neither answers a question nor approves anything.\n\n<task-notification>\n\
         <task-id>{call}</task-id>\n<tool-use-id>{call}</tool-use-id>\n<status>stopped</status>\n\
         <summary>{summary}</summary>\n</task-notification>\n\nThe wake-up of the {NAME} call \
         named above was pending when the session's process ended, and its time passed before \
         another process took the session over. A {NAME} call made since then stands. Nothing else \
         wakes the session for this loop: call {NAME} again only if the loop is still wanted, and \
         ask the user first where the conversation does not make that clear."
    );
    Passed {
        summary,
        notice: bash::notification(&notice),
    }
}

/// The text an input is refused with before any permission decision: a member of the wrong type,
/// or one the schema does not name.
pub(super) fn refusal(input: &Map<String, Value>) -> Option<String> {
    let members = [
        ("delaySeconds", "number"),
        ("reason", "string"),
        ("prompt", "string"),
        ("stop", "boolean"),
        ("noop", "boolean"),
    ];
    // An unknown member is told before a wrong type (chunk-q7msxwwc.js `TW`).
    let mut issues: Vec<String> = input
        .keys()
        .filter(|key| members.iter().all(|(name, _)| name != key))
        .map(|key| format!("An unexpected parameter `{key}` was provided"))
        .collect();
    for (key, expected) in members {
        let Some(value) = input.get(key) else {
            continue;
        };
        let takes = match expected {
            "number" => number(value).is_some(),
            "string" => value.is_string(),
            _ => switch(input, key).is_some(),
        };
        if !takes {
            let kind = match value {
                Value::Number(_) => "number",
                Value::String(_) => "string",
                Value::Bool(_) => "boolean",
                Value::Array(_) => "array",
                Value::Null => "null",
                Value::Object(_) => "object",
            };
            issues.push(format!(
                "The parameter `{key}` type is expected as `{expected}` but provided as `{kind}`"
            ));
        }
    }
    if issues.is_empty() {
        return None;
    }
    let plural = if issues.len() == 1 { "" } else { "s" };
    Some(format!(
        "InputValidationError: {NAME} failed due to the following issue{plural}:\n{}",
        issues.join("\n")
    ))
}

/// The number `value` holds, written as a number or as a string.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::String(text) if holds_number(text) => text.parse().ok(),
        _ => value.as_f64(),
    }
}

impl Judgement {
    /// Cancels the pending wake-up: how many there were. The shell's Esc does this while a
    /// Turn's thread holds the Actions. The loop is over, and that of the tick that runs: its
    /// prompt begins another one.
    pub fn cancel_wake_ups(&self) -> usize {
        let cancelled: Vec<_> = (self.cron.jobs())
            .extract_if(.., |job| job.wake_up.is_some())
            .collect();
        let tick = self.cron.pacing.tick().take();
        let mut chains = self.cron.pacing.chains();
        for prompt in cancelled.iter().map(|job| &job.prompt).chain(&tick) {
            chains.remove(prompt);
        }
        cancelled.len()
    }

    /// The pending wake-up as a background Session keeps it: none that the keepalive set.
    pub fn pending_wake_up(&self) -> Option<Pending> {
        let (at, prompt) = {
            let jobs = self.cron.jobs();
            let job = jobs.iter().find(|job| job.wake_up.is_some())?;
            (job.next?, job.prompt.clone())
        };
        let call = self.cron.pacing.call().clone()?;
        let began = self.cron.pacing.chains().get(&prompt)?.began;
        Some(Pending {
            call,
            at: at as i64,
            began,
        })
    }
}

impl<E: Effects> Actions<E> {
    /// Runs a ScheduleWakeup call, under `grant`: its result, and the record print mode's stream
    /// takes from it.
    pub(super) fn run_wakeup(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let (text, record, failed) = match self.pace(&call.input, cron::now()) {
            Ok((text, record)) => {
                *self.judged().cron.pacing.call() = Some(call.id.clone());
                (text, record, None)
            }
            Err(text) => (text.to_owned(), json!(format!("Error: {text}")), Some(true)),
        };
        (
            ToolResult::ran(&call.id, text, failed),
            Report::Worktree { grant, record },
        )
    }

    /// Stops the loop or sets its next wake-up, as `input` asks at `now`: the result's text and
    /// record.
    fn pace(
        &mut self,
        input: &Map<String, Value>,
        now: i64,
    ) -> Result<(String, Value), &'static str> {
        let store = self.judged().cron.clone();
        if switch(input, "stop") == Some(true) {
            let cancelled = self.cancel_wakeups();
            store.pacing.paced.store(true, Ordering::Relaxed);
            store.pacing.kept.store(false, Ordering::Relaxed);
            let said = match cancelled {
                0 => "Loop stopped \u{2014} any dynamic loop in this session is ended; there was \
                      no pending wakeup to cancel. A fixed-interval /loop, which is a recurring \
                      Cron job, is not stopped by this call: cancel it with CronDelete."
                    .to_owned(),
                n => format!(
                    "Loop stopped \u{2014} cancelled {n} pending wakeup(s); no further \
                     dynamic-loop wakeups scheduled."
                ),
            };
            let record = json!({
                "scheduledFor": 0,
                "clampedDelaySeconds": 0,
                "wasClamped": false,
                "stopped": true,
                "cancelledWakeups": cancelled,
            });
            return Ok((format!("{said} {STOPPED}"), record));
        }
        let seconds = input.get("delaySeconds").and_then(number);
        let (Some(seconds), Some(_)) = (seconds, input.get("reason")) else {
            return Err(NO_WAIT);
        };
        let prompt = input
            .get("prompt")
            .and_then(Value::as_str)
            .ok_or(NO_PROMPT)?;
        let (seconds, clamped) = delay(seconds);
        let set = self.wake(prompt, now, seconds, switch(input, "noop") == Some(true));
        store.pacing.paced.store(true, Ordering::Relaxed);
        store.pacing.kept.store(false, Ordering::Relaxed);
        let Some(at) = set else {
            let record = json!({
                "scheduledFor": 0,
                "clampedDelaySeconds": 0,
                "wasClamped": false,
            });
            return Ok((ENDED.to_owned(), record));
        };
        let local = (at + self.effects.local_offset_ms(at)).div_euclid(1000);
        let local = local.rem_euclid(86_400);
        let time = format!(
            "{:02}:{:02}:{:02}",
            local / 3600,
            local / 60 % 60,
            local % 60
        );
        let wait = (at - now + 500).div_euclid(1000);
        let note = match clamped {
            true => format!(" (clamped to {seconds}s from your requested value)"),
            false => String::new(),
        };
        let text = format!("Next wakeup scheduled for {time} (in {wait}s){note}. {SCHEDULED}");
        let record = json!({
            "scheduledFor": at,
            "clampedDelaySeconds": seconds,
            "wasClamped": clamped,
        });
        Ok((text, record))
    }

    /// Puts the wake-up that runs `prompt` when `seconds` have passed since `now` in place of the
    /// pending one, as a one-shot job of the Session, which CronList lists with the time it runs
    /// at: that time. A loop past its longest age gets none.
    fn wake(&mut self, prompt: &str, now: i64, seconds: i64, unchanged: bool) -> Option<i64> {
        let store = self.judged().cron.clone();
        store.jobs().retain(|job| job.wake_up.is_none());
        *store.pacing.call() = None;
        let at = due(now, seconds);
        {
            let mut chains = store.pacing.chains();
            let chain = Chain::at(chains.get(prompt).copied(), now);
            let set = chain.map(|began| Chain::new(began, at));
            chains.insert(prompt.to_owned(), set.unwrap_or_else(|ended| ended));
            set.ok()?;
        }
        self.arm(prompt, at, now, unchanged);
        Some(at)
    }

    /// Adds the wake-up that runs `prompt` at `at`, asked for at `now`.
    fn arm(&mut self, prompt: &str, at: i64, now: i64, unchanged: bool) {
        let local = (at + self.effects.local_offset_ms(at)).div_euclid(60_000);
        let job = Job {
            id: cron::new_id(),
            cron: format!(
                "{} {} * * *",
                local.rem_euclid(60),
                local.div_euclid(60).rem_euclid(24)
            ),
            prompt: prompt.to_owned(),
            created_at: now,
            recurring: false,
            max_age: None,
            durable: false,
            last_fired_at: None,
            next: Some(at as f64),
            wake_up: Some(unchanged),
            agent: None,
            session: None,
        };
        self.judged().cron.jobs().push(job);
    }

    /// Takes over the wake-up `pending` that the Session of the conversation `history` kept: one
    /// still ahead at `now` is pending again, in the loop it belongs to. Gives what is said of
    /// one whose time passed, which does not run.
    pub fn take_over_wakeup(
        &mut self,
        pending: &Pending,
        history: &[Message],
        now: i64,
    ) -> Option<Passed> {
        let store = self.judged().cron.clone();
        if self.judged().no_cron {
            return None;
        }
        match pending.taken_over(history, now)? {
            TakenOver::Ahead(prompt) => {
                let chain = Chain::new(pending.began, pending.at);
                store.pacing.chains().insert(prompt.clone(), chain);
                *store.pacing.call() = Some(pending.call.clone());
                self.arm(&prompt, pending.at, now, false);
                None
            }
            TakenOver::Past => Some(passed(pending, now)),
        }
    }

    /// When the pending wake-up is due, in milliseconds since the Unix epoch.
    pub fn next_wakeup(&self) -> Option<f64> {
        self.next_due(|job| job.wake_up.is_some())
    }

    /// The pending wake-up, taken up, when it is due at `now`.
    pub fn due_wakeup(&mut self, now: i64) -> Option<Fired> {
        self.take_due(now, |job| job.wake_up.is_some())
    }

    /// Cancels the pending wake-up: how many there were.
    pub fn cancel_wakeups(&mut self) -> usize {
        self.judged().cancel_wake_ups()
    }

    /// Keeps a loop alive whose tick, which ran `prompt`, ended at `now` without calling
    /// ScheduleWakeup: a fallback wake-up, once until the Model calls it again. Whether one was
    /// set.
    pub fn keep_loop(&mut self, prompt: &str, now: i64) -> bool {
        let store = self.judged().cron.clone();
        if store.pacing.paced.load(Ordering::Relaxed)
            || store.pacing.kept.swap(true, Ordering::Relaxed)
        {
            return false;
        }
        self.wake(prompt, now, FALLBACK_SECONDS, false).is_some()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::{call, places, Memory};
    use super::super::Check;
    use super::*;
    use crate::domain::action::Outcome;
    use crate::domain::permission::{Ask, Kind, Policy, Rule, Source};
    use crate::domain::wakeup::due;

    fn wake(id: &str, input: Value) -> ToolUse {
        call(id, NAME, &input.to_string())
    }

    fn pace(id: &str, seconds: Value) -> ToolUse {
        wake(
            id,
            json!({"delaySeconds": seconds, "reason": "Watching.", "prompt": "check"}),
        )
    }

    /// The call checked, then run: its outcome, text and record, or the text it was refused with.
    fn ran(
        actions: &mut Actions<&mut Memory>,
        call: &ToolUse,
    ) -> Result<(Outcome, String, Value), String> {
        match actions.check(call) {
            Check::Run(grant) => match actions.run_wakeup(call, grant) {
                (result, Report::Worktree { record, .. }) => {
                    Ok((result.outcome, result.content, record))
                }
                (_, other) => panic!("{other:?}"),
            },
            Check::Refuse(result, _) => Err(result.content),
            other => panic!("{other:?}"),
        }
    }

    fn list(actions: &mut Actions<&mut Memory>) -> String {
        let list = call("l", "CronList", "{}");
        let Check::Run(grant) = actions.check(&list) else {
            panic!("refused");
        };
        actions.run_cron(&list, grant).0.content
    }

    fn now() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    }

    fn stop() -> ToolUse {
        wake("s", json!({"stop": true}))
    }

    const NONE_PENDING: &str = "Loop stopped \u{2014} any dynamic loop in this session is ended; \
                                there was no pending wakeup to cancel.";
    const ONE_PENDING: &str = "Loop stopped \u{2014} cancelled 1 pending wakeup(s); no further \
                               dynamic-loop wakeups scheduled.";

    /// wakeup-print.json, calls: a call schedules the wake-up its result names, at the time the
    /// record holds, in place of the one pending, and CronList shows it as a one-shot job of the
    /// session.
    #[test]
    fn a_call_schedules_the_one_wake_up_in_place_of_the_pending_one() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let before = now();
        let (outcome, text, record) = ran(&mut actions, &pace("a", json!(120))).unwrap();
        let after = now();
        assert_eq!(outcome, Outcome::Ran(None), "{text}");
        let at = record["scheduledFor"].as_i64().unwrap();
        assert!((due(before, 120)..=due(after, 120)).contains(&at), "{at}");
        assert_eq!(
            record,
            json!({"scheduledFor": at, "clampedDelaySeconds": 120, "wasClamped": false})
        );
        // Memory's zone is UTC.
        let seconds = at.div_euclid(1000).rem_euclid(86_400);
        let clock = format!("{:02}:{:02}:00", seconds / 3600, seconds / 60 % 60);
        let said = format!("Next wakeup scheduled for {clock} (in ");
        let rest = text.strip_prefix(&said).unwrap_or_else(|| panic!("{text}"));
        let (wait, guidance) = rest.split_once("s). ").unwrap();
        let wait: i64 = wait.parse().unwrap();
        assert!((119..=180).contains(&wait), "{text}");
        for fact in ["end your turn", "wake-up fires", "task notification"] {
            assert!(guidance.contains(fact), "{fact}: {guidance}");
        }
        ran(&mut actions, &pace("b", json!(600))).unwrap();
        let listed = list(&mut actions);
        assert_eq!(listed.lines().count(), 1, "{listed}");
        assert!(
            listed.contains("(one-shot) [session-only], next run "),
            "{listed}"
        );
        assert!(listed.ends_with(": check"), "{listed}");
        assert!(actions.next_wakeup().unwrap() >= (before + 600_000) as f64 - 360_000.0);
    }

    /// wakeup-print.json, calls: a wait outside 60 to 3600 seconds is brought within them, and the
    /// result says so before its guidance; the record holds the wait it got.
    #[test]
    fn a_clamped_wait_is_told() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        for (asked, got) in [(json!(5), 60), (json!(7200), 3600)] {
            let (_, text, record) = ran(&mut actions, &pace("a", asked)).unwrap();
            let note = format!("s) (clamped to {got}s from your requested value). ");
            assert!(text.contains(&note), "{text}");
            assert_eq!(record["clampedDelaySeconds"], json!(got));
            assert_eq!(record["wasClamped"], json!(true));
        }
        for asked in [json!(60), json!(3600), json!("120")] {
            let (_, text, record) = ran(&mut actions, &pace("a", asked)).unwrap();
            assert!(!text.contains("clamped"), "{text}");
            assert_eq!(record["wasClamped"], json!(false));
        }
    }

    /// wakeup-print.json, calls: stop true cancels the pending wake-up, whatever else the call
    /// holds, says how many it cancelled and that a fixed-interval /loop is cancelled with
    /// CronDelete; a Cron job is left alone.
    #[test]
    fn stop_ends_the_loop_and_says_what_it_cancelled() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let job = call(
            "c",
            "CronCreate",
            r#"{"cron":"7 * * * *","prompt":"hourly"}"#,
        );
        let Check::Run(grant) = actions.check(&job) else {
            panic!("refused");
        };
        actions.run_cron(&job, grant);
        let (_, text, record) = ran(&mut actions, &stop()).unwrap();
        assert!(text.starts_with(NONE_PENDING), "{text}");
        for fact in ["CronDelete", "TaskStop", "end your turn"] {
            assert!(text.contains(fact), "{fact}: {text}");
        }
        let stopped = |cancelled| {
            json!({"scheduledFor": 0, "clampedDelaySeconds": 0, "wasClamped": false,
                   "stopped": true, "cancelledWakeups": cancelled})
        };
        assert_eq!(record, stopped(0));
        ran(&mut actions, &pace("a", json!(120))).unwrap();
        let members = json!({"stop": "true", "delaySeconds": 120, "prompt": "check"});
        let (_, text, record) = ran(&mut actions, &wake("b", members)).unwrap();
        assert!(text.starts_with(ONE_PENDING), "{text}");
        assert!(!text.contains("CronDelete"), "{text}");
        assert_eq!(record, stopped(1));
        assert_eq!(actions.next_wakeup(), None);
        assert!(list(&mut actions).contains("hourly"));
    }

    /// wakeup-print.json, calls: without stop, delaySeconds, reason and prompt are needed; a call
    /// without one fails with the recorded words and schedules nothing.
    #[test]
    fn a_call_without_what_it_needs_schedules_nothing() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let first = "`delaySeconds` and `reason` are required when `stop` is not true.";
        let prompt = "`prompt` is required when `stop` is not true.";
        for (input, expected) in [
            (json!({"reason": "r", "prompt": "p"}), first),
            (json!({"delaySeconds": 60, "prompt": "p"}), first),
            (json!({"delaySeconds": 60, "reason": "r"}), prompt),
            (json!({}), first),
            (json!({"stop": false}), first),
            (json!({"noop": true}), first),
        ] {
            let (outcome, text, record) = ran(&mut actions, &wake("a", input.clone())).unwrap();
            assert_eq!(outcome, Outcome::Ran(Some(true)), "{input}");
            assert_eq!(text, expected, "{input}");
            assert_eq!(record, json!(format!("Error: {expected}")));
        }
        assert_eq!(actions.next_wakeup(), None);
    }

    /// wakeup-print.json, calls: a member of the wrong type or one the schema does not name is
    /// refused before any permission decision; numbers and switches written as strings are taken.
    #[test]
    fn an_input_of_the_wrong_shape_is_refused() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let issue = "<tool_use_error>InputValidationError: ScheduleWakeup failed due to the \
                     following issue:\n";
        for (input, said) in [
            (
                json!({"delaySeconds": "soon", "reason": "r", "prompt": "p"}),
                "The parameter `delaySeconds` type is expected as `number` but provided as \
                 `string`",
            ),
            (
                json!({"delaySeconds": 60, "reason": "r", "prompt": "p", "extra": "x"}),
                "An unexpected parameter `extra` was provided",
            ),
            (
                json!({"stop": "yes"}),
                "The parameter `stop` type is expected as `boolean` but provided as `string`",
            ),
            (
                json!({"delaySeconds": 60, "reason": 1, "prompt": "p"}),
                "The parameter `reason` type is expected as `string` but provided as `number`",
            ),
        ] {
            let refused = ran(&mut actions, &wake("a", input)).unwrap_err();
            assert_eq!(refused, format!("{issue}{said}</tool_use_error>"));
        }
        // chunk-q7msxwwc.js `TW`: a member the schema does not name is told before a wrong type.
        let both = json!({"delaySeconds": "soon", "reason": "r", "prompt": "p", "extra": "x"});
        let refused = ran(&mut actions, &wake("a", both)).unwrap_err();
        assert_eq!(
            refused,
            "<tool_use_error>InputValidationError: ScheduleWakeup failed due to the following \
             issues:\nAn unexpected parameter `extra` was provided\nThe parameter \
             `delaySeconds` type is expected as `number` but provided as `string`</tool_use_error>"
        );
        let strings = json!({"delaySeconds": "60", "reason": "r", "prompt": "p", "noop": "false"});
        let (outcome, ..) = ran(&mut actions, &wake("a", strings)).unwrap();
        assert_eq!(outcome, Outcome::Ran(None));
    }

    /// A due wake-up is taken up once, with its prompt; a Cron job is not taken for one.
    #[test]
    fn a_due_wake_up_is_taken_up_once() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let job = call(
            "c",
            "CronCreate",
            r#"{"cron":"* * * * *","prompt":"minutely"}"#,
        );
        let Check::Run(grant) = actions.check(&job) else {
            panic!("refused");
        };
        actions.run_cron(&job, grant);
        let (_, _, record) = ran(&mut actions, &pace("a", json!(600))).unwrap();
        let at = record["scheduledFor"].as_i64().unwrap();
        assert_eq!(actions.next_wakeup(), Some(at as f64));
        assert_eq!(actions.due_wakeup(at - 1), None);
        let fired = actions.due_wakeup(at).unwrap();
        assert_eq!(
            (fired.prompt.as_str(), fired.wake_up),
            ("check", Some(false))
        );
        assert_eq!(actions.due_wakeup(at), None);
        assert_eq!(actions.next_wakeup(), None);
        // The shell's look takes a wake-up and a job alike, and a wake-up's noop with it.
        let quiet = json!({"delaySeconds": 600, "reason": "r", "prompt": "check", "noop": true});
        ran(&mut actions, &wake("b", quiet)).unwrap();
        let mut fired = Vec::new();
        while let Some(job) = actions.due_scheduled(at + 120_000) {
            fired.push((job.prompt, job.wake_up));
            if fired.len() == 2 {
                break;
            }
        }
        fired.sort();
        assert_eq!(
            fired,
            [("check".into(), Some(true)), ("minutely".into(), None)]
        );
    }

    /// wakeup-print.json, cron-off: with RYUZI_DISABLE_CRON a call answers as without it, but
    /// nothing runs its wake-up (chunk-5dyagwaj.js `FO`, which every scheduler asks first).
    #[test]
    fn a_wake_up_does_not_run_with_the_cron_tools_off() {
        let mut memory = Memory::default();
        let off = |name: &str| (name == "RYUZI_DISABLE_CRON").then(|| "1".to_owned());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).with_cron(off);
        let (outcome, text, _) = ran(&mut actions, &pace("a", json!(60))).unwrap();
        assert_eq!(outcome, Outcome::Ran(None), "{text}");
        assert_eq!(actions.next_wakeup(), None);
        assert_eq!(actions.next_scheduled(), None);
        assert_eq!(actions.due_wakeup(i64::MAX), None);
        assert_eq!(actions.due_scheduled(i64::MAX), None);
        let (_, text, _) = ran(&mut actions, &stop()).unwrap();
        assert!(text.starts_with(ONE_PENDING), "{text}");
    }

    /// chunk-3cxhyny5.js `s7l`: the keepalive sets one fallback wake-up 1200 s ahead for a tick
    /// that called ScheduleWakeup for nothing; a second such tick ends the loop, and a call by
    /// the Model gives it one again. A tick that paced or stopped the loop gets none.
    #[test]
    fn the_keepalive_sets_one_fallback_until_the_model_schedules() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let start = now();
        assert!(actions.keep_loop("check", start));
        assert_eq!(actions.next_wakeup(), Some(due(start, 1200) as f64));
        assert!(!actions.keep_loop("check", start));
        let at = due(start, 1200);
        assert!(actions.due_wakeup(at).is_some());
        assert!(!actions.keep_loop("check", at));
        assert_eq!(actions.next_wakeup(), None);
        ran(&mut actions, &pace("a", json!(60))).unwrap();
        assert!(!actions.keep_loop("check", at));
        assert!(actions.due_wakeup(i64::MAX).is_some());
        assert!(actions.keep_loop("check", at));
        assert_eq!(actions.cancel_wakeups(), 1);
        assert_eq!(actions.cancel_wakeups(), 0);
        ran(&mut actions, &pace("b", json!(60))).unwrap();
        actions.due_wakeup(i64::MAX);
        ran(&mut actions, &stop()).unwrap();
        assert!(!actions.keep_loop("check", at));
    }

    /// chunk-3cxhyny5.js `E` and chunk-706v46py.js, and loop-lifetime-120x40.json, job-aged: a loop
    /// that goes on for 30 days gets no wake-up more. The call says that it ended and how the
    /// user starts it again, and nor does the keepalive set one. Another loop is not held back,
    /// and a minute later the same prompt begins a new one.
    #[test]
    fn a_loop_past_its_longest_age_schedules_nothing_more() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let ask = |actions: &mut Actions<&mut Memory>, prompt: &str, now: i64| {
            let input = json!({"delaySeconds": 3600, "reason": "r", "prompt": prompt});
            let (text, record) = actions.pace(input.as_object().unwrap(), now).unwrap();
            (text, record["scheduledFor"].as_i64().unwrap(), record)
        };
        let began = 1_800_000_000_000;
        let end = began + 30 * 86_400_000;
        let mut now = began;
        while now < end {
            let (text, at, _) = ask(&mut actions, "/loop check", now);
            assert!(text.starts_with("Next wakeup scheduled for "), "{text}");
            assert_eq!(actions.due_wakeup(at).unwrap().prompt, "/loop check");
            now = at;
        }
        let (text, _, record) = ask(&mut actions, "/loop check", now);
        assert!(text.starts_with("Wakeup not scheduled. "), "{text}");
        for fact in [
            "30 days",
            "has ended",
            "a minute",
            "/loop command",
            "prompt",
        ] {
            assert!(text.contains(fact), "{fact}: {text}");
        }
        assert_eq!(
            record,
            json!({"scheduledFor": 0, "clampedDelaySeconds": 0, "wasClamped": false})
        );
        assert_eq!(actions.next_wakeup(), None);
        assert!(!actions.keep_loop("/loop check", now));
        assert!(ask(&mut actions, "/loop other", now).1 > 0);
        assert_eq!(ask(&mut actions, "/loop check", now + 60_000).1, 0);
        // The refused call took the place of the pending wake-up all the same.
        assert_eq!(actions.next_wakeup(), None);
        assert!(ask(&mut actions, "/loop check", now + 60_001).1 > 0);
    }

    /// chunk-3cxhyny5.js `YMe`, `i1t` and `s7l`: the keepalive's fallback is no way past the
    /// longest age; a loop that was stopped, before or in its tick, is over: the same prompt
    /// begins another one.
    #[test]
    fn a_stopped_loop_begins_anew_and_the_keepalive_ends_an_old_one() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let now = 1_800_000_000_000;
        let aged = |actions: &mut Actions<&mut Memory>| {
            let chain = Chain::new(now - 31 * 86_400_000, now);
            let store = actions.judged().cron.clone();
            store.pacing.chains().insert("check".into(), chain);
        };
        let input = json!({"delaySeconds": 60, "reason": "r", "prompt": "check"});
        let input = input.as_object().unwrap();
        let stop = json!({"stop": true});
        let stop = stop.as_object().unwrap();

        aged(&mut actions);
        assert!(!actions.keep_loop("check", now));
        assert_eq!(actions.next_wakeup(), None);

        actions.judged().cron.pacing.chains().clear();
        actions.pace(input, now).unwrap();
        aged(&mut actions);
        actions.pace(stop, now).unwrap();
        actions.pace(input, now).unwrap();
        assert!(actions.next_wakeup().is_some());

        // Its tick runs, and stops it.
        assert!(actions.due_wakeup(i64::MAX).is_some());
        aged(&mut actions);
        actions.pace(stop, now).unwrap();
        actions.pace(input, now).unwrap();
        assert!(actions.next_wakeup().is_some());
    }

    /// loop-lifetime-120x40.json, job-pending: a wake-up that was taken over is the pending one, of
    /// the loop that began before, whose longest age still holds. The keepalive's is not kept.
    #[test]
    fn a_wake_up_taken_over_goes_on_with_its_loop() {
        use crate::domain::action::Content;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let now = cron::now();
        assert_eq!(actions.judged().pending_wake_up(), None);
        let (_, _, record) = ran(&mut actions, &pace("w", json!(600))).unwrap();
        let pending = actions.judged().pending_wake_up().unwrap();
        assert_eq!(pending.call, "w");
        assert_eq!(record["scheduledFor"], pending.at);
        assert!(pending.began >= now && pending.began < pending.at);

        let result = ToolResult::ran("w", "Next wakeup", None);
        let history = [
            Message::AssistantBlocks(vec![Content::ToolUse(pace("w", json!(600)))]),
            Message::UserBlocks(vec![Content::ToolResult(result)]),
        ];
        let kept = Pending {
            began: now - 30 * 86_400_000,
            ..pending
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(actions.take_over_wakeup(&kept, &history, now), None);
        assert_eq!(actions.judged().pending_wake_up().as_ref(), Some(&kept));
        assert_eq!(actions.due_wakeup(kept.at).unwrap().prompt, "check");
        assert_eq!(actions.judged().pending_wake_up(), None);
        let (_, text, _) = ran(&mut actions, &pace("x", json!(600))).unwrap();
        assert!(text.starts_with("Wakeup not scheduled. "), "{text}");

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert!(actions.keep_loop("another", now));
        assert_eq!(actions.judged().pending_wake_up(), None);
    }

    /// loop-lifetime-120x40.json, job-due (2m), chunk-66kjg17e.js `pt` and chunk-k1v8mcjf.js `hS`:
    /// how long ago the time passed is said in whole minutes.
    #[test]
    fn a_wake_up_that_passed_says_how_long_ago() {
        let pending = Pending {
            call: "w".into(),
            at: 0,
            began: 0,
        };
        for (now, ago) in [
            (59_999, "less than a minute"),
            (60_000, "1m"),
            (149_000, "2m"),
            (3_600_000, "1h"),
            (600_000 + 3_600_000, "1h 10m"),
            (2 * 86_400_000, "2d"),
            (2 * 86_400_000 + 3_600_000, "2d 1h"),
        ] {
            let Passed { summary, notice } = passed(&pending, now);
            let start =
                format!("This session restarted {ago} after its next /loop wakeup was due,");
            assert!(summary.starts_with(&start), "{now}: {summary}");
            assert!(notice.contains(&format!("<summary>{summary}</summary>")));
        }
    }

    /// wakeup-print.json, ask-rule and dont-ask: a rule that asks before ScheduleWakeup is asked;
    /// without one a call runs, in the mode that asks nothing as well.
    #[test]
    fn only_a_rule_that_asks_is_asked_before_a_wake_up() {
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        let rule = Rule {
            tool: NAME.into(),
            content: None,
        };
        policy.add(Kind::Ask, rule, Source::Project);
        let mut actions = Actions::new(policy, places(), &mut memory);
        match actions.check(&pace("a", json!(60))) {
            Check::Ask(question) => assert_eq!(question.ask, Ask::Rule),
            other => panic!("{other:?}"),
        }
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert!(matches!(
            actions.check(&pace("a", json!(60))),
            Check::Run(Grant::Workspace)
        ));
    }
}
