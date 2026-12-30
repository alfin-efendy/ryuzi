//! Pure decisions and the data they work on, free of terminal, network and filesystem I/O: the
//! rules of a Turn, of opening a Workspace, of a Model's identity and of the renderer a launch
//! falls back to after a failed fullscreen start, of finding a command, an agent or a mention, of
//! naming a plugin's contributions and deciding whether it loads, of
//! whether an Action may run, of what an observer is told of the conversation it watches,
//! of where a background job stands and what to call it,
//! of the context a request carries and the instruction files' text,
//! of a file change's line diff, of what a shell command changed and of a repository's uncommitted
//! changes, of checking structured output against its JSON Schema, of
//! reading a Session back from its journal, of what a shell command did to a Git repository, and
//! of the terminal the shell runs in and what `/terminal-setup` does there, of naming a
//! Session's git worktree, of launching a background Session and of what it may write, of what
//! `/batch` and `/loop` ask for, of when a dynamic loop wakes, of a Session's inbox for local
//! peers, of the messages between the Sessions of a machine, and of the pictures a request carries
//! after a Provider refused one for its size, of when a sub-agent may go to another Provider, and of
//! an account's own limit and the words for it.

pub mod account_limit;
pub mod action;
pub mod agent;
pub mod agent_message;
pub mod background;
pub mod batch;
pub mod command;
pub mod context;
pub mod cron;
pub mod cross_session;
pub mod fuzzy;
pub mod image;
pub mod instructions;
pub mod isolation;
pub mod job_report;
pub mod journal;
pub mod json_schema;
pub mod looping;
pub mod mention;
pub mod model;
pub mod notebook;
pub mod observer;
pub mod orchestration;
pub mod patch;
pub mod peer;
pub mod permission;
pub mod plugin;
pub mod proactivity;
pub mod release;
pub mod removal;
pub mod renderer;
pub mod retry;
pub mod rewind;
pub mod secret;
pub mod session;
pub mod shell_diff;
pub mod statusline;
pub mod teammate;
pub mod terminal;
pub mod turn;
pub mod vcs;
pub mod wakeup;
pub mod workflow_command;
pub mod working_diff;
pub mod workspace;
pub mod worktree;
