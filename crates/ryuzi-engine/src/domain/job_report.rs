//! What a background Session asks about itself after a Turn (F12 R55): where its job stands and
//! what to call it, and how the answers are read (chunk-tg43g3rb.js and chunk-fssf9nv3.js; the
//! questions are in Ryuzi's words, ADR 0025).

use super::action::Content;
use super::session::Message;
use serde_json::{json, Value};

/// The system prompt of the question of where a job stands.
pub const ASSESSOR: &str = "You report where a background coding job stands after its latest \
reply. Answer with one JSON object and nothing else, with these members: \"state\" is \"working\" \
when there is more to do without the user, \"blocked\" when the job cannot go on without the user, \
\"done\" when what was asked is delivered, or \"failed\" when it cannot be delivered; \
\"detail\" is one short line about what the job is doing or did; \"tempo\" is \"active\", \"idle\" or \
\"blocked\"; \"needs\" says what the user must give, for a blocked job; \"output\" is an object \
whose \"result\" is what a done job delivered, or null.";

/// What is added to the question when the reply to it was not the object.
pub const ASK_AGAIN: &str = "\n\nYour last answer could not be read as JSON. Answer with the JSON \
object alone.";

/// The system prompt of the question of a job's name.
pub const NAMER: &str = "You name background coding jobs, so that a person can tell them apart in \
a list.";

/// The characters of the reply's end the question of where the job stands carries.
const TAIL: usize = 2000;
/// The characters of the user's ask, and of each text a name is made from.
const ASK: usize = 300;
/// The characters of a detail and of a result.
const LINE: usize = 800;
/// The characters and the words a name has at most.
const NAME: usize = 40;
const WORDS: usize = 5;
/// The tools a summary names at most.
const TOOLS: usize = 5;

/// Where a job stands after a Turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub state: String,
    pub detail: String,
    pub tempo: &'static str,
    pub needs: Option<String>,
    pub result: Option<String>,
}

/// The string member `key` of `answer`: none inside when it is absent, null or empty, and nothing
/// at all when it is something else, which makes the answer unreadable.
fn text<'a>(answer: &'a Value, key: &str) -> Option<Option<&'a str>> {
    match &answer[key] {
        Value::Null => Some(None),
        Value::String(text) => Some(Some(text.as_str()).filter(|text| !text.is_empty())),
        _ => None,
    }
}

fn cut(text: &str, characters: usize) -> String {
    text.chars().take(characters).collect()
}

/// `text` in at most [`LINE`] characters, the last of which marks a cut.
fn line(text: &str) -> String {
    match text.chars().nth(LINE) {
        Some(_) => cut(text, LINE - 1) + "…",
        None => text.to_owned(),
    }
}

/// The question of where the job stands: `previous`, the state it was in for `minutes`, the
/// `tools` its Turn used, what the user asked last and the end of the `reply`.
pub fn question(previous: &str, minutes: u64, tools: &str, ask: &str, reply: &str) -> String {
    let tools = if tools.is_empty() { "none" } else { tools };
    let ask = match ask.is_empty() {
        true => String::new(),
        false => format!("The latest thing the user asked: \"{}\"\n", cut(ask, ASK)),
    };
    let skipped = reply.chars().count().saturating_sub(TAIL);
    let tail: String = reply.chars().skip(skipped).collect();
    format!(
        "State before this reply: {previous} (for {minutes}m)\nTools used in this Turn: {tools}\n\
         {ask}\nThe reply ends with these {} characters:\n{tail}",
        tail.chars().count()
    )
}

/// The tools the messages of a Turn used, the most used first.
pub fn tools_used(messages: &[Message]) -> String {
    let mut used: Vec<(&str, usize)> = Vec::new();
    let blocks = messages.iter().filter_map(|message| match message {
        Message::AssistantBlocks(blocks) => Some(blocks),
        _ => None,
    });
    for block in blocks.flatten() {
        if let Content::ToolUse(call) = block {
            match used.iter_mut().find(|(name, _)| *name == call.name) {
                Some((_, count)) => *count += 1,
                None => used.push((&call.name, 1)),
            }
        }
    }
    used.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    let named = used.iter().take(TOOLS).map(|&(name, count)| match count {
        1 => name.to_owned(),
        _ => format!("{name}×{count}"),
    });
    named.collect::<Vec<_>>().join(", ")
}

/// The text of the first reply among the messages of a Turn.
pub fn first_reply(messages: &[Message]) -> Option<&str> {
    messages.iter().find_map(|message| match message {
        Message::Assistant(text) => Some(text.as_str()),
        Message::AssistantBlocks(blocks) => blocks.iter().find_map(|block| match block {
            Content::Text(text) => Some(text.as_str()),
            _ => None,
        }),
        _ => None,
    })
}

