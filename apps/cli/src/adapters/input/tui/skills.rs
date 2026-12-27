//! Keeps live contribution discovery and submission checks off the terminal thread.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use super::skill_panel::Skill;
use crate::adapters::input::debug::truthy;
use crate::adapters::output::{commands, plugins, workflows};
use crate::domain::command::{Catalog, Command, Origin};
use crate::domain::looping;

use commands::watch::Watch;

/// The source selected in the composer, with the exact name and arguments the user entered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub command: Command,
    pub args: String,
    pub line: String,
}

impl Invocation {
    pub fn typed(&self) -> &str {
        self.line
            .strip_prefix('/')
            .and_then(|line| line.split_whitespace().next())
            .unwrap_or_default()
    }
}

enum Request {
    Input,
    /// A command's file changed that nothing watches.
    Refresh,
    Reload(String),
    Check {
        invocation: Invocation,
        transfer: bool,
        discovered: bool,
    },
}

pub(super) enum Refusal {
    Missing,
    Replaced,
}

pub(super) enum Update {
    Catalog(Catalog, Option<String>),
    Checked {
        invocation: Invocation,
        transfer: bool,
        expanded: Result<(String, String), Refusal>,
    },
}

pub(super) struct Skills {
    pub catalog: Catalog,
    requests: Sender<Request>,
    updates: Receiver<Update>,
    input: Arc<Mutex<Option<Instant>>>,
    pub pending: bool,
}

pub(super) fn panel_entries(catalog: &Catalog) -> Vec<Skill> {
    let mut skills: Vec<_> = catalog.skills().collect();
    skills.sort_by_key(|command| {
        let group = match command.origin {
            Origin::Project => 0,
            Origin::User => 1,
            _ => 2,
        };
        (group, &command.name)
    });
    skills
        .into_iter()
        .map(|command| {
            let mut description = command.description.as_str();
            let source = match command.origin {
                Origin::Project => "project",
                Origin::User => "user",
                Origin::Plugin => {
                    // plugin::command prefixes the menu description with the plugin name.
                    let plugin = command.name.split(':').next().unwrap();
                    description = description
                        .strip_prefix(&format!("({plugin}) "))
                        .unwrap_or(description);
                    plugin
                }
                Origin::Local | Origin::Prompt => unreachable!("built-ins have no skill file"),
            };
            let mut text = command.name.clone();
            if !description.is_empty() {
                text.push(' ');
                text.push_str(description);
            }
            Skill {
                name: command.name.replace(char::is_control, ""),
                source: source.replace(char::is_control, ""),
                text,
            }
        })
        .collect()
}

impl Skills {
    pub fn start(
        workspace: PathBuf,
        data_dir: Option<PathBuf>,
        plugin_dirs: Vec<String>,
        plugin_commands: Vec<Command>,
        wake: impl Fn() + Send + 'static,
    ) -> Skills {
        let watch = Watch::new(&workspace, data_dir.as_deref(), Instant::now());
        let catalog = catalog(&workspace, data_dir.as_deref(), &watch, plugin_commands);
        let (requests, work) = mpsc::channel();
        let (publish, updates) = mpsc::channel();
        let input = Arc::new(Mutex::new(None));
        let worker_input = input.clone();
        thread::spawn(move || {
            let worker = Watcher {
                workspace,
                data_dir,
                plugin_dirs,
                watch,
            };
            worker.run(work, &worker_input, &|update| {
                if publish.send(update).is_ok() {
                    wake();
                }
            });
        });
        Skills {
            catalog,
            requests,
            updates,
            input,
            pending: false,
        }
    }

    pub fn input(&self, now: Instant) {
        // Keep at most one queued notification even if disk I/O is slow.
        if self.input.lock().unwrap().replace(now).is_none() {
            let _ = self.requests.send(Request::Input);
        }
    }

    /// Reads the commands again.
    pub fn refresh(&self) {
        let _ = self.requests.send(Request::Refresh);
    }

    pub fn reload(&mut self, line: String) {
        self.pending = self.requests.send(Request::Reload(line)).is_ok();
    }

