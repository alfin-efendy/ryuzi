//! /subtask: a fork of the main conversation sent off in the background with a task, whose end
//! comes back as a notification (chunk-wp6gyz7f.js, `call`;
//! fixtures/background/subtask-command-120x40.json).

use super::*;

/// What /subtask without a task answers under its line.
const USAGE: &str = "Usage: /subtask <task>";
/// The same answer as the conversation keeps it, with the comparator's escapes (notified,
/// emptyCommandBlocks).
const USAGE_KEPT: &str = r"Usage: /subtask \<task\>";
/// The comparator's answer when it cannot start the fork (chunk-wp6gyz7f.js): here, a Session
/// without Actions to run it.
const CANNOT_START: &str = "Can't start a subtask yet. Send a message first.";

/// The command's line as the conversation keeps it, with its arguments `args`.
fn command_block(args: &str) -> Content {
    Content::Text(format!(
        "<command-name>/subtask</command-name>\n            <command-message>subtask\
         </command-message>\n            <command-args>{args}</command-args>\n"
    ))
}

/// The command's output as the conversation keeps it.
fn output_block(output: &str) -> Content {
    Content::Text(format!(
        "<local-command-stdout>{output}</local-command-stdout>\n"
    ))
}

impl Conversation {
    /// Runs /subtask, typed as `line`, with `task`. Without a task it answers with its usage.
    /// Otherwise it sends a fork of the conversation so far off in the background with the task
    /// as its directive, on the Session's Model, and shows `⑂ forked <name> (<last 4 of its task
    /// ID>)`; the shell lists it under that name until its notification starts a Turn. The
    /// command's line and output join the conversation after the fork's request was taken, and
    /// go with the next request.
    pub(in super::super) fn subtask(
        &mut self,
        line: String,
        task: &str,
        transcript: &mut Vec<Entry>,
    ) {
        let task = task.trim();
        let output = |text: &str| vec![text.to_owned()];
        if task.is_empty() {
            self.command(&line, &output(USAGE));
            transcript.push(Entry::Submitted {
                line,
                result: output(USAGE),
            });
            let blocks = vec![command_block(""), output_block(USAGE_KEPT)];
            self.chat.append_local(Message::UserBlocks(blocks));
            return;
        }
        let outgoing = match self.chat.fork_request() {
            Ok(outgoing) => outgoing,
            Err(denied) => {
                transcript.push(Entry::Notice(selection::denied(&denied)));
                return;
            }
        };
        let Some((shared, _)) = self.actions.as_ref().filter(|_| self.agents.enabled()) else {
            transcript.push(Entry::Submitted {
                line,
                result: output(CANNOT_START),
            });
            return;
        };
        let request = &outgoing.request;
        let sent = shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .queue_subtask(task, &request.messages, &request.model);
        let shown = match sent {
            Ok(sent) => {
                let tail = &sent.id[sent.id.len().saturating_sub(4)..];
                format!("⑂ forked {} ({tail})", sent.name)
            }
            Err(reason) => reason,
        };
        self.command(&line, &output(&shown));
        transcript.push(Entry::Submitted {
            line,
            result: output(&shown),
        });
        self.launch_agents(Arc::new(outgoing), transcript);
        let blocks = vec![command_block(task), output_block(&shown)];
        self.chat.append_local(Message::UserBlocks(blocks));
    }
}