/// What `reply` says of a job that was `previous`: its JSON object, from the first brace to the
/// last, or none.
pub fn read(reply: &str, previous: &str) -> Option<Assessment> {
    let object = reply.get(reply.find('{')?..=reply.rfind('}')?)?;
    let answer: Value = serde_json::from_str(object).ok()?;
    let output = &answer["output"];
    if !output.is_object() && !output.is_null() {
        return None;
    }
    let state = match text(&answer, "state")? {
        Some(state @ ("working" | "blocked" | "done" | "failed")) => state,
        _ => previous,
    }
    .to_owned();
    // The Turn has ended: a job that goes on is idle until its next one.
    let tempo = match text(&answer, "tempo")? {
        _ if matches!(state.as_str(), "done" | "failed") => "idle",
        Some("idle") => "idle",
        Some("blocked") => "blocked",
        _ if state == "working" => "idle",
        _ => "active",
    };
    Some(Assessment {
        state,
        detail: line(text(&answer, "detail")?.unwrap_or_default()),
        tempo,
        needs: (text(&answer, "needs")?.filter(|_| tempo == "blocked")).map(str::to_owned),
        // Any other kind of result is none, and the answer stands.
        result: text(output, "result").flatten().map(line),
    })
}

/// What stands for an assessment when none came: the job goes on, its detail the last line of the
/// `reply`.
pub fn unread(reply: &str) -> Assessment {
    let last = reply.lines().map(str::trim).rfind(|line| !line.is_empty());
    Assessment {
        state: "working".to_owned(),
        detail: line(last.unwrap_or("—")),
        tempo: "idle",
        needs: None,
        result: None,
    }
}

/// Puts `assessment` on the job's record, at `now`.
pub fn assessed(job: &mut Value, assessment: &Assessment, now: u64) {
    job["state"] = assessment.state.as_str().into();
    job["detail"] = assessment.detail.as_str().into();
    job["tempo"] = assessment.tempo.into();
    job["output"] = match &assessment.result {
        Some(result) => json!({ "result": result }),
        None => Value::Null,
    };
    if let Some(record) = job.as_object_mut() {
        match &assessment.needs {
            Some(needs) => record.insert("needs".into(), needs.as_str().into()),
            None => record.remove("needs"),
        };
    }
    let ended = matches!(assessment.state.as_str(), "done" | "failed");
    if ended && job["firstTerminalAt"].is_null() {
        job["firstTerminalAt"] = now.into();
    }
}

/// Whether the job's record holds an assessment that a new Turn ends.
pub fn stands(job: &Value) -> bool {
    matches!(job["state"].as_str(), Some("blocked" | "done" | "failed"))
}

/// Puts on the job's record that a Turn runs again: it works, and needs nothing.
pub fn resumed(job: &mut Value) {
    job["state"] = "working".into();
    job["tempo"] = "active".into();
    if let Some(record) = job.as_object_mut() {
        record.remove("needs");
    }
}

/// Puts on the job's record that a Turn runs for `prompt`, which the job says until something
/// comes of it.
pub fn prompted(job: &mut Value, prompt: &str) {
    resumed(job);
    job["output"] = Value::Null;
    if !prompt.trim().is_empty() {
        job["detail"] = line(prompt).into();
    }
}

/// The question of the name of the job that was asked `prompt` and first replied `reply`, none of
/// `taken` to be used.
pub fn name_question(prompt: &str, reply: &str, taken: &[String]) -> String {
    let mut question = format!(
        "Name this job in 2 to 4 words, all lowercase. Answer with the name alone.\n\n\
         It was asked:\n{}\n\nIt first replied:\n{}",
        cut(prompt, ASK),
        cut(reply, ASK)
    );
    if !taken.is_empty() {
        question.push_str("\n\nDo not use these names: ");
        question.push_str(&taken.join(", "));
    }
    question
}

