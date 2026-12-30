//! The `subagentStatusLine` command: a line of its own for each background agent of the panel
//! (fixtures/terminal/subagent-status-line-120x40.json, chunk-7efwbsvy.js `Xht` and `GMe`).
use super::background_panel::model_name;
use super::shell::Shell;
use crate::adapters::output::{hooks, journal};
use crate::application::retry::Interrupt;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// `qHo`: the first call after the Task set or the width changes.
const FIRST: Duration = Duration::from_millis(300);
/// `Zht`: the calls after it.
const EVERY: Duration = Duration::from_millis(5000);
/// The circle and pointer columns before a row's content and the margin after it (`SR`, `yR`).
pub(super) const MARGIN: usize = 6;
/// `DXr` (chunk-s8tbmrxs.js): readings every 5 s from 300 ms after the start, at most 16.
const SAMPLES: usize = 16;
const READ_EVERY: u64 = 5000;
const READ_FIRST: u64 = 300;

/// A background agent as the command reads it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AgentTask {
    pub id: String,
    pub kind: String,
    /// `running`, `completed`, `failed` or `killed`.
    pub status: &'static str,
    pub description: String,
    /// Milliseconds since the Unix epoch.
    pub start: u64,
    /// The Model its requests name.
    pub model: Option<String>,
    /// The effort level its requests carry, if any.
    pub effort: Option<String>,
    pub context_window: Option<u64>,
    pub tokens: u64,
}

impl AgentTask {
    /// The Model and the effort it runs on, as a row of a panel names them.
    pub fn runs_on(&self) -> String {
        runs_on(
            self.model.as_deref().unwrap_or_default(),
            self.effort.as_deref(),
        )
    }
}

/// The Model `model` at the level `effort`, as [`AgentTask::runs_on`] names them.
pub(super) fn runs_on(model: &str, effort: Option<&str>) -> String {
    let model = model_name(model);
    match effort {
        Some(level) => format!("{model} · {level} effort"),
        None => model,
    }
}

/// One agent's token readings (`tokenReadings`).
#[derive(Debug, Clone, PartialEq)]
struct Readings {
    values: Vec<u64>,
    due: i64,
    last: u64,
}

impl Readings {
    fn new(task: &AgentTask) -> Self {
        Self {
            values: Vec::new(),
            due: task.start as i64 + READ_FIRST as i64,
            last: task.tokens,
        }
    }

    /// `x`: the readings due by `now`, each holding `tokens`.
    fn due_by(&self, tokens: u64, now: i64) -> (Vec<u64>, i64) {
        let count = (now - self.due).div_euclid(READ_EVERY as i64) + 1;
        if count <= 0 {
            return (self.values.clone(), self.due);
        }
        let mut values = self.values.clone();
        values.extend(std::iter::repeat_n(tokens, (count as usize).min(SAMPLES)));
        let cut = values.len().saturating_sub(SAMPLES);
        values.drain(..cut);
        (values, self.due + count * READ_EVERY as i64)
    }

    /// A count that changed fills the readings due so far with the one before it.
    fn observe(&mut self, tokens: u64, now: i64) {
        if tokens != self.last {
            (self.values, self.due) = self.due_by(self.last, now);
            self.last = tokens;
        }
    }

    /// `DXr`: the readings and the current count; a reading under half a period old gives way.
    fn samples(&self, tokens: u64, now: i64) -> Vec<u64> {
        let (mut values, due) = self.due_by(tokens, now);
        if now - (due - READ_EVERY as i64) < READ_EVERY as i64 / 2 {
            values.pop();
        }
        values.push(tokens);
        let cut = values.len().saturating_sub(SAMPLES);
        values.drain(..cut);
        values
    }
}

struct Run {
    ids: Vec<String>,
    /// The Task set or the width changed while it ran: its result is dropped (`GMe`'s cleanup).
    stale: bool,
    stop: Interrupt,
    worker: JoinHandle<Option<String>>,
}

pub(super) struct SubagentLine {
    command: String,
    key: Option<(usize, usize)>,
    first: Option<Instant>,
    tick: Option<Instant>,
    running: Option<Run>,
    readings: HashMap<String, Readings>,
    decorations: HashMap<String, String>,
}

impl Drop for SubagentLine {
    fn drop(&mut self) {
        if let Some(run) = self.running.take() {
            run.stop.set();
            let _ = run.worker.join();
        }
    }
}

impl SubagentLine {
    pub fn new(command: String) -> Self {
        Self {
            command,
            key: None,
            first: None,
            tick: None,
            running: None,
            readings: HashMap::new(),
            decorations: HashMap::new(),
        }
    }

    /// The content each Task's row shows instead of its columns.
    pub fn decorations(&self) -> &HashMap<String, String> {
        &self.decorations
    }

    pub fn deadline(&self) -> Option<Instant> {
        let poll = self
            .running
            .as_ref()
            .map(|_| Instant::now() + Duration::from_millis(30));
        [poll, self.first, self.tick].into_iter().flatten().min()
    }

