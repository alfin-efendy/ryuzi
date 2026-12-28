//! Run and boot: the shell's launch inputs from the command line, its run in the console, and
//! the renderer's boot record.

use std::env;
use std::fmt;
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use super::building::session;
use super::terminal::{Console, Event};
use super::{cli, glyphs, reader, view};
use crate::adapters::input::debug::{self, Level};
use crate::adapters::input::session::Opened;
use crate::adapters::output::{daemon, frame_timing, mcp, process, profile, settings, temporary};
use crate::application::chat::{Chat, Credential};
use crate::application::workspace::{Opening, Profile};
use crate::domain::context::SystemOptions;
use crate::domain::permission;
use crate::domain::renderer::{self, Launch, Pending, Renderer, Variables, Verdict, HEALTHY_AFTER};
use crate::domain::terminal;

/// The Models the launch names outside the settings files.
pub struct Models {
    pub effort: crate::adapters::output::catalog::Effort,
    /// `--model`.
    pub option: Option<String>,
    /// The Model family the definition of the main conversation's agent names, without `--model`.
    pub family: Option<String>,
    /// `ANTHROPIC_MODEL` in the process environment.
    pub environment: Option<String>,
}

/// A key the environment gives a Provider. An interactive launch uses it only once the user
/// approved it (ADR 0010), ahead of a saved one, and never saves it.
pub struct EnvironmentKey {
    pub provider: &'static str,
    pub variable: &'static str,
    pub credential: Credential,
}

/// Why the engine opened no Session for the shell, reported in its words alone, as print mode
/// does (fixtures/background/bg-launch-options-piped.json, `refusals`, agent-missing).
#[derive(Debug)]
pub(super) struct NotOpened(pub(super) String);

impl fmt::Display for NotOpened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NotOpened {}

/// Runs the shell in the console that stdin and stdout are attached to, as the command line
/// `launch`es it.
pub fn run<P: Profile>(opening: Opening<P>, launch: Launched) -> ExitCode {
    temporary::create_directory();
    glyphs::select(terminal::unicode(|name| env::var(name).ok()));
    start_frame_timing();
    // The screen-reader mode draws on the main screen, as the classic renderer does, and leaves
    // the boot record of the fullscreen renderer alone.
    let (renderer, mut boot) =
        match reader::Settings::read(launch.screen_reader, |name| env::var(name).ok()) {
            Some(_) => (Renderer::Classic, Boot::default()),
            None => start_renderer(launch.hosted.is_some()),
        };
    let ended = Console::open().and_then(|mut console| {
        let ending = session(&mut console, opening, renderer, launch, &mut boot)?;
        match &ending.block {
            Some(block) => console.close_with_block(block)?,
            None => console.close(&ending.message, ending.spare_row)?,
        }
        // The last write to the global state file comes after the console input is back in
        // cooked mode and before the mode the shell started with returns.
        boot.end();
        Ok(ending)
    });
    match ended {
        Ok(ending) => {
            // The Session's commands ended with the shell, and the terminal is the person's again.
            if let Some((worktree, parting)) = ending.worktree {
                parting.carry_out(&worktree);
            }
            if let Some(short) = ending.agents {
                return super::agent_view::from_shell(&short);
            }
            ExitCode::from(ending.code)
        }
        Err(error) => {
            match error.get_ref().is_some_and(|error| error.is::<NotOpened>()) {
                true => cli::report(error),
                false => cli::report(format_args!("{}: {error}", view::COMMAND)),
            }
            ExitCode::FAILURE
        }
    }
}

/// Logs each frame's timing to the file `RYUZI_FRAME_TIMING_LOG` names, when it names one
/// (fixtures/terminal/screen-diagnostics-120x40.json).
fn start_frame_timing() {
    if let Some(path) = env::var_os("RYUZI_FRAME_TIMING_LOG").filter(|path| !path.is_empty()) {
        let every = env::var("RYUZI_FRAME_TIMING_SAMPLE_EVERY").ok();
        frame_timing::start(Path::new(&path), every.as_deref());
    }
}

