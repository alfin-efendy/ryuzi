//! What an observer is told of the conversation it watches (spec
//! f12-background-and-delegated-work R64; fixtures/background/observer-print.json; the
//! comparator's chunk-1rt1r4f8.js `re`, `Oe` and `Re`): a read-only digest of its turns, whose
//! tags carry a nonce, with every text cut to a limit and with nothing in it that reads as one of
//! the digest's tags.

/// The most UTF-16 units a tool call's input, a tool result and other short texts keep.
pub const SHORT: usize = 2_000;
/// The most a prompt, or a message that started a turn, keeps.
pub const PROMPT: usize = 16_000;
/// The most a delivery keeps of the observed conversation: older items, then older parts of a
/// delivery, are left out.
pub const CAP: usize = 64_000;

/// One thing the observed conversation did or was told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// Text of a reply.
    Text(String),
    /// A tool call of a reply, with its input as JSON.
    Call { name: String, input: String },
    /// The result of a call.
    Result(String),
    /// A message put into the conversation that no user typed, with where it came from.
    Told { source: &'static str, text: String },
    /// A line in the user's place that says the user interrupted the turn.
    Interrupted(&'static str),
    /// The turn ended, for this reason.
    Ended(&'static str),
    /// An instruction file loaded beside a file that was read.
    Guidance { path: String, content: String },
    /// Skills found beside a file that was read.
    Skills { folder: String, names: Vec<String> },
}

/// One part of a delivery: what one request of the observed conversation added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segment {
    pub items: Vec<Item>,
    /// The prompt of the turn, on the turn's first part.
    pub prompt: Option<String>,
    /// Whether it is the first part of its turn.
    pub opens: bool,
}

/// The digest's own tags besides the activity's, which no text in it may open or close
/// (chunk-1rt1r4f8.js `he`).
const TAGS: [&str; 8] = [
    "tool-call",
    "user-message",
    "non-user-message",
    "tool-result",
    "turn-ended",
    "guidance-loaded",
    "skills-discovered",
    "coordinator-task",
];

/// `<` and `>` and what reads as them (chunk-zehxf34x.js, the lookalikes of its tag pattern).
const OPENS: [char; 8] = [
    '<', '\u{ff1c}', '\u{fe64}', '\u{2039}', '\u{3008}', '\u{27e8}', '\u{276e}', '\u{2c2}',
];
const CLOSES: [char; 8] = [
    '>', '\u{ff1e}', '\u{fe65}', '\u{203a}', '\u{3009}', '\u{27e9}', '\u{276f}', '\u{2c3}',
];

/// What the Provider's own tags have before their names.
const PREFIX: &str = "antml:";

/// How many UTF-16 units `text` is long.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text` cut to `limit` UTF-16 units, saying how many were cut (chunk-1rt1r4f8.js `FSe`).
pub fn truncated(text: &str, limit: usize) -> String {
    let mut kept = 0;
    for (at, c) in text.char_indices() {
        kept += c.len_utf16();
        if kept > limit {
            let cut = units(&text[at..]);
            return format!("{}\u{2026} [+{cut} chars truncated]", &text[..at]);
        }
    }
    text.to_owned()
}

/// Whether `c` can be part of a tag's name.
fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Whether `c` shows nothing of its own between two letters.
fn invisible(c: char) -> bool {
    matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}'..='\u{9f}'
        | '\u{ad}' | '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}')
}

/// What follows the Provider's own tag prefix in `text`, if that opens with it.
fn unprefixed(text: &str) -> Option<&str> {
    let mut chars = text.char_indices().filter(|(_, c)| !invisible(*c));
    let prefixed = (PREFIX.chars())
        .all(|wanted| (chars.next()).is_some_and(|(_, c)| c.eq_ignore_ascii_case(&wanted)));
    prefixed.then(|| chars.next().map_or("", |(at, _)| &text[at..]))
}