    /// Whether a call is due at `now` for `count` Tasks at `columns`. A change of either starts
    /// over: none clears the rows at once, else the first call comes after 300 ms and the next
    /// ones every 5 s. A call that comes while one runs is skipped (`GMe`).
    fn due(&mut self, now: Instant, count: usize, columns: usize) -> bool {
        if self.key != Some((count, columns)) {
            self.key = Some((count, columns));
            if let Some(run) = &mut self.running {
                run.stale = true;
            }
            if count == 0 {
                self.decorations.clear();
                self.first = None;
                self.tick = None;
            } else {
                self.first = Some(now + FIRST);
                self.tick = Some(now + EVERY);
            }
        }
        let busy = self.running.is_some();
        let mut start = false;
        if self.first.is_some_and(|at| now >= at) {
            self.first = None;
            start = !busy;
        }
        if self.tick.is_some_and(|at| now >= at) {
            self.tick = Some(now + EVERY);
            start = start || !busy;
        }
        start
    }

    pub fn update(&mut self, shell: &Shell<'_>, width: usize) {
        if self
            .running
            .as_ref()
            .is_some_and(|run| run.worker.is_finished())
        {
            if let Some(run) = self.running.take() {
                let output = run.worker.join().ok().flatten();
                if !run.stale {
                    // A failed call clears the rows; a Task the call did not know about keeps none.
                    let mut found = output.as_deref().map(parse).unwrap_or_default();
                    found.retain(|id, _| run.ids.contains(id));
                    self.decorations = found;
                }
            }
        }
        let tasks = shell.conversation.agent_tasks();
        let now = epoch_ms();
        for task in tasks {
            self.readings
                .entry(task.id.clone())
                .or_insert_with(|| Readings::new(task))
                .observe(task.tokens, now);
        }
        self.readings
            .retain(|id, _| tasks.iter().any(|task| &task.id == id));
        let columns = width.saturating_sub(MARGIN);
        if self.due(Instant::now(), tasks.len(), columns) {
            self.running = self.start(shell, tasks, columns, now);
        }
    }

    fn start(
        &self,
        shell: &Shell<'_>,
        tasks: &[AgentTask],
        columns: usize,
        now: i64,
    ) -> Option<Run> {
        let cwd = shell.workspace.clone();
        let place = json!(cwd);
        let mut input = json!({
            "session_id": shell.session,
            "transcript_path": journal::path(shell.session_data.as_ref()?, &cwd, &shell.session),
            "cwd": place,
        });
        if let Some(id) = shell.conversation.status_input().get("prompt_id") {
            input["prompt_id"] = id.clone();
        }
        input["columns"] = json!(columns);
        input["tasks"] = tasks
            .iter()
            .map(|task| {
                let readings = self
                    .readings
                    .get(&task.id)
                    .map(|r| r.samples(task.tokens, now))
                    .unwrap_or_else(|| vec![task.tokens]);
                row(task, shell.conversation.agent_label(task), readings, &place)
            })
            .collect();
        let ids = tasks.iter().map(|task| task.id.clone()).collect();
        let stop = Interrupt::default();
        let interrupt = stop.clone();
        let command = self.command.clone();
        let worker = thread::Builder::new()
            .spawn(move || hooks::subagent_status_line(&command, &cwd, &input, &interrupt))
            .ok()?;
        Some(Run {
            ids,
            stale: false,
            stop,
            worker,
        })
    }
}

/// `task` as the command reads it, called `label`, with its token `samples`.
pub(super) fn row(task: &AgentTask, label: String, samples: Vec<u64>, place: &Value) -> Value {
    let mut row = json!({
        "id": task.id,
        "type": "local_agent",
        "agentType": task.kind,
        "status": task.status,
        "description": task.description,
        "label": label,
        "startTime": task.start,
    });
    if let Some(model) = &task.model {
        row["model"] = json!(model);
    }
    if let Some(window) = task.context_window {
        row["contextWindowSize"] = json!(window);
    }
    row["tokenCount"] = json!(task.tokens);
    row["tokenSamples"] = json!(samples);
    row["cwd"] = place.clone();
    row
}

