//! What a shell hands over besides its conversation
//! (fixtures/background/slash-background-state-120x40.json).

use serde_json::{json, Value};

use crate::domain::permission::{Kind, Rule};

/// Rules, each with its kind.
pub type Rules = Vec<(Kind, Rule)>;

/// What the person set in the shell for the Session, which holds as long as the Session lives, and
/// what the background Session takes up once: the task list, the reply it goes on with and the work
/// its Model is told of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Carried {
    /// The rules of the Session.
    pub rules: Rules,
    /// The rules of its launch options that the person took back.
    pub dropped: Rules,
    /// The folders added to its working directories.
    pub folders: Vec<String>,
    pub tasks: Vec<Value>,
    /// The words that had come of the reply the shell was left in.
    pub words: Option<String>,
    /// The work that ended with the shell, in the order it is told of.
    pub ended: Vec<Notices>,
}

/// Work that ended with the shell and is told of at once: a notification for each piece of it, and
/// whether they start a Turn or go with the next request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notices {
    pub texts: Vec<String>,
    pub asks: bool,
}

impl Carried {
    /// The state as the control pipe and the job's folder hold it.
    pub fn to_json(&self) -> Value {
        let rules = |rules: &Rules| {
            let rules = rules.iter();
            let rules = rules.map(|(kind, rule)| json!([kind.name(), rule.text()]));
            rules.collect::<Vec<_>>()
        };
        let ended = (self.ended.iter())
            .map(|ended| json!({"texts": ended.texts, "asks": ended.asks}))
            .collect::<Vec<_>>();
        json!({
            "rules": rules(&self.rules),
            "dropped": rules(&self.dropped),
            "folders": self.folders,
            "tasks": self.tasks,
            "words": self.words,
            "ended": ended,
        })
    }

    /// The state `value` holds, if all of it can be read.
    pub fn from_json(value: &Value) -> Option<Carried> {
        let texts = |value: &Value| {
            let texts = value.as_array()?.iter();
            (texts.map(|text| text.as_str().map(str::to_owned))).collect::<Option<Vec<_>>>()
        };
        let rules = |value: &Value| {
            let rules = value.as_array()?.iter().map(|rule| {
                let kind = match rule[0].as_str()? {
                    "allow" => Kind::Allow,
                    "deny" => Kind::Deny,
                    _ => return None,
                };
                Some((kind, Rule::parse(rule[1].as_str()?)?))
            });
            rules.collect::<Option<Rules>>()
        };
        let ended = (value["ended"].as_array()?.iter()).map(|ended| {
            Some(Notices {
                texts: texts(&ended["texts"])?,
                asks: ended["asks"].as_bool()?,
            })
        });
        Some(Carried {
            rules: rules(&value["rules"])?,
            dropped: rules(&value["dropped"])?,
            folders: texts(&value["folders"])?,
            tasks: value["tasks"].as_array()?.clone(),
            words: match &value["words"] {
                Value::Null => None,
                words => Some(words.as_str()?.to_owned()),
            },
            ended: ended.collect::<Option<Vec<_>>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_survives_the_pipe_and_a_part_that_cannot_be_read_refuses_it() {
        let rule = |text| Rule::parse(text).unwrap();
        let carried = Carried {
            rules: vec![
                (Kind::Allow, rule("Read(//d/notes/**)")),
                (Kind::Deny, rule("Bash(rm *)")),
            ],
            dropped: vec![(Kind::Allow, rule("mcp__files"))],
            folders: vec![r"D:\notes".to_owned()],
            tasks: vec![json!({"id": "1", "subject": "The first task"})],
            words: Some("It had begun".to_owned()),
            ended: vec![Notices {
                texts: vec!["ended".to_owned()],
                asks: true,
            }],
        };
        let sent: Value = serde_json::from_str(&carried.to_json().to_string()).unwrap();
        assert_eq!(Carried::from_json(&sent), Some(carried));
        let none = Carried::default();
        assert_eq!(Carried::from_json(&none.to_json()), Some(none));
        for (part, wrong) in [
            ("rules", json!([["allow", "Read(open"]])),
            ("rules", json!([["ask", "Read"]])),
            ("dropped", json!([7])),
            ("folders", Value::Null),
            ("tasks", json!({})),
            ("words", json!(7)),
            ("ended", json!([{"texts": ["ended"]}])),
        ] {
            let mut sent = sent.clone();
            sent[part] = wrong;
            assert_eq!(Carried::from_json(&sent), None, "{part}");
        }
    }
}