/// The name a reply gives, lowercase on one line and cut, unless it is none: talk about the
/// request, a placeholder or a sentence.
pub fn name(reply: &str) -> Option<String> {
    let words: Vec<String> = reply.split_whitespace().map(str::to_lowercase).collect();
    let name = cut(&words.join(" "), NAME).trim_end().to_owned();
    let opens = |start: &str| {
        name.strip_prefix(start)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    };
    let talk = [
        "i",
        "sorry",
        "unfortunately",
        "unable",
        "please",
        "cannot",
        "can't",
        "can’t",
        "no access",
    ];
    let placeholder = ["unspecified", "untitled", "unnamed"];
    let unknown = ["unknown", "no"].iter().any(|first| {
        ["request", "task", "job", "input"]
            .iter()
            .any(|second| opens(&format!("{first} {second}")))
    });
    let refused = talk.iter().chain(&placeholder).any(|start| opens(start));
    (!name.is_empty() && words.len() <= WORDS && !refused && !unknown).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::ToolUse;

    fn call(name: &str) -> Content {
        Content::ToolUse(ToolUse {
            id: "t".into(),
            name: name.into(),
            input: Default::default(),
        })
    }

    #[test]
    fn the_question_carries_the_end_of_a_long_reply() {
        let reply = format!("{}{}", "a".repeat(100), "é".repeat(TAIL));
        let question = question("blocked", 3, "Bash×2", "", &reply);
        assert!(question.contains("blocked (for 3m)"), "{question}");
        assert!(question.contains("Bash×2"), "{question}");
        assert!(!question.contains("user asked"), "{question}");
        assert!(question.ends_with(&format!(":\n{}", "é".repeat(TAIL))));
        assert!(question.contains("2000 characters"), "{question}");
    }

    #[test]
    fn a_summary_names_the_most_used_tools_first() {
        let messages = [
            Message::AssistantBlocks(vec![call("Read"), call("Bash")]),
            Message::UserBlocks(Vec::new()),
            Message::AssistantBlocks(vec![
                Content::Text("Then.".into()),
                call("Bash"),
                call("Glob"),
                call("Grep"),
                call("Edit"),
                call("Write"),
            ]),
        ];
        assert_eq!(tools_used(&messages), "Bash×2, Read, Glob, Grep, Edit");
        assert_eq!(first_reply(&messages), Some("Then."));
        assert_eq!(tools_used(&[]), "");
    }

    #[test]
    fn an_answer_is_read_from_its_first_brace_to_its_last() {
        let answer = "Here: {\"state\": \"done\", \"tempo\": \"active\", \"needs\": \"x\", \
                      \"output\": {\"result\": \"made\"}} ok";
        let read = read(answer, "working").unwrap();
        assert_eq!(
            (read.state.as_str(), read.tempo, read.needs, read.result),
            ("done", "idle", None, Some("made".to_owned()))
        );
    }

    #[test]
    fn an_unknown_state_keeps_the_earlier_one() {
        for (answer, state, tempo) in [
            (r#"{"state": "waiting"}"#, "blocked", "active"),
            (
                r#"{"state": "working", "tempo": "active"}"#,
                "working",
                "idle",
            ),
            (
                r#"{"state": null, "tempo": "blocked"}"#,
                "blocked",
                "blocked",
            ),
        ] {
            let read = read(answer, "blocked").unwrap();
            assert_eq!(
                (read.state.as_str(), read.tempo),
                (state, tempo),
                "{answer}"
            );
        }
        for unreadable in ["no object", "} {", r#"{"state": 1}"#] {
            assert_eq!(read(unreadable, "working"), None, "{unreadable}");
        }
    }

    /// chunk-fssf9nv3.js `m` and `gQr`: an empty text is none, and a result that is no text
    /// leaves the rest of the answer readable; `Rg` marks where a long text was cut.
    #[test]
    fn an_empty_or_foreign_member_is_none_and_a_cut_is_marked() {
        let answer = r#"{"state":"blocked","tempo":"blocked","needs":"","output":{"result":""}}"#;
        let empty = read(answer, "working").unwrap();
        assert_eq!((empty.needs, empty.result), (None, None));
        let long = json!({"state": "done", "output": {"result": "a".repeat(LINE + 1)}});
        let result = read(&long.to_string(), "working").unwrap().result.unwrap();
        assert_eq!(result, format!("{}…", "a".repeat(LINE - 1)));
        assert!(unread(&"b".repeat(LINE + 1)).detail.ends_with('…'));
        let foreign = read(r#"{"state":"done","output":{"result":5}}"#, "working").unwrap();
        assert_eq!((foreign.state.as_str(), foreign.result), ("done", None));
    }

    #[test]
    fn a_job_takes_an_assessment_and_drops_what_it_needed_when_it_resumes() {
        let mut job = json!({"state": "working", "tempo": "active"});
        let blocked = read(
            r#"{"state":"blocked","tempo":"blocked","needs":"a"}"#,
            "working",
        );
        assessed(&mut job, &blocked.unwrap(), 5);
        assert_eq!(job["needs"], "a");
        assert!(job["firstTerminalAt"].is_null());
        resumed(&mut job);
        assert_eq!(
            (&job["state"], &job["tempo"], job.get("needs")),
            (&json!("working"), &json!("active"), None)
        );
        assessed(
            &mut job,
            &read(r#"{"state":"failed"}"#, "working").unwrap(),
            7,
        );
        assessed(&mut job, &read(r#"{"state":"done"}"#, "failed").unwrap(), 9);
        assert_eq!(job["firstTerminalAt"], 7);
        assert_eq!(unread("One.\nTwo.\n\n").detail, "Two.");
        assert_eq!(unread(" ").detail, "—");
    }

    #[test]
    fn a_name_is_cleaned_and_talk_is_none() {
        assert_eq!(
            name(" Greeting Reply\n Probe ").unwrap(),
            "greeting reply probe"
        );
        assert_eq!(name("ios build fix").unwrap(), "ios build fix");
        assert_eq!(
            name("notes on unknown input").unwrap(),
            "notes on unknown input"
        );
        for none in [
            "",
            "I think this is a greeting",
            "I'm not sure",
            "I’ll name it",
            "Sorry, no name",
            "Untitled",
            "unknown task",
            "no access",
            "one two three four five six",
        ] {
            assert_eq!(name(none), None, "{none}");
        }
    }
}