    pub fn check(&mut self, invocation: Invocation, transfer: bool) {
        let discovered = self
            .catalog
            .discovered()
            .iter()
            .any(|skill| skill.same_entry(&invocation.command));
        self.pending = self
            .requests
            .send(Request::Check {
                invocation,
                transfer,
                discovered,
            })
            .is_ok();
    }

    pub fn update(&mut self) -> Option<Update> {
        let update = self.updates.try_recv().ok()?;
        if matches!(update, Update::Checked { .. } | Update::Catalog(_, Some(_))) {
            self.pending = false;
        }
        Some(update)
    }
}

struct Watcher {
    workspace: PathBuf,
    data_dir: Option<PathBuf>,
    plugin_dirs: Vec<String>,
    watch: Watch,
}

impl Watcher {
    fn run(
        mut self,
        requests: Receiver<Request>,
        input: &Mutex<Option<Instant>>,
        publish: &impl Fn(Update),
    ) {
        loop {
            let next = match self.watch.deadline() {
                Some(at) => requests.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => requests.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let now = Instant::now();
            match next {
                Ok(Request::Input) => {
                    let last = input.lock().unwrap().take();
                    if last.is_some_and(|last| {
                        self.watch
                            .input(&self.workspace, self.data_dir.as_deref(), last)
                    }) {
                        publish(Update::Catalog(self.catalog(), None));
                    }
                }
                Ok(Request::Refresh) => publish(Update::Catalog(self.catalog(), None)),
                Ok(Request::Reload(line)) => {
                    self.watch
                        .discover(&self.workspace, self.data_dir.as_deref(), now);
                    publish(Update::Catalog(self.catalog(), Some(line)));
                }
                Ok(Request::Check {
                    invocation,
                    transfer,
                    discovered,
                }) => {
                    let expanded = self.expand(&invocation, discovered);
                    if expanded.is_err() {
                        publish(Update::Catalog(self.catalog(), None));
                    }
                    publish(Update::Checked {
                        invocation,
                        transfer,
                        expanded,
                    });
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if self.watch.poll(Instant::now()) {
                publish(Update::Catalog(self.catalog(), None));
            }
        }
    }

    fn catalog(&self) -> Catalog {
        catalog(
            &self.workspace,
            self.data_dir.as_deref(),
            &self.watch,
            plugins::prompt_commands(&self.workspace, self.data_dir.as_deref(), &self.plugin_dirs),
        )
    }

    fn expand(
        &self,
        invocation: &Invocation,
        discovered: bool,
    ) -> Result<(String, String), Refusal> {
        let file = invocation.command.file.as_ref();
        let workflow = file.is_some_and(|file| file.workflow.is_some());
        let mut fresh = if workflow || invocation.command.origin == Origin::Plugin {
            // A name's workflow is decided by all the definitions, and plugin manifests can
            // change the name, location or enablement of the selected file.
            self.catalog()
        } else {
            let (user, project) = commands::named(
                &self.workspace,
                self.data_dir.as_deref(),
                |folder| self.watch.watches(folder),
                invocation.typed(),
            );
            Catalog::new(user, project, false)
        };
        // Read discoveries are outside the watched roots. Recheck the selected file in
        // expand, still giving any newly listed command precedence.
        if discovered {
            fresh.add_discovered(vec![invocation.command.clone()]);
        }
        let current = fresh.find(invocation.typed()).ok_or(Refusal::Missing)?;
        if !invocation.command.same_entry(current) {
            return Err(Refusal::Replaced);
        }
        commands::expand(current, &invocation.args).ok_or(Refusal::Missing)
    }
}

fn catalog(
    workspace: &Path,
    data_dir: Option<&Path>,
    watch: &Watch,
    plugins: Vec<Command>,
) -> Catalog {
    let (user, project) =
        commands::contributions(workspace, data_dir, |folder| watch.watches(folder));
    let catalog = Catalog::new(user, project, false)
        .with_workflows(workflows::commands(workspace, false))
        .with_plugins(plugins);
    // With the Cron tools off there is no /loop (fixtures/background/loop-print.json,
    // loop-cron-off).
    match truthy(std::env::var("RYUZI_DISABLE_CRON").ok()) {
        true => catalog.without(looping::NAME),
        false => catalog,
    }
}
