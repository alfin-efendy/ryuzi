//! The interactive shell (seam S2). The decisions that open a Workspace are drawn inline on the
//! main screen, where the shell's first output starts. The composer then opens in the renderer the
//! user settings ask for: the fullscreen renderer in the alternate screen, or the classic one
//! inline on the main screen, which a launch also falls back to after a fullscreen start failed
//! (ADR 0015 for what that leaves in the global state file).

mod agent_view;
mod background_exit;
mod background_panel;
mod boot;
mod building;
mod cancellation;
mod combo_builder;
mod composer;
mod connect;
mod conversation;
mod departure;
mod dialogs;
mod diff_panel;
mod draft;
mod editor;
mod effort_panel;
mod export;
mod footer;
mod fullscreen_offer;
mod glyphs;
mod grouped;
mod help;
mod hidden;
mod highlight;
mod hooks_panel;
mod inline;
mod javascript;
mod joined;
mod keybindings;
mod keys;
mod markdown;
mod mcp_panel;
mod memory;
mod mentions;
mod menu;
mod mermaid;
mod model_picker;
mod onboarding;
mod option_clicks;
mod option_hover;
mod own_colours;
mod peer_review;
mod permissions;
mod plan;
mod plugin_panel;
mod powerup;
mod printable;
mod prompt_cleaning;
mod question;
mod reader;
mod reply_links;
mod result_clicks;
mod resume;
mod rewind;
mod selection;
mod shell;
mod skill_panel;
mod skills;
mod spelling;
mod status;
mod status_line;
mod subagent_line;
mod terminal;
mod terminal_setup;
mod theme;
mod tmux;
mod tool_hooks;
mod typing;
mod view;
mod wheel;
mod workflow_warning;
mod worktree_exit;
mod wrap;
mod yes_no;

use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Terminal;

use super::cli;
use super::session as sessions;
use crate::adapters::output::{history, process, profile, settings, temporary};
use crate::application::chat::Chat;
use crate::application::model::ModelSources;
use crate::domain::command::Catalog;
pub use agent_view::{from_session as agent_view_from, open as agent_view};
use boot::Boot;
pub use boot::{run, EnvironmentKey, Hosted, Launched, Models};
use composer::{Composer, Effect, EXIT_WINDOW};
#[cfg(test)]
use dialogs::Answer;
use keys::{Input, Key};
pub use terminal::name_console;
use terminal::{Console, Event};
pub use theme::takes_colours;
use view::Entry;

/// How the shell ends: its exit status, the lines printed below what it left on screen,
/// whether a blank row stays below the cursor after them, and what then becomes of the worktree
/// the Session was in.
struct Ending {
    code: u8,
    message: Vec<String>,
    spare_row: bool,
    /// Lines written where the shell's screen began, in place of `message`.
    block: Option<String>,
    /// The short id of the Session the shell left for the agent view, which this process shows
    /// next.
    agents: Option<String>,
    worktree: Option<(crate::domain::worktree::Session, worktree_exit::Parting)>,
}

fn quit(code: u8) -> Ending {
    Ending {
        code,
        message: Vec::new(),
        spare_row: false,
        block: None,
        agents: None,
        worktree: None,
    }
}

#[cfg(test)]
#[path = "../../../tests/common/refused_port.rs"]
mod refused_port;
#[cfg(test)]
mod tests;
