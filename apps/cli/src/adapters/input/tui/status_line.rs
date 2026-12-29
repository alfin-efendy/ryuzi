//! A trusted shell's status command (fixtures/terminal/status-line-120x40.json).
use super::shell::Shell;
use super::{printable, theme::Colours, wrap};
use crate::adapters::output::{hooks, journal, settings};
use crate::application::retry::Interrupt;
use crate::domain::permission::{Mode, Source};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};
use unicode_segmentation::UnicodeSegmentation;

#[derive(PartialEq)]
struct Inputs {
    session: String,
    name: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    replies: usize,
    mode: Mode,
    vim: Option<&'static str>,
    size: (usize, usize),
}

struct Run {
    stop: Interrupt,
    worker: JoinHandle<Option<String>>,
}

pub(super) struct StatusLine {
    config: settings::StatusLine,
    previous: Option<Inputs>,
    pending: Option<Instant>,
    refresh: Option<Instant>,
    running: Option<Run>,
    output: String,
}

/// How long the settings files rest before the shell reads them again, so that a file another
/// program is still writing is not read.
const SETTLED: Duration = Duration::from_millis(500);

/// The settings files a status line comes from, as the shell last saw them: a line set while the
/// shell is open shows at once (fixtures/terminal/statusline-setup-120x40.json, default).
pub(super) struct Files {
    paths: Vec<PathBuf>,
    seen: Vec<Option<(SystemTime, u64)>>,
    due: Option<Instant>,
}

impl Files {
    pub fn of(workspace: &Path) -> Self {
        let sources = [Source::User, Source::Project, Source::Local];
        let paths = sources.map(|source| settings::source_file(workspace, source));
        let mut files = Self {
            paths: paths.into_iter().flatten().collect(),
            seen: Vec::new(),
            due: None,
        };
        files.seen = files.stamps();
        files
    }

    fn stamps(&self) -> Vec<Option<(SystemTime, u64)>> {
        let stamp = |path: &PathBuf| {
            let stat = std::fs::metadata(path).ok()?;
            Some((stat.modified().ok()?, stat.len()))
        };
        self.paths.iter().map(stamp).collect()
    }

    /// Whether a file has changed since the last look and has rested since.
    pub fn changed(&mut self, now: Instant) -> bool {
        let stamps = self.stamps();
        if stamps != self.seen {
            self.seen = stamps;
            self.due = now.checked_add(SETTLED);
        }
        self.due.take_if(|due| now >= *due).is_some()
    }

    /// When to look again although nothing happens.
    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }
}

impl Drop for StatusLine {
    fn drop(&mut self) {
        if let Some(run) = self.running.take() {
            run.stop.set();
            let _ = run.worker.join();
        }
    }
}

impl StatusLine {
    pub fn new(config: settings::StatusLine) -> Self {
        let refresh = config.refresh.and_then(|d| Instant::now().checked_add(d));
        Self {
            config,
            previous: None,
            pending: None,
            refresh,
            running: None,
            output: String::new(),
        }
    }

    /// The line `config` gives in place of `line`, which goes on when it is the same.
    pub fn renewed(line: Option<Self>, config: Option<settings::StatusLine>) -> Option<Self> {
        match (line, config) {
            (Some(line), Some(config)) if line.config == config => Some(line),
            (_, config) => config.map(Self::new),
        }
    }

    pub fn hide_vim(&self) -> bool {
        self.config.hide_vim
    }