/// The renderer this launch starts in, and its boot entry. The renderer variables choose first
/// (fixtures/terminal/renderer-variables-120x40.json): flicker-free rendering asked for by the
/// environment starts the fullscreen renderer without reading or writing the boot record. Otherwise
/// the boot record is read and tidied; when the settings ask for the fullscreen renderer and a
/// fullscreen start failed, this launch uses the classic one and says why on stderr.
///
/// A `hosted` shell, a background Session's, is always fullscreen (chunk-2h7h8xbz.js `gm`,
/// `bg_forced_on`). It leaves the boot record alone too: a worker that crashes or is stopped
/// says nothing about the renderer. The screen-reader mode is chosen before this function.
fn start_renderer(hosted: bool) -> (Renderer, Boot) {
    // `RYUZI_NEW_RENDERER`, `RYUZI_DISABLE_VIRTUAL_SCROLL` and `RYUZI_ALT_SCREEN_FULL_REPAINT`
    // leave the buffer, rows and modes unchanged in the recorded launches, including the 60-line
    // reply (renderer-variables-120x40.json, cases e): they are not read.
    let disable_alternate_screen = env::var("RYUZI_DISABLE_ALTERNATE_SCREEN").ok();
    let no_flicker = env::var("RYUZI_NO_FLICKER").ok();
    // The trial the offer's `Yes, try it` hands on is read once and not passed to the processes
    // this launch starts (chunk-2h7h8xbz.js, latchFromEnv).
    let trial = renderer::is_trial(env::var("RYUZI_TUI_TRIAL").ok().as_deref());
    env::remove_var("RYUZI_TUI_TRIAL");
    // /tui's answer also belongs only to the launch that received it.
    env::remove_var("RYUZI_TUI_ASKED");
    if hosted {
        return (Renderer::Fullscreen, Boot::unrecorded());
    }
    let chosen = renderer::by_environment(&Variables {
        disable_alternate_screen: disable_alternate_screen.as_deref(),
        no_flicker: no_flicker.as_deref(),
    });
    checked_renderer(chosen, trial)
}

fn checked_renderer(chosen: Option<Renderer>, trial: bool) -> (Renderer, Boot) {
    if chosen == Some(Renderer::Fullscreen) {
        let boot = Boot::unrecorded();
        boot.trial.set(trial);
        return (Renderer::Fullscreen, boot);
    }
    let host = process::host_name();
    let launch = Launch {
        now: process::now_ms(),
        version: view::VERSION,
        host: &host,
        platform: process::platform(),
        pid: std::process::id(),
    };
    let verdict = profile::change_boot_record(|record| {
        let (next, verdict) = renderer::check(record, &launch, process::gone);
        *record = next;
        verdict
    })
    .unwrap_or(Verdict::Clear);
    if chosen == Some(Renderer::Classic) || settings::user_renderer() == Renderer::Classic {
        return (Renderer::Classic, Boot::default());
    }
    let notice = match verdict {
        Verdict::Strike => Some(view::strike_notice()),
        Verdict::Tripped => Some(view::tripped_notice()),
        _ => None,
    };
    if let Some(notice) = notice {
        eprintln!("{notice}");
    }
    let renderer = match verdict.classic() {
        true => Renderer::Classic,
        false => Renderer::Fullscreen,
    };
    let boot = Boot::default();
    boot.trial.set(trial && renderer == Renderer::Fullscreen);
    (renderer, boot)
}

/// This launch's entry in the boot record: written before the first fullscreen frame and
/// cleared once the renderer is healthy, when it is left for the classic one, or at a clean exit.
#[derive(Default)]
pub(super) struct Boot {
    armed: std::cell::Cell<bool>,
    healthy_at: Option<Instant>,
    /// The launch writes no entry: the environment chose the fullscreen renderer.
    unrecorded: bool,
    /// A trial of the fullscreen renderer, kept in the `tui` setting once it is healthy or ends
    /// cleanly (fixtures/terminal/fullscreen-offer-120x40.json, launches b-trial and
    /// b-trial-early); a trial killed before that keeps nothing (b-trial-killed).
    trial: std::cell::Cell<bool>,
}

impl Boot {
    fn unrecorded() -> Boot {
        Boot {
            unrecorded: true,
            ..Boot::default()
        }
    }

    pub(super) fn arm(&mut self) {
        if self.unrecorded {
            return;
        }
        let entry = Pending {
            pid: std::process::id(),
            started_at: process::now_ms(),
            version: view::VERSION.into(),
            host: process::host_name(),
            platform: process::platform().into(),
        };
        let _ = profile::change_boot_record(|record| record.arm(entry));
        self.armed.set(true);
        self.healthy_at = None;
    }

    /// The first fullscreen frame is drawn.
    pub(super) fn drawn(&mut self, now: Instant) {
        if self.armed.get() && self.healthy_at.is_none() {
            self.healthy_at = Some(now + HEALTHY_AFTER);
        }
    }

    fn deadline(&self) -> Option<Instant> {
        self.healthy_at.filter(|_| self.armed.get())
    }

    /// Keep the fullscreen health check alive while a panel owns input.
    pub(super) fn next(
        &self,
        console: &mut Console,
        deadline: Option<Instant>,
    ) -> io::Result<Option<Event>> {
        let until = deadline.into_iter().chain(self.deadline()).min();
        let event = console.next(until)?;
        let now = Instant::now();
        if self.deadline().is_some_and(|healthy| now >= healthy) {
            self.end();
        }
        Ok(event)
    }

    pub(super) fn end(&self) {
        let armed = self.armed.replace(false);
        if armed {
            let pid = std::process::id();
            let _ = profile::change_boot_record(|record| record.disarm(pid));
        }
        if self.trial.replace(false) {
            match settings::save_renderer_trial(armed || self.unrecorded) {
                Ok(true) => count_offer(|seen| seen.max(renderer::OFFER_SEEN_LIMIT)),
                Ok(false) => {}
                Err(error) => {
                    debug::try_log(Level::Error, &format!("Saving fullscreen trial: {error}"))
                }
            }
        }
    }

