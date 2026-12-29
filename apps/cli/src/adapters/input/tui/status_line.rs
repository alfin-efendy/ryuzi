//! A trusted shell's status command (fixtures/terminal/status-line-120x40.json).
use super::shell::Shell;
use super::{printable, theme::Colours, wrap};
use crate::adapters::output::{hooks, journal, settings};
use crate::application::retry::Interrupt;
use crate::domain::permission::{Mode, Source};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use serde_json::json;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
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

/// How often the settings files are looked at. The comparator shows a line set from outside about
/// 1.5 s after the write (fixtures/terminal/statusline-setup-120x40.json, live-set).
const LOOK: Duration = Duration::from_secs(1);
/// How long the settings files rest before they are read, so that a file another program is still
/// writing is not read.
const SETTLED: Duration = Duration::from_millis(500);

/// The status line of the settings files of a folder, read again when they change: a line set
/// while the shell stands idle shows without a key (live-set, live-replaced and live-removed). A
/// thread of its own looks at the files, so that a slow disk holds up no frame.
pub(super) struct Files {
    folders: Sender<Option<PathBuf>>,
    lines: Receiver<Option<settings::StatusLine>>,
}

impl Files {
    /// Watches the settings files of `folder`, and calls `wake` with each change. The files as
    /// they are now are the caller's to read, after this.
    pub fn watch(folder: PathBuf, wake: impl Fn() + Send + 'static) -> Self {
        let mut look = Look::at(Some(folder));
        let (folders, moved) = mpsc::channel();
        let (publish, lines) = mpsc::channel();
        thread::spawn(move || loop {
            match moved.recv_timeout(if look.rests { SETTLED } else { LOOK }) {
                Ok(folder) => look.follow(folder),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if look.settled() {
                if publish.send(look.line()).is_err() {
                    return;
                }
                wake();
            }
        });
        Self { folders, lines }
    }

    /// Goes on with the files of `folder`, or with no line where it is not trusted.
    pub fn follow(&self, folder: Option<PathBuf>) {
        let _ = self.folders.send(folder);
    }

    /// The line the files give since the last call, if they changed.
    pub fn changed(&self) -> Option<Option<settings::StatusLine>> {
        self.lines.try_iter().last()
    }
}

/// The settings files as the watching thread last saw them.
struct Look {
    folder: Option<PathBuf>,
    seen: Vec<Option<(SystemTime, u64)>>,
    /// They changed, and are read once a look finds them as the last one did.
    rests: bool,
}

impl Look {
    fn at(folder: Option<PathBuf>) -> Self {
        let mut look = Self {
            folder,
            seen: Vec::new(),
            rests: false,
        };
        look.seen = look.stamps();
        look
    }

    fn follow(&mut self, folder: Option<PathBuf>) {
        *self = Self::at(folder);
        self.rests = true;
    }

    fn stamps(&self) -> Vec<Option<(SystemTime, u64)>> {
        let sources = [Source::User, Source::Project, Source::Local];
        let files = (self.folder.iter())
            .flat_map(|folder| sources.map(|source| settings::source_file(folder, source)));
        files
            .map(|file| {
                let stat = std::fs::metadata(file?).ok()?;
                Some((stat.modified().ok()?, stat.len()))
            })
            .collect()
    }

    /// Whether the files changed and have rested since the last look.
    fn settled(&mut self) -> bool {
        let stamps = self.stamps();
        if stamps != self.seen {
            self.seen = stamps;
            self.rests = true;
            return false;
        }
        std::mem::take(&mut self.rests)
    }

    fn line(&self) -> Option<settings::StatusLine> {
        settings::terminal_settings(self.folder.as_ref()?).status_line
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

    /// The line `config` gives in place of `line`. Another command runs at once, and a run of the
    /// old one is stopped, not waited for. What the old one showed stays until the new one has
    /// ended (live-replaced-slowly and live-old-running).
    pub fn renewed(line: Option<Self>, config: Option<settings::StatusLine>) -> Option<Self> {
        let Some(mut line) = line else {
            return config.map(Self::new);
        };
        if config.as_ref().map(|new| &new.command) != Some(&line.config.command) {
            if let Some(run) = line.running.take() {
                run.stop.set();
            }
            line.previous = None;
        }
        let config = config?;
        if config.refresh != line.config.refresh {
            line.refresh = config.refresh.and_then(|d| Instant::now().checked_add(d));
        }
        line.config = config;
        Some(line)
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
    std::fs::create_dir_all(folder.join(".ryuzi")).unwrap();
    let write = |command: &str| {
        let text = json!({"statusLine": {"type": "command", "command": command}});
        std::fs::write(folder.join(".ryuzi/settings.json"), text.to_string()).unwrap();
    };
    let command = |look: &Look| look.line().map(|line| line.command);
    let mut look = Look::at(Some(folder.clone()));
    assert!(!look.settled() && !look.rests);
    write("one");
    assert!(!look.settled() && look.rests);
    // Written again before it rested: it waits anew.
    write("another");
    assert!(!look.settled());
    assert!(look.settled() && !look.settled());
    assert_eq!(command(&look).as_deref(), Some("another"));
    // A folder that is not trusted gives no line, also none of the user's own.
    look.follow(None);
    assert!(look.settled() && !look.settled());
    assert_eq!(command(&look), None);
    look.follow(Some(folder.clone()));
    assert!(look.settled());
    assert_eq!(command(&look).as_deref(), Some("another"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[cfg(test)]
fn configured(command: &str) -> settings::StatusLine {
    settings::StatusLine {
        command: command.into(),
        padding: 0,
        refresh: None,
        hide_vim: false,
    }
}

/// live-replaced-slowly and live-old-running: the old text stays for the new command's first run,
/// and the old command is told to stop without holding up the frame until it has.
#[test]
fn another_command_takes_over_and_the_old_one_is_stopped() {
    let running = || {
        let (stop, (ended, waits)) = (Interrupt::default(), mpsc::channel::<()>());
        let worker = thread::spawn(move || {
            let _ = waits.recv();
            None
        });
        (ended, stop.clone(), Run { stop, worker })
    };
    let mut line = StatusLine::new(configured("one"));
    line.output = "ONE".into();
    let (_held, stop, run) = running();
    line.running = Some(run);
    // The same command goes on, also with another padding.
    let config = settings::StatusLine {
        padding: 3,
        ..configured("one")
    };
    let line = StatusLine::renewed(Some(line), Some(config)).unwrap();
    assert!(line.running.is_some() && !stop.is_set());
    assert_eq!(line.config.padding, 3);

    let mut line = StatusLine::renewed(Some(line), Some(configured("two"))).unwrap();
    assert!(line.running.is_none() && line.previous.is_none() && stop.is_set());
    assert_eq!(
        (line.output.as_str(), line.config.command.as_str()),
        ("ONE", "two")
    );

    let (_held, stop, run) = running();
    line.running = Some(run);
    assert!(StatusLine::renewed(Some(line), None).is_none());
    assert!(stop.is_set());
}

#[test]
fn the_rows_hold_no_sequence_and_no_direction_mark() {
    let mut line = StatusLine::new(configured(""));
    line.output =
        "\x1b[31mred\x1b[0m \x1b]8;;http://x\x1b\\link\x1b]8;;\x1b\\ \u{202e}rlo a\x07b".into();
    let rows = line.rows(80, 24, Colours::default());
    let text: Vec<String> = rows.iter().map(Line::to_string).collect();
    assert_eq!(text, ["  red link \u{fffd}rlo ab"]);
}