    pub fn deadline(&self) -> Option<Instant> {
        let poll = self
            .running
            .as_ref()
            .map(|_| Instant::now() + Duration::from_millis(30));
        [poll, self.refresh, self.pending]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn update(&mut self, shell: &Shell<'_>, size: (usize, usize)) {
        let now = Instant::now();
        let (replies, model, effort) = shell.conversation.status_changes();
        let next = Inputs {
            session: shell.session.clone(),
            name: shell.conversation.session_name.clone(),
            model: model.map(str::to_owned),
            effort,
            replies,
            mode: shell.conversation.mode(),
            vim: shell.composer.vim_mode(),
            size,
        };
        let first = self.previous.is_none();
        let tick = self.refresh.is_some_and(|at| now >= at);
        if tick {
            self.refresh = self.config.refresh.and_then(|d| now.checked_add(d));
        }
        if tick || self.previous.as_ref() != Some(&next) {
            // ioe schedules both interval ticks and changes through the same debounce.
            self.pending = Some(if first {
                now
            } else {
                now + Duration::from_millis(300)
            });
            self.previous = Some(next);
        }
        if self.pending.is_some_and(|at| now >= at) {
            self.pending = None;
            if let Some(run) = self.running.take() {
                run.stop.set();
            }
            self.running = self.start(shell, size);
        } else if self
            .running
            .as_ref()
            .is_some_and(|r| r.worker.is_finished())
        {
            if let Some(run) = self.running.take() {
                self.output = run.worker.join().ok().flatten().unwrap_or_default();
            }
        }
    }

    fn start(&self, shell: &Shell<'_>, size: (usize, usize)) -> Option<Run> {
        let cwd = shell.workspace.clone();
        let mut input = shell.conversation.status_input();
        input["session_id"] = json!(shell.session);
        input["transcript_path"] = json!(journal::path(
            shell.session_data.as_ref()?,
            &cwd,
            &shell.session
        ));
        input["cwd"] = json!(cwd);
        input["workspace"] =
            json!({"current_dir":cwd,"project_dir":cwd,"added_dirs":shell.approved});
        input["version"] = json!(crate::identity::VERSION);
        if let Some(mode) = shell.composer.vim_mode() {
            input["vim"] = json!({"mode":mode});
        }
        let account = shell.conversation.status_account();
        let stop = Interrupt::default();
        let interrupt = stop.clone();
        let command = self.config.command.clone();
        let worker = thread::Builder::new()
            .spawn(move || {
                hooks::status_line(&command, &cwd, input, account.as_ref(), size, &interrupt)
            })
            .ok()?;
        Some(Run { stop, worker })
    }

    pub fn rows(&self, width: usize, height: usize, colours: Colours) -> Vec<Line<'static>> {
        let pad = self.config.padding.saturating_add(2).min(width);
        let room = width.saturating_sub(2 * pad);
        if room == 0 {
            return Vec::new();
        }
        let base = colours.panel_palette().map(|p| p.secondary);
        self.output
            .lines()
            .take(height)
            .map(|text| {
                let mut spans = vec![Span::raw(" ".repeat(pad))];
                let mut style = base.unwrap_or_default();
                // Keep only foreground SGR. Never send the command's terminal controls
                // through to either backend.
                let mut pieces = text.split("\x1b[");
                let first = pieces.next().unwrap_or_default();
                let mut push = |text: &str, style: Style| {
                    let plain = printable::line(text.to_owned());
                    if !plain.is_empty() {
                        spans.push(Span::styled(plain, style));
                    }
                };
                push(first, style);
                for part in pieces {
                    let Some(end) = part.find(|c: char| c.is_ascii_alphabetic()) else {
                        continue;
                    };
                    if let Some(default) = base.filter(|_| part.as_bytes()[end] == b'm') {
                        style = match part[..end].parse::<u8>() {
                            Ok(code @ 30..=37) => default.fg(Color::Indexed(code - 30)),
                            Ok(code @ 90..=97) => default.fg(Color::Indexed(code - 90 + 8)),
                            _ => default,
                        };
                    }
                    push(&part[end + 1..], style);
                }
                if spans
                    .iter()
                    .skip(1)
                    .map(|s| wrap::cells(&s.content))
                    .sum::<usize>()
                    > room
                {
                    let mut left = room - 1;
                    for i in 1..spans.len() {
                        let text = &spans[i].content;
                        let len = wrap::cells(text);
                        if len <= left {
                            left -= len;
                            continue;
                        }
                        let mut clipped: String = text
                            .graphemes(true)
                            .take_while(|g| {
                                let Some(n) = left.checked_sub(wrap::cells(g)) else {
                                    return false;
                                };
                                left = n;
                                true
                            })
                            .collect();
                        clipped.push('…');
                        spans[i].content = clipped.into();
                        spans.truncate(i + 1);
                        break;
                    }
                }
                Line::from(spans)
            })
            .collect()
    }
}

pub fn classic(line: &Line<'_>) -> String {
    use std::fmt::Write;
    let mut row = String::new();
    for span in &line.spans {
        match span.style.fg {
            Some(Color::Indexed(n)) => {
                let _ = write!(row, "\x1b[38;5;{n}m");
            }
            Some(Color::Rgb(r, g, b)) => {
                let _ = write!(row, "\x1b[38;2;{r};{g};{b}m");
            }
            _ => {}
        }
        row.push_str(&span.content);
        if span.style.fg.is_some() {
            row.push_str("\x1b[0m");
        }
    }
    row
}

#[test]
fn a_changed_settings_file_is_read_once_it_has_rested() {
    let folder = std::env::temp_dir().join(format!("status-files-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("settings.json");
    let mut files = Files {
        paths: vec![file.clone()],
        seen: vec![None],
        due: None,
    };
    let start = Instant::now();
    assert!(!files.changed(start) && files.deadline().is_none());
    std::fs::write(&file, "{}").unwrap();
    assert!(!files.changed(start));
    assert_eq!(files.deadline(), Some(start + SETTLED));
    // Written again before it rested: it waits anew.
    let again = start + SETTLED / 2;
    std::fs::write(&file, r#"{"theme": "auto"}"#).unwrap();
    assert!(!files.changed(again) && !files.changed(start + SETTLED));
    assert!(files.changed(again + SETTLED));
    assert!(!files.changed(again + SETTLED * 2) && files.deadline().is_none());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn only_a_changed_line_starts_anew() {
    let config = |command: &str| settings::StatusLine {
        command: command.into(),
        padding: 0,
        refresh: None,
        hide_vim: false,
    };
    let mut line = StatusLine::new(config("one"));
    line.output = "ONE".into();
    let same = StatusLine::renewed(Some(line), Some(config("one"))).unwrap();
    assert_eq!(same.output, "ONE");
    let other = StatusLine::renewed(Some(same), Some(config("two"))).unwrap();
    assert_eq!(
        (other.output.as_str(), other.config.command.as_str()),
        ("", "two")
    );
    assert!(StatusLine::renewed(Some(other), None).is_none());
}

#[test]
fn the_rows_hold_no_sequence_and_no_direction_mark() {
    let mut line = StatusLine::new(settings::StatusLine {
        command: String::new(),
        padding: 0,
        refresh: None,
        hide_vim: false,
    });
    line.output =
        "\x1b[31mred\x1b[0m \x1b]8;;http://x\x1b\\link\x1b]8;;\x1b\\ \u{202e}rlo a\x07b".into();
    let rows = line.rows(80, 24, Colours::default());
    let text: Vec<String> = rows.iter().map(Line::to_string).collect();
    assert_eq!(text, ["  red link \u{fffd}rlo ab"]);
}