    /// The relaunch drops the overrides before checking for failed starts (kCr and OWl).
    pub(super) fn start_trial(&mut self) -> Renderer {
        env::remove_var("RYUZI_NO_FLICKER");
        env::remove_var("RYUZI_DISABLE_ALTERNATE_SCREEN");
        env::remove_var("RYUZI_FORCE_FULLSCREEN_UPSELL");
        let (renderer, boot) = checked_renderer(None, true);
        *self = boot;
        renderer
    }

    /// A failed handoff is neither a healthy start nor a dead process.
    pub(super) fn cancel_trial(&self) {
        self.trial.set(false);
        if self.armed.replace(false) {
            let pid = std::process::id();
            if let Err(error) = profile::change_boot_record(|record| {
                record.pending.retain(|entry| entry.pid != pid);
            }) {
                debug::try_log(
                    Level::Error,
                    &format!("Removing failed fullscreen trial: {error}"),
                );
            }
        }
    }
}

pub(super) fn count_offer(change: impl FnOnce(u64) -> u64) {
    if let Err(error) = profile::change_offer_seen(change) {
        debug::try_log(
            Level::Error,
            &format!("Saving fullscreen offer count: {error}"),
        );
    }
}

/// What the command line gives the shell: its commands unless `slash_commands` is false, `chat`'s
/// Providers and the Model `models` or the settings files name, if any, the environment's `key`,
/// if the user approves it, the permissions, the Session `opened`, new or reopened from its
/// journal, the `--plugin-dir` folders, and the launch's options as the exit's resume command
/// repeats them.
pub struct Launched {
    pub slash_commands: bool,
    pub chat: Chat,
    pub models: Models,
    pub key: Vec<EnvironmentKey>,
    pub permissions: permission::Launch,
    pub system: SystemOptions,
    pub fallback: Option<String>,
    pub reopen: cli::Reopen,
    /// Bare `--resume` defers opening until the picker returns a selection.
    /// An unknown ID is reported after workspace trust (tty-resume-unknown-id).
    pub opened: Result<Option<Opened>, String>,
    pub plugin_dirs: Vec<String>,
    pub servers: Vec<(String, mcp::ShellConfig)>,
    pub strict_mcp_config: bool,
    pub resume_flags: String,
    /// The text of `--prefill`, the draft at launch.
    pub prefill: Option<String>,
    /// `--ax-screen-reader`.
    pub screen_reader: bool,
    /// The definitions of `--agents` and the agent the main conversation runs as.
    pub agents: crate::application::assembly::LaunchAgents,
    /// The background job this shell is the Session of, when its worker started it.
    pub hosted: Option<Hosted>,
    /// The worktree this launch entered with `-w`.
    pub worktree: Option<crate::domain::worktree::Session>,
    /// The Session's inbox for local peers, bound before the console opened.
    pub inbox: Option<daemon::Inbox>,
    /// The options of this launch that a Session it hands over with `/background` takes too.
    pub relaunch: Vec<String>,
}

/// A background Session's shell (ADR 0089): the short id of its job and the prompt it submits
/// at once, if it was given one.
pub struct Hosted {
    pub job: String,
    pub prompt: Option<String>,
    /// Whether it answers the Turn the shell that handed it over left unanswered.
    pub reply: bool,
    /// Whether the agent view dispatched it with options.
    pub from_view: bool,
    /// Whether the folders its `--add-dir` names are agreed to: the view's or the `--bg` launch's
    /// person is not at this shell to be asked about them.
    pub folders_agreed: bool,
    /// The effort level the view's or the launch's `--effort` names, or the person chose in the
    /// shell that handed the Session over.
    pub effort: Option<String>,
}

impl Hosted {
    /// The name the Session registers under: its job's name, the prompt it was launched with, its
    /// job's first task, or its job's id. A restarted Session so keeps its name.
    pub fn name(&self) -> String {
        daemon::job_name(&self.job)
            .or_else(|| self.prompt.clone())
            .unwrap_or_else(|| self.job.clone())
    }

    /// What the job keeps for its Session's next process: what the shell that handed it over sent
    /// along, if one did, and the accounts it was on.
    pub(super) fn carried(&self) -> Option<crate::domain::background::Carried> {
        daemon::carried(&daemon::Profile::current()?, &self.job)
    }

    /// Whether a shell handed the Session over.
    pub(super) fn handed_over(&self) -> bool {
        let job = daemon::Profile::current().and_then(|profile| daemon::job(&profile, &self.job));
        job.is_some_and(|record| record["interactiveLineage"] == true)
    }

    /// Registers the Session `session_id` while it waits in `workspace` before its shell opens:
    /// with no status at the session picker (bg-resume.json `expected.partialId`), or `asking` a
    /// question, and so `waiting`.
    pub(super) fn waiting(
        &self,
        session_id: &str,
        workspace: &std::path::Path,
        asking: bool,
    ) -> Option<daemon::Registration> {
        let name = self.name();
        daemon::Registration::before_shell(&self.job, session_id, workspace, &name, asking)
    }
}