/// Whether what follows a `<` reads as the name `tag`: after anything but a name's character or
/// another bracket and perhaps the Provider's own tag prefix, in any case, any dash or underscore
/// standing for a dash, and then no more of a name.
fn names(rest: &str, tag: &str) -> bool {
    let filler = |c| !name_char(c) && !OPENS.contains(&c) && !CLOSES.contains(&c);
    let mut rest = rest.trim_start_matches(filler);
    while let Some(named) = unprefixed(rest) {
        rest = named.trim_start_matches(filler);
    }
    let mut chars = rest.chars().filter(|c| !invisible(*c));
    let named = tag.chars().all(|wanted| {
        chars.next().is_some_and(|c| match wanted {
            '-' => matches!(
                c,
                '-' | '_' | '\u{2010}'
                    ..='\u{2015}' | '\u{2212}' | '\u{fe58}' | '\u{fe63}' | '\u{ff0d}' | '\u{ff3f}'
            ),
            _ => c.eq_ignore_ascii_case(&wanted),
        })
    });
    named && !chars.next().is_some_and(name_char)
}

/// `text` with every `<` that reads as the start of the tag `tag`, open or closed, made inert.
pub fn escaped(tag: &str, text: &str) -> String {
    let mut made = String::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        let rest = &text[at + c.len_utf8()..];
        if OPENS.contains(&c) && !rest.starts_with('\\') && names(rest, tag) {
            made.push_str("<\\");
        } else {
            made.push(c);
        }
    }
    made
}

/// `text`, cut to `limit`, with nothing in it that reads as one of the digest's tags.
fn inert(text: &str, limit: usize) -> String {
    let cut = truncated(text, limit);
    TAGS.iter().fold(cut, |text, tag| escaped(tag, &text))
}

/// `text` with nothing in it that reads as one of the digest's tags or as the activity tag of
/// the agent `agent`.
pub fn sealed(agent: &str, text: &str) -> String {
    let name = format!("{}-activity", tag_name(agent));
    escaped(&name, &inert(text, usize::MAX))
}

/// `text` as an attribute of a tag holds it.
pub fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// An agent's name as the digest's tags carry it.
pub fn tag_name(agent: &str) -> String {
    let name: String = agent
        .chars()
        .map(|c| if name_char(c) { c } else { '-' })
        .collect();
    match name.is_empty() {
        true => "agent".to_owned(),
        false => name,
    }
}

fn prompt_block(prompt: &str, nonce: &str) -> String {
    let prompt = inert(prompt, PROMPT);
    format!("<user-message nonce=\"{nonce}\">\n{prompt}\n</user-message>")
}

fn item_block(item: &Item, nonce: &str) -> String {
    let quoted = |text: &str| attribute(&inert(text, SHORT));
    match item {
        Item::Text(text) => inert(text, CAP),
        Item::Call { name, input } => {
            let (name, input) = (tag_name(name), inert(input, SHORT));
            format!("<tool-call nonce=\"{nonce}\" name=\"{name}\">\n{input}\n</tool-call>")
        }
        Item::Result(content) => {
            let content = inert(content, SHORT);
            format!("<tool-result nonce=\"{nonce}\">\n{content}\n</tool-result>")
        }
        Item::Told { source, text } => {
            let text = inert(text, PROMPT);
            format!("<non-user-message nonce=\"{nonce}\" source=\"{source}\">\n{text}\n</non-user-message>")
        }
        Item::Interrupted(line) => prompt_block(line, nonce),
        Item::Ended(reason) => format!("<turn-ended nonce=\"{nonce}\" reason=\"{reason}\" />"),
        Item::Guidance { path, content } => {
            let (path, content) = (quoted(path), inert(content, SHORT));
            format!("<guidance-loaded nonce=\"{nonce}\" path=\"{path}\">\n{content}\n</guidance-loaded>")
        }
        Item::Skills { folder, names } => {
            let (folder, names) = (quoted(folder), quoted(&names.join(", ")));
            format!("<skills-discovered nonce=\"{nonce}\" dir=\"{folder}\" names=\"{names}\" />")
        }
    }
}

/// Where the parts that fit `cap` units begin, counted from the newest, which is always kept
/// (chunk-1rt1r4f8.js `sWr`).
fn first_kept(parts: &[String], cap: usize) -> usize {
    let mut kept = 0;
    let mut from = parts.len();
    while from > 0 {
        let next = units(&parts[from - 1]) + 2;
        if from < parts.len() && kept + next > cap {
            break;
        }
        kept += next;
        from -= 1;
    }
    from
}

