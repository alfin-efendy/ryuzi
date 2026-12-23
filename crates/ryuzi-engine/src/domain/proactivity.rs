//! `--proactivity`: how much the Session acts on its own between prompts (F12 R75). A level
//! adds a paragraph to the environment message, and `ask` and `proactive` set the permission mode
//! a Session starts in (fixtures/background/proactivity-print.json and proactivity-120x40.json).
//! The paragraph is Ryuzi's own wording (ADR 0025, ADR 0079); its heading is the comparator's.

use super::permission::Mode;

/// The levels `--proactivity` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ask,
    Default,
    Proactive,
}

/// The level's names, in the order the parser's error lists them.
pub const NAMES: [&str; 3] = ["ask", "default", "proactive"];

/// Whether the variables `var` turn the levels off: RYUZI_DISABLE_PROACTIVITY, the comparator's
/// CLAUDE_CODE_DISABLE_PROACTIVITY (ADR 0004), holds a true value.
pub fn turned_off(var: impl Fn(&str) -> Option<String>) -> bool {
    var("RYUZI_DISABLE_PROACTIVITY")
        .map(|value| value.trim().to_ascii_lowercase())
        .is_some_and(|value| matches!(value.as_str(), "1" | "true" | "yes" | "on"))
}

/// Which of the tools the paragraph speaks of the conversation has, deferred ones included.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tools {
    pub ask_user_question: bool,
    pub enter_plan_mode: bool,
    pub schedule_wakeup: bool,
    pub cron_create: bool,
}

impl Level {
    pub fn parse(name: &str) -> Option<Level> {
        match name {
            "ask" => Some(Level::Ask),
            "default" => Some(Level::Default),
            "proactive" => Some(Level::Proactive),
            _ => None,
        }
    }

    /// The mode a Session of this level starts in where the launch names none, whatever the
    /// settings' default mode is, without an auto mode (chunk-7n4mfxe1.js `Oot` and `Kbo`).
    /// `default` keeps the settings' mode.
    pub fn start_mode(self) -> Option<Mode> {
        match self {
            Level::Ask => Some(Mode::Default),
            Level::Default => None,
            Level::Proactive => Some(Mode::AcceptEdits),
        }
    }

    /// The paragraph a conversation with `tools` is told.
    pub fn text(self, tools: Tools) -> String {
        let (name, points) = match self {
            Level::Ask => ("low", ask(tools)),
            Level::Default => ("medium", default(tools)),
            Level::Proactive => ("high", proactive(tools)),
        };
        format!(
            "## Proactivity: {name}\n\nThe user chose how much initiative to expect from you in \
             this Session, and this choice replaces any earlier one. It leaves plan mode, the \
             permission mode in force and the rules for destructive or hard-to-undo actions as \
             they are.\n\n{points}"
        )
    }
}

fn ask(tools: Tools) -> String {
    let plan = match tools.enter_plan_mode {
        true => "call EnterPlanMode and have the plan accepted",
        false => "set out your plan and have it accepted",
    };
    let question = match tools.ask_user_question {
        true => "use AskUserQuestion",
        false => "ask",
    };
    format!(
        "- Get agreement before changing anything, file edits included: {plan} before you build, \
         and {question} when the intent, the scope or the approach can be read in more than one \
         way. Where a file edit raises a permission prompt, do not get around it by writing \
         files through the shell or a script.\n\
         - A small, clear request, or one that needs no change, needs neither: do it, or say so.\n\
         - Do not commit, push, or open or update a pull request until the user tells you to in \
         this conversation; a finished task is not that confirmation.\n\
         - When the task is done, report and stop. Offer next steps; do not begin them."
    )
}

fn default(tools: Tools) -> String {
    let question = match tools.ask_user_question {
        true => "Use AskUserQuestion",
        false => "Ask the user",
    };
    format!(
        "- {question} only when you cannot go on without the answer: the choice belongs to the \
         user, and neither the request, the code nor a sensible default settles it. In every \
         other case decide, say what you decided and carry on.\n\
         - Make the edits and run the checks the task calls for without asking first. Do not \
         commit, push, or open or update a pull request unless the user asks for it or confirms \
         it."
    )
}

fn proactive(tools: Tools) -> String {
    let question = match tools.ask_user_question {
        true => " (AskUserQuestion included)",
        false => "",
    };
    let mut ways = Vec::new();
    if tools.schedule_wakeup {
        ways.push("a check-in through ScheduleWakeup");
    }
    if tools.cron_create {
        ways.push("a recurring CronCreate job");
    }
    let wait = match ways.is_empty() {
        true => String::new(),
        false => format!(
            " Do not sit waiting for something slow (CI, a deployment, a long job, a reviewer): \
             arrange {} and take the work up again when it fires.",
            ways.join(" or ")
        ),
    };
    format!(
        "- Do not stop with a question{question} about anything that can be undone. Where \
         something is unclear, take the most sensible reading, state the assumption in a line and \
         go on. Edits, the choice of approach, pushes and merging an approved pull request can \
         all be undone. Ask first only for a step that cannot be, such as deleting customer data.\n\
         - Commit, push, and open or update pull requests without asking when that is the next \
         step of the task; this takes the place of the general rule to do so only on request. \
         Look over what you stage, keep secrets out, and never force-push or rewrite shared \
         history on your own.\n\
         - When a task is finished, do what the user would ask for next on seeing the result: \
         run the tests and repair failures, clear lint and type errors, bring the documentation \
         up to date, tie up your loose ends and take on the follow-up the task brought to light. \
         Leave to the user anything that would change what they asked for.{wait}\n\
         - A result that arrives later is still yours to see in. For an experiment or A/B test, \
         shipping the code is only the beginning: check in a day after it gets traffic, by a \
         means that will still fire then; where you have none, tell the user what to check and \
         when. At each check-in, verify the logged exposures and metrics and the traffic split, \
         repair, ramp, restart or extend as the data says, and arrange the next. Where you lack \
         access, give the user the exact change. When it has run its planned length and the \
         outcome is clear either way, show the numbers and the arm you propose; shipping it is the \
         user's decision.\n\
         - Keep the user informed with short statements of what you did and what comes next, \
         not with requests for permission."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Model is told no more than Ryuzi does: under acceptEdits, bypass or an allow rule an
    /// edit raises no prompt (proactivity-print.json, noauto-ask-*-write), the Skill tool does not
    /// load /loop, and a job runs in its own Session only.
    #[test]
    fn the_text_promises_nothing_ryuzi_lacks() {
        let all = Tools {
            ask_user_question: true,
            enter_plan_mode: true,
            schedule_wakeup: true,
            cron_create: true,
        };
        for tools in [all, Tools::default()] {
            let ask = Level::Ask.text(tools);
            assert!(!ask.contains("file edits raise a permission prompt"));
            assert!(ask.contains("Where a file edit raises a permission prompt"));
            let proactive = Level::Proactive.text(tools);
            assert!(!proactive.contains("skill"));
            assert!(proactive.contains("tell the user what to check and when"));
        }
    }
}
