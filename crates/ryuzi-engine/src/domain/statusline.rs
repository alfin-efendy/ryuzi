//! `/statusline [text]`, a prompt command only the user starts, in the shell
//! (fixtures/terminal/statusline-setup-120x40.json; chunk-apeq4vjx.js, `statusline`, with
//! `disableNonInteractive` and `disableModelInvocation` true). The agent it asks for, its argument
//! and what it may do unasked are the comparator's; every sentence is Ryuzi's own (ADR 0025,
//! ADR 0079).

use super::permission::Rule;

/// The command's name.
pub const NAME: &str = "statusline";
/// The command as it is typed.
pub const LINE: &str = "/statusline";

/// The agent type that sets the status line up.
pub const AGENT: &str = "statusline-setup";

/// What the agent is asked for when `/statusline` names nothing.
pub const DEFAULT: &str = "Set up my status line from the PS1 of my shell configuration.";

/// What `/statusline` with `args` after it sends: one call of the setup agent, whose prompt is
/// `args` trimmed, or [`DEFAULT`]. A call that is refused is not passed over in silence.
pub fn prompt(args: &str) -> String {
    let task = match args.trim() {
        "" => DEFAULT,
        task => task,
    };
    format!(
        "Start the agent that sets up the user's status line: call the Agent tool once, with \
subagent_type \"{AGENT}\" and this text as its prompt:

{task}

If there is no Agent tool or it refuses the call, tell the user that the status line was not set \
up, and why."
    )
}

/// What `/statusline` sends in safe mode, whatever stands after it: that no agent is started and
/// nothing is edited, for only a managed line is shown there. `way_out` is how the person leaves
/// safe mode (fixtures/terminal/statusline-setup-120x40.json, safe and safe-text).
pub fn refusal(way_out: &str) -> String {
    format!(
        "This session is in safe mode, where {LINE} is unavailable: it would save a status line to \
the user's settings, and safe mode shows only one that managed settings give.

Tell the user so, and how to set it up: {way_out}, then enter {LINE} again. Do not start the \
{AGENT} agent, and edit no settings file."
    )
}

/// What the command's Turn may do unasked: read the files of the user's home folder. The
/// comparator also gives the change of its settings file, yet that change asks in every recorded
/// case, so no rule here lets it through (fixtures/terminal/statusline-setup-120x40.json, default,
/// main-reads and accept-edits).
pub fn grants() -> Vec<Rule> {
    vec![Rule {
        tool: "Read".into(),
        content: Some("~/**".into()),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_gets_the_trimmed_text_or_the_default() {
        for args in ["", "  \n"] {
            assert!(prompt(args).contains(&format!("\n\n{DEFAULT}\n\n")));
        }
        let own = prompt("  use my \"prompt\"\nand git  ");
        assert!(own.contains("\n\nuse my \"prompt\"\nand git\n\n"), "{own}");
        assert!(!own.contains(DEFAULT));
        assert!(own.contains(&format!("subagent_type \"{AGENT}\"")));
        assert_eq!(LINE, format!("/{NAME}"));
    }

    #[test]
    fn in_safe_mode_the_model_is_told_to_start_nothing() {
        let told = refusal("restart without --safe-mode");
        assert!(told.contains("restart without --safe-mode, then enter /statusline again"));
        assert!(told.contains("safe mode shows only one that managed settings give"));
        assert!(told.contains("Do not start the statusline-setup agent"));
        assert!(told.contains("edit no settings file"));
        assert!(!told.contains("subagent_type"));
    }
}