/// The line that stands for the `count` oldest items or segments left out.
fn omitted(count: usize, what: &str) -> String {
    format!(
        "[{count} earlier {what}(s) of this digest omitted: over the {CAP}-character delivery cap]"
    )
}

/// The activity block of one part of the conversation of the agent tagged `tag`: its turn's
/// `prompt`, then its items, the oldest left out over the cap.
fn activity(tag: &str, prompt: Option<&str>, items: &[Item], nonce: &str) -> String {
    let made: Vec<String> = items.iter().map(|item| item_block(item, nonce)).collect();
    let from = first_kept(&made, CAP);
    let parts: Vec<String> = (prompt.map(|prompt| prompt_block(prompt, nonce)).into_iter())
        .chain((from > 0).then(|| omitted(from, "item")))
        .chain(made.into_iter().skip(from))
        .collect();
    let name = format!("{tag}-activity");
    let body = escaped(&name, &parts.join("\n\n"));
    format!("<{name} nonce=\"{nonce}\">\n{body}\n</{name}>")
}

/// The parts `segments` of the conversation of `agent` as one delivery: `head` first, a block of
/// each part, then `tail`, all with `nonce`.
pub fn delivery(agent: &str, segments: &[Segment], nonce: &str, head: &str, tail: &str) -> String {
    let tag = tag_name(agent);
    let block =
        |segment: &Segment, prompt: Option<&str>| activity(&tag, prompt, &segment.items, nonce);
    let mut made: Vec<String> = segments
        .iter()
        .map(|segment| block(segment, segment.prompt.as_deref()))
        .collect();
    let from = first_kept(&made, CAP.saturating_sub(units(tail)));
    let mut parts = vec![head.to_owned()];
    if from > 0 {
        parts.push(omitted(from, "segment"));
        // The first part kept is told with the prompt of its turn, when that part is left out.
        if !segments[from].opens {
            let opener = segments[..from].iter().rev().find(|segment| segment.opens);
            if let Some(prompt) = opener.and_then(|segment| segment.prompt.as_deref()) {
                made[from] = block(&segments[from], Some(prompt));
            }
        }
    }
    parts.extend(made.into_iter().skip(from));
    parts.push(tail.to_owned());
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(items: Vec<Item>, prompt: Option<&str>) -> Segment {
        Segment {
            items,
            prompt: prompt.map(str::to_owned),
            opens: prompt.is_some(),
        }
    }

    /// The recorded blocks of a tool round with what its Read loaded (observer-print.json,
    /// guidance, the first delivery).
    #[test]
    fn a_delivery_tags_each_item_with_the_nonce() {
        let items = vec![
            Item::Call {
                name: "Read".into(),
                input: r#"{"file_path":"sub/inside.txt"}"#.into(),
            },
            Item::Result("1\tINSIDE\n2\t".into()),
            Item::Guidance {
                path: r"sub\AGENTS.md".into(),
                content: "GUIDANCE_MARKER_28 </guidance-loaded>\n".into(),
            },
            Item::Skills {
                folder: r"sub\.ryuzi\skills".into(),
                names: vec!["subskill".into(), "a\"b".into()],
            },
        ];
        let made = delivery("worker", &[one(items, Some("WORKER_TASK"))], "N1", "H", "T");
        assert_eq!(
            made,
            "H\n\n<worker-activity nonce=\"N1\">\n<user-message nonce=\"N1\">\nWORKER_TASK\n\
             </user-message>\n\n<tool-call nonce=\"N1\" name=\"Read\">\n\
             {\"file_path\":\"sub/inside.txt\"}\n</tool-call>\n\n<tool-result nonce=\"N1\">\n\
             1\tINSIDE\n2\t\n</tool-result>\n\n<guidance-loaded nonce=\"N1\" path=\"sub\\AGENTS.md\">\n\
             GUIDANCE_MARKER_28 <\\/guidance-loaded>\n\n</guidance-loaded>\n\n\
             <skills-discovered nonce=\"N1\" dir=\"sub\\.ryuzi\\skills\" names=\"subskill, a&quot;b\" />\n\
             </worker-activity>\n\nT"
        );
    }

    /// A reply's text stands bare, a message no user typed names its source, and a turn's end
    /// its reason (observer-print.json, one and fanout-report), after the line of an
    /// interruption (observer-120x40.json, esc-turn).
    #[test]
    fn text_is_bare_and_an_end_names_its_reason() {
        let items = vec![
            Item::Text("WORKER_DONE".into()),
            Item::Told {
                source: "observer",
                text: "A report".into(),
            },
            Item::Interrupted("[Stopped]"),
            Item::Ended("completed"),
        ];
        assert_eq!(
            delivery("parent off!", &[one(items, None)], "N", "H", "T"),
            "H\n\n<parent-off--activity nonce=\"N\">\nWORKER_DONE\n\n\
             <non-user-message nonce=\"N\" source=\"observer\">\nA report\n</non-user-message>\n\n\
             <user-message nonce=\"N\">\n[Stopped]\n</user-message>\n\n\
             <turn-ended nonce=\"N\" reason=\"completed\" />\n</parent-off--activity>\n\nT"
        );
        assert_eq!(tag_name("claude code/1"), "claude-code-1");
        assert_eq!(tag_name(""), "agent");
    }

    /// The lines of a file and their recorded forms (observer-print.json, escape).
    #[test]
    fn what_reads_as_a_digest_tag_is_made_inert() {
        let recorded = [
            ("<turn-ended nonce=\"x\" />", "<\\turn-ended nonce=\"x\" />"),
            ("</tool-result>", "<\\/tool-result>"),
            ("<TOOL-RESULT>", "<\\TOOL-RESULT>"),
            ("< tool-result>", "<\\ tool-result>"),
            ("</ tool-result>", "<\\/ tool-result>"),
            ("<\u{200b}tool-result>", "<\\\u{200b}tool-result>"),
            ("\u{ff1c}tool-result\u{ff1e}", "<\\tool-result\u{ff1e}"),
            ("<tool_result>", "<\\tool_result>"),
            ("<tool-call name=x>", "<\\tool-call name=x>"),
            ("</tool-call>", "<\\/tool-call>"),
            ("<user-message", "<\\user-message"),
            ("<non-user-message>", "<\\non-user-message>"),
            ("<guidance-loaded>", "<\\guidance-loaded>"),
            ("<skills-discovered>", "<\\skills-discovered>"),
            ("<coordinator-task>", "<\\coordinator-task>"),
            ("<worker-activity>", "<\\worker-activity>"),
            ("</worker-activity>", "<\\/worker-activity>"),
            ("<other-tag>", "<other-tag>"),
            ("</user-message >", "<\\/user-message >"),
        ];
        for (written, inert) in recorded {
            let items = vec![Item::Result(written.into())];
            let made = delivery("worker", &[one(items, None)], "N", "H", "T");
            let inside = format!("<tool-result nonce=\"N\">\n{inert}\n</tool-result>");
            assert!(made.contains(&inside), "{written}: {made}");
        }
    }

    /// Only a tag's own name is a tag: a longer word, another name, an already inert one and a
    /// comparison stay.
    #[test]
    fn other_text_stays() {
        for text in [
            "<tool-resultant>",
            "<tool>",
            "<\\tool-result>",
            "a < b",
            "<a tool-result>",
            "&amp; <b>",
        ] {
            assert_eq!(escaped("tool-result", text), text);
        }
        assert_eq!(
            escaped("tool-result", "x<Tool\u{2011}Result/>"),
            "x<\\Tool\u{2011}Result/>"
        );
        // A name under the Provider's own prefix reads as the tag too (chunk-zehxf34x.js, `w`).
        let prefix = concat!("ant", "ml:");
        assert_eq!(
            escaped(
                "tool-result",
                &format!("</{prefix}tool-result> <{prefix}tool>")
            ),
            format!("<\\/{prefix}tool-result> <{prefix}tool>")
        );
        for spelled in [
            format!("<{prefix}{prefix}tool-result>"),
            format!("<{}:\u{1}tool-result>", "a\u{1}nt\u{7f}ml"),
        ] {
            let inert = spelled.replacen('<', "<\\", 1);
            assert_eq!(escaped("tool-result", &spelled), inert);
        }
    }

    /// A short text keeps 2000 units and a prompt 16000; the marker counts what was cut
    /// (observer-print.json, long).
    #[test]
    fn long_texts_are_cut_and_say_by_how_much() {
        assert_eq!(truncated(&"p".repeat(2000), SHORT), "p".repeat(2000));
        assert_eq!(
            truncated(&"p".repeat(2520), SHORT),
            format!("{}\u{2026} [+520 chars truncated]", "p".repeat(2000))
        );
        // A character of two units is not split.
        let wide = format!("{}\u{1f600}tail", "p".repeat(1999));
        assert_eq!(
            truncated(&wide, SHORT),
            format!("{}\u{2026} [+6 chars truncated]", "p".repeat(1999))
        );
        let long = "p".repeat(17_030);
        let call = Item::Call {
            name: "Read".into(),
            input: long.clone(),
        };
        let made = delivery("worker", &[one(vec![call], Some(&long))], "N", "H", "T");
        assert!(
            made.contains("[+1030 chars truncated]\n</user-message>"),
            "{made}"
        );
        assert!(
            made.contains("[+15030 chars truncated]\n</tool-call>"),
            "{made}"
        );
    }

    /// Over 64000 units the oldest items go, with a count; the prompt stays, and the last item
    /// stays however long (observer-print.json, cap and cap-text).
    #[test]
    fn the_oldest_items_are_left_out_over_the_cap() {
        let result = Item::Result("r".repeat(1_960));
        let items = vec![result; 40];
        let made = delivery("worker", &[one(items, Some("PROMPT"))], "N", "H", "T");
        let kept = made.matches("<tool-result ").count();
        // Each block is its 1960 units, its two tags and two more.
        let block = units(&format!(
            "<tool-result nonce=\"N\">\n{}\n</tool-result>",
            "r".repeat(1960)
        ));
        assert_eq!(kept, CAP / (block + 2));
        let marker = format!(
            "</user-message>\n\n[{} earlier item(s) of this digest omitted: over the \
             64000-character delivery cap]\n\n<tool-result",
            40 - kept
        );
        assert!(made.contains(&marker), "{made}");

        let items = vec![Item::Text("y".repeat(70_000)), Item::Ended("completed")];
        let made = delivery("worker", &[one(items, None)], "N", "H", "T");
        assert!(made.contains("[1 earlier item(s)"), "{made}");
        assert!(!made.contains("yyy"));
        let alone = vec![Item::Text("y".repeat(70_000))];
        let made = delivery("worker", &[one(alone, None)], "N", "H", "T");
        assert!(made.contains("yyy") && !made.contains("omitted"));
    }

    /// Parts that waited together go in one delivery, over the cap the oldest left out, the first
    /// kept one told with the prompt of its turn (chunk-1rt1r4f8.js `Re`; not measured).
    #[test]
    fn the_oldest_parts_are_left_out_over_the_cap() {
        let part =
            |text: &str, prompt: Option<&str>| one(vec![Item::Text(text.repeat(30_000))], prompt);
        let both = [part("a", Some("FIRST")), part("b", None)];
        let made = delivery("w", &both, "N", "H", "T");
        assert_eq!(made.matches("<w-activity ").count(), 2);
        assert!(!made.contains("omitted"));
        let three = [part("a", Some("FIRST")), part("b", None), part("c", None)];
        let made = delivery("w", &three, "N", "H", "T");
        assert_eq!(made.matches("<w-activity ").count(), 2);
        assert!(
            made.starts_with(
                "H\n\n[1 earlier segment(s) of this digest omitted: over the 64000-character \
                 delivery cap]\n\n<w-activity nonce=\"N\">\n<user-message nonce=\"N\">\nFIRST\n\
                 </user-message>\n\nbbb"
            ),
            "{}",
            &made[..200]
        );
    }
}
