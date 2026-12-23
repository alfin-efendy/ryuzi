//! /list-agents: this Session's name and the sub-agents a message can reach, printed under the
//! command's line, and kept for the Model as a command it did not see
//! (fixtures/background/list-agents-command-120x40.json; chunk-p24nzdnr.js, chunk-07twfa50.js).

use super::*;
use crate::adapters::output::daemon::LocalPeers;
use crate::application::tools::messaging;
use std::path::Path;

/// Ryuzi's own caveat before a command the user ran in the shell (ADR 0025; facts: the user ran
/// it directly, it asks nothing of the Model, its output went to the user, it stays as context).
pub(super) const CAVEAT: &str =
    "<local-command-caveat>The user ran the command below in Ryuzi directly: it \
                      is no request for you to act on. Its output went straight to the user. It \
                      stays here as context for the later messages.</local-command-caveat>\n";

/// Ryuzi's own reminder after it (facts: the output of /list-agents was shown to the user and
/// not to the Model; ListAgents shows what it lists).
const REMINDER: &str = "<system-reminder>\nThe output of /list-agents went to the user, not to \
                        you. Call ListAgents to see what it lists.\n</system-reminder>\n";

/// The command's line as the conversation keeps it (commandBlocks, block 2).
const COMMAND: &str = "<command-name>/list-agents</command-name>\n            \
                       <command-message>list-agents</command-message>\n            \
                       <command-args></command-args>\n";

impl Conversation {
    /// Runs /list-agents, typed as `line`: prints the listing under the line, records it, and
    /// keeps the command for the next request.
    pub(in super::super) fn list_agents(&mut self, line: String, transcript: &mut Vec<Entry>) {
        let text = match &self.actions {
            Some((shared, _)) => shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .list_agents_text(),
            None => {
                let root = self.places.as_ref().and_then(|places| places.root());
                let root = root.map(Path::to_path_buf).unwrap_or_default();
                let peers = messaging::sessions(&LocalPeers::default());
                let identity = messaging::identity(&root);
                messaging::command_text(&identity, &[], &peers, Instant::now())
            }
        };
        let result: Vec<String> = text.lines().map(str::to_owned).collect();
        self.command(&line, &result);
        transcript.push(Entry::Submitted { line, result });
        let blocks = [CAVEAT, COMMAND, REMINDER].map(|text| Content::Text(text.to_owned()));
        self.chat.append_local(Message::UserBlocks(blocks.to_vec()));
    }
}
