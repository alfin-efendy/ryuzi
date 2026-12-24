//! A trusted shell's status command (fixtures/terminal/status-line-120x40.json).
use super::shell::Shell;
use super::{printable, theme::Colours, wrap};
use crate::adapters::output::{hooks, journal, settings};
use crate::application::retry::Interrupt;
use crate::domain::permission::Mode;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use serde_json::json;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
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