fn epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Each line of the output that is a JSON object with a string `id` and a string `content`; the
/// last one of an id wins. Blank lines, other JSON and anything else are skipped (`Xht`).
fn parse(output: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    for line in output.split('\n').filter(|line| !line.trim().is_empty()) {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let (Some(id), Some(content)) = (value["id"].as_str(), value["content"].as_str()) {
            found.insert(id.to_owned(), content.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_valid_line_of_each_id_wins() {
        let output = "this is not json\n\
            {\"id\":\"ghost-task\",\"content\":\"GHOST-ROW\"}\n\
            \n   \n\
            {\"id\":\"b\"}\n\
            {\"id\":\"b\",\"content\":\"STALE\"}\n\
            {\"id\":\"b\",\"content\":\"DECO-1 Beta task\",\"extra\":1}\r\n\
            {\"id\":2,\"content\":\"number\"}\n\
            [\"a\"]\n\
            {\"id\":\"a\",\"content\":\"DECO-1 Alpha task\"}";
        let found = parse(output);
        assert_eq!(found.len(), 3);
        assert_eq!(found["b"], "DECO-1 Beta task");
        assert_eq!(found["a"], "DECO-1 Alpha task");
        assert_eq!(found["ghost-task"], "GHOST-ROW");
    }

    #[test]
    fn calls_come_300_ms_after_a_change_then_every_5_s() {
        let mut line = SubagentLine::new("true".into());
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        assert!(!line.due(t, 2, 114));
        assert!(!line.due(ms(299), 2, 114));
        assert!(line.due(ms(300), 2, 114));
        assert!(!line.due(ms(301), 2, 114));
        assert!(!line.due(ms(4999), 2, 114));
        assert!(line.due(ms(5000), 2, 114));
        assert!(!line.due(ms(9999), 2, 114));
        assert!(line.due(ms(10000), 2, 114));
        // One Task left: the clock starts over.
        assert!(!line.due(ms(12000), 1, 114));
        assert!(!line.due(ms(12299), 1, 114));
        assert!(line.due(ms(12300), 1, 114));
        assert!(!line.due(ms(15000), 1, 114));
        assert!(line.due(ms(17000), 1, 114));
        // So does a new width.
        assert!(!line.due(ms(18000), 1, 74));
        assert!(line.due(ms(18300), 1, 74));
        assert!(line.due(ms(23000), 1, 74));
    }

    #[test]
    fn a_call_due_while_one_runs_is_skipped() {
        let mut line = SubagentLine::new("true".into());
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        assert!(!line.due(t, 1, 114));
        assert!(line.due(ms(300), 1, 114));
        line.running = Some(Run {
            ids: Vec::new(),
            stale: false,
            stop: Interrupt::default(),
            worker: thread::spawn(|| None),
        });
        assert!(!line.due(ms(5000), 1, 114));
        line.running.take().unwrap().worker.join().unwrap();
        assert!(!line.due(ms(9999), 1, 114));
        assert!(line.due(ms(10000), 1, 114));
    }

    #[test]
    fn no_task_clears_the_rows_at_once() {
        let mut line = SubagentLine::new("true".into());
        let t = Instant::now();
        line.decorations.insert("a".into(), "DECO".into());
        assert!(!line.due(t, 1, 114));
        assert_eq!(line.decorations.len(), 1);
        assert!(!line.due(t + Duration::from_millis(100), 0, 114));
        assert!(line.decorations.is_empty());
        assert_eq!(line.deadline(), None);
        assert!(!line.due(t + Duration::from_millis(6000), 0, 114));
    }

    #[test]
    fn a_running_call_is_dropped_when_the_tasks_change() {
        let mut line = SubagentLine::new("true".into());
        let t = Instant::now();
        assert!(!line.due(t, 2, 114));
        line.running = Some(Run {
            ids: Vec::new(),
            stale: false,
            stop: Interrupt::default(),
            worker: thread::spawn(|| None),
        });
        assert!(!line.due(t + Duration::from_millis(100), 1, 114));
        let run = line.running.take().unwrap();
        assert!(run.stale);
        run.worker.join().unwrap();
    }

    /// The token samples of fixtures/terminal/subagent-status-line-120x40.json `main`.
    #[test]
    fn token_samples_follow_the_recording() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/subagent-status-line-120x40.json"
        ))
        .unwrap();
        let calls = fixture["expected"]["cases"]["main"]["calls"]
            .as_array()
            .unwrap();
        // The recording's Tasks ended with 17 tokens when the mock answered them, 14 s and 26 s
        // after their requests.
        let ends = [14_000, 26_000];
        let starts: Vec<i64> = calls[0]["stdin"]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|task| task["startTime"].as_i64().unwrap())
            .collect();
        let latest = *starts.iter().max().unwrap();
        let mut readings: Vec<Readings> = starts
            .iter()
            .map(|&start| Readings {
                values: Vec::new(),
                due: start + READ_FIRST as i64,
                last: 0,
            })
            .collect();
        for call in calls {
            let now = latest + call["sinceLaunchMs"].as_i64().unwrap();
            for (i, task) in call["stdin"]["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                let tokens = task["tokenCount"].as_u64().unwrap();
                if tokens != readings[i].last {
                    readings[i].observe(tokens, starts[i] + ends[i]);
                }
                let expected: Vec<u64> =
                    serde_json::from_value(task["tokenSamples"].clone()).unwrap();
                assert_eq!(readings[i].samples(tokens, now), expected, "{now} {i}");
            }
        }
    }

    #[test]
    fn at_most_16_samples() {
        let readings = Readings {
            values: Vec::new(),
            due: 300,
            last: 4,
        };
        let samples = readings.samples(4, 300 + 30 * 5000 + 2600);
        assert_eq!(samples, vec![4; 16]);
        let fresh = readings.samples(4, 300 + 30 * 5000 + 100);
        assert_eq!(fresh.len(), 16);
    }
}
