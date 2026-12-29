//! Consecutive tool calls that ran, folded into the grouped tool row (f02-terminal-interaction
//! R79; tests/fixtures/terminal/grouped-bash-120x40.json): searches, reads, listings and shell
//! commands are counted in one row, and a Bash call is counted by what its command does
//! ([`crate::domain::permission::command_class`]). Thinking that says something between or beside
//! them is one of the group (tests/fixtures/terminal/thinking-with-calls-120x40.json).

use std::collections::BTreeSet;
use std::time::Duration;

use super::view::{compact_summary, expanded_call, thought_rows, Alone, Laid, COMPACT_LABEL};
use crate::domain::turn::duration;

/// What starts the row under a call.
const RESULT: &str = "  ⎿ \u{a0}";

/// What starts the row of a file a read attached.
const LOADED: &str = "Loaded ";

/// What a member of a group counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Thinking with text, and how long the Model came to it. None once it starts what a compaction
    /// keeps, where the reference counts its time from the summary on
    /// (tests/fixtures/context/compact-detail-thinking-120x40.json, the paced launches).
    Thought(Option<Duration>),
    Search,
    Read,
    List,
    /// A shell command that does none of the others.
    Command,
    /// A call that did not run, after thinking: its rows end those of the group, which holds no
    /// other call (tests/fixtures/terminal/thinking-with-calls-120x40.json, main-asks).
    NotRun,
    /// A file a read attached, whose row stands under those of its group
    /// (tests/fixtures/terminal/reopened-call-kinds-120x100.json, loaded).
    Loaded,
    /// A Task call that ran: the group counts and draws nothing of it, but the classic renderer's
    /// detailed transcript names it (fixtures/terminal/grouped-other-tools-120x40.json).
    Unshown,
    /// No call: the summary of a compaction between the rounds whose calls the group holds. Only
    /// the fullscreen renderer's detailed transcript draws it
    /// (fixtures/context/compact-detail-edges-120x40.json).
    Compacted,
}

/// Whether `tool` is a Task call, which leaves no row of its own.
pub fn is_task(tool: &str) -> bool {
    matches!(tool, "TaskCreate" | "TaskGet" | "TaskList" | "TaskUpdate")
}

/// Whether a group holds nothing but calls it draws no row of.
pub fn silent(members: &[Folded]) -> bool {
    members.iter().all(|m| m.kind == Kind::Unshown)
}

/// Whether a group holds thinking and no call yet.
pub fn thoughts(members: &[Folded]) -> bool {
    let compacted = |member: &Folded| member.kind == Kind::Compacted;
    (members.iter()).all(|member| member.is_thought() || compacted(member))
}

/// Whether the group of `members` takes no more: a call that did not run ended its rows.
pub fn closed(members: &[Folded]) -> bool {
    members.last().is_some_and(|last| last.kind == Kind::NotRun)
}

/// One call of a group, or one thinking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folded {
    /// The call's ID; empty for what is no call.
    pub id: String,
    pub kind: Kind,
    /// The file a Read call read: once one is named, the group counts its files by name and no
    /// longer its Bash reads (chunk-xghz0rbr.js, `readFilePaths` before `readOperationCount`).
    pub path: Option<String>,
    pub failed: bool,
    /// The call's row and result in the detailed transcript, or the text of a thinking. Of a call
    /// that did not run, its row there, if it has one, and the rows it leaves elsewhere.
    pub detail: Option<(String, Vec<String>)>,
}

impl Folded {
    /// The thinking `text`, which the Model came to in `took`.
    pub fn thought(text: String, took: Duration) -> Folded {
        Folded {
            id: String::new(),
            kind: Kind::Thought(Some(took)),
            path: None,
            failed: false,
            detail: Some((text, Vec::new())),
        }
    }

    /// The call `id`, which did not run and left `rows`, `opened` its row in the detailed
    /// transcript, over the last of them.
    pub fn not_run(id: &str, rows: Vec<String>, opened: Option<String>) -> Folded {
        Folded {
            id: id.to_owned(),
            kind: Kind::NotRun,
            detail: Some((opened.unwrap_or_default(), rows)),
            ..Folded::thought(String::new(), Duration::ZERO)
        }
    }

    /// The `file` a read attached.
    pub fn loaded(file: &str) -> Folded {
        Folded {
            kind: Kind::Loaded,
            detail: Some((format!("{LOADED}{file}"), Vec::new())),
            ..Folded::thought(String::new(), Duration::ZERO)
        }
    }

    pub fn is_thought(&self) -> bool {
        matches!(self.kind, Kind::Thought(_))
    }

    /// The `summary` of a compaction, between the members of the rounds before and after it.
    pub fn compacted(summary: &str) -> Folded {
        let lines = summary.lines().map(str::to_owned).collect();
        Folded {
            kind: Kind::Compacted,
            detail: Some((COMPACT_LABEL.to_owned(), lines)),
            ..Folded::thought(String::new(), Duration::ZERO)
        }
    }
}

/// The kind of a Bash call with `command`: a listing before a search before a read
/// (chunk-xghz0rbr.js, the group's counters), a plain shell command otherwise.
pub fn bash_kind(command: Option<&str>) -> Kind {
    let class = command
        .map(crate::domain::permission::command_class)
        .unwrap_or_default();
    if class.list {
        Kind::List
    } else if class.search {
        Kind::Search
    } else if class.read {
        Kind::Read
    } else {
        Kind::Command
    }
}

/// The group's one row: its searches, reads, listings and shell commands in that order, the first
/// word capitalised, and how many failed ('Searched for 2 patterns, read 1 file, listed 1
/// directory'; 'Read 1 file · 1 failed').
pub fn summary(members: &[Folded]) -> String {
    let mut counts = Counts::default();
    counts.add(members.iter());
    counts.summary()
}

/// What a row of calls counts. A group holds searches, reads, listings and shell commands; the
/// focus view's summary also file changes and calls of other tools.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// How long the Model came to the thinking among the calls, if it says anything.
    thought: Option<Duration>,
    /// Thinking whose time is not known is among them.
    untimed: bool,
    pub edits: usize,
    /// The lines the file changes' inputs add and remove.
    pub added: usize,
    pub removed: usize,
    searches: usize,
    reads: usize,
    lists: usize,
    /// Calls of tools that none of the others count.
    pub others: usize,
    commands: usize,
    pub failed: usize,
}

impl Counts {
    /// Counts one group's `calls`. A file it read twice counts once, but one that two groups read
    /// counts twice (fixtures/terminal/grouped-other-tools-120x40.json, focus i3-done).
    pub fn add<'a>(&mut self, calls: impl Iterator<Item = &'a Folded> + Clone) {
        let count = |kind: Kind| calls.clone().filter(|m| m.kind == kind).count();
        let files: BTreeSet<&str> = calls
            .clone()
            .filter(|m| m.kind == Kind::Read)
            .filter_map(|m| m.path.as_deref())
            .collect();
        self.reads += match files.len() {
            0 => count(Kind::Read),
            named => named,
        };
        self.searches += count(Kind::Search);
        self.lists += count(Kind::List);
        self.commands += count(Kind::Command);
        for member in calls.clone() {
            match member.kind {
                Kind::Thought(Some(took)) => self.think(took),
                Kind::Thought(None) => self.untimed = true,
                _ => {}
            }
        }
        self.failed += calls.filter(|m| m.failed).count();
    }

    /// Counts one more shell command.
    pub fn command(&mut self) {
        self.commands += 1;
    }

    /// Whether thinking is among them.
    pub fn thinks(&self) -> bool {
        self.thought.is_some() || self.untimed
    }

    /// Adds `took` to the time of the thinking.
    pub fn think(&mut self, took: Duration) {
        *self.thought.get_or_insert_default() += took;
    }

    /// The counts in words, of calls that still run when `active`, in the order of
    /// chunk-d6s07s7y.js `dR`. The thinking's time is a second at least
    /// (thinking-with-calls-120x40.json, main-short). Thinking of no known time is named only
    /// where nothing else is counted (compact-detail-thinking-120x40.json, fullscreen-first and
    /// fullscreen-turn-alone).
    pub fn words(&self, active: bool) -> String {
        let mut parts = Vec::new();
        let mut part = |(done, running): (&str, &str), n: usize, one: &str, many: &str| {
            if n > 0 {
                let verb = if active { running } else { done };
                let noun = if n == 1 { one } else { many };
                parts.push(format!("{verb} {n} {noun}"));
            }
        };
        let lines = |sign: char, n: usize| match n {
            0 => String::new(),
            n => format!(" {sign}{n}"),
        };
        let changed = format!("{}{}", lines('+', self.added), lines('-', self.removed));
        part(
            ("edited", "editing"),
            self.edits,
            &format!("file{changed}"),
            &format!("files{changed}"),
        );
        let searched = ("searched for", "searching for");
        part(searched, self.searches, "pattern", "patterns");
        part(("read", "reading"), self.reads, "file", "files");
        part(
            ("listed", "listing"),
            self.lists,
            "directory",
            "directories",
        );
        part(("called", "calling"), self.others, "tool", "tools");
        let ran = ("ran", "running");
        part(ran, self.commands, "shell command", "shell commands");
        let alone = (self.untimed && parts.is_empty()).then_some(Duration::ZERO);
        if let Some(took) = self.thought.or(alone) {
            let verb = if active { "thinking" } else { "thought" };
            let took = duration(took.max(Duration::from_secs(1)));
            parts.insert(0, format!("{verb} for {took}"));
        }
        let text = parts.join(", ");
        let mut chars = text.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            None => String::new(),
        }
    }

    /// The row of calls that ended, with how many failed. A row of running calls counts no
    /// failures (chunk-d6s07s7y.js, dR: `!M&&Wd>0`).
    pub fn summary(&self) -> String {
        let row = format!("  {}", self.words(false));
        match self.failed {
            0 => row,
            failed => format!("{row} · {failed} failed"),
        }
    }
}

/// `text` with a small first letter.
fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(char::to_lowercase);
    first.into_iter().flatten().chain(chars).collect()
}

/// Whether `text`, which stands under a call by itself, names a file a read attached.
pub fn is_loaded(text: &str) -> bool {
    text.starts_with(LOADED)
}

/// The rows of the files the reads of `members` attached.
pub fn loaded<'a>(members: impl IntoIterator<Item = &'a Folded>) -> Vec<String> {
    let files = members.into_iter().filter(|m| m.kind == Kind::Loaded);
    files
        .filter_map(|m| m.detail.as_ref())
        .map(|(row, _)| format!("{RESULT}{row}"))
        .collect()
}

/// `members` as the classic renderer and the screen reader take them, whose groups a plain command
/// ends: the files attached come last in each (reopened-call-kinds-120x100.json, loaded-classic and
/// loaded-reader). Neither draws a compaction among them: their screen starts at it.
pub fn runs(members: &[Folded]) -> Vec<Folded> {
    let mut taken = Vec::new();
    let mut files = Vec::new();
    for member in members {
        match member.kind {
            Kind::Loaded => files.push(member.clone()),
            Kind::Compacted => {}
            kind => {
                if kind == Kind::Command {
                    taken.append(&mut files);
                }
                taken.push(member.clone());
            }
        }
    }
    taken.append(&mut files);
    taken
}

/// The classic frame holds completed runs above the active one until the group is printed.
/// A plain command ends a run and shows its own result (classic c3 and c4). With them, the rows
/// of the files attached that go under the last row and its hint, if it is an active run's.
pub fn classic_active(
    members: &[Folded],
    width: usize,
    blink: &str,
) -> (Vec<String>, Option<Vec<String>>) {
    let mut split = members
        .iter()
        .rposition(|m| m.kind == Kind::Command)
        .map_or(0, |i| i + 1);
    if split > 0 {
        let after = members[split..].iter();
        split += after.take_while(|m| m.kind == Kind::Loaded).count();
    }
    let mut shown = rows(&members[..split], width, false, true);
    let active = split < members.len();
    if active {
        if !shown.is_empty() {
            shown.push(String::new());
        }
        let mut counts = Counts::default();
        counts.add(members[split..].iter());
        let title = counts.words(true);
        shown.push(format!("{blink}{title}… (ctrl+o to expand)"));
    }
    (shown, active.then(|| loaded(&members[split..])))
}

/// The group's rows. The fullscreen renderer draws its one row. The detailed transcript draws each
/// call's row and result, a blank row between them (calls without a result share a row). The
/// classic renderer draws a shell command that does none of the others as its own call, and each
/// run of the others as one row with '(ctrl+o to expand)' after it. A group of Task calls alone
/// has no row outside the classic renderer's detailed transcript.
pub fn rows(members: &[Folded], width: usize, verbose: bool, classic: bool) -> Vec<String> {
    laid(members, width, verbose, classic, Alone::Commands).rows
}

/// [`rows`] with what a selection copies of them, the calls that show their results drawn as
/// `alone` says.
pub(super) fn laid(
    members: &[Folded],
    width: usize,
    verbose: bool,
    classic: bool,
    alone: Alone,
) -> Laid {
    let refused = |member: &Folded| {
        let of_one = member.detail.clone();
        of_one.filter(|_| member.kind == Kind::NotRun)
    };
    if !verbose && !classic {
        if silent(members) {
            return Laid::default();
        }
        let mut rows = vec![summary(members)];
        if let Some((_, mut left)) = members.last().and_then(refused) {
            let title = left.remove(0);
            // compact-detail-thinking-120x40.json, fullscreen-refused.
            match members
                .iter()
                .any(|m| matches!(m.kind, Kind::Thought(Some(_))))
            {
                true => rows[0].push_str(&format!(", {}", lowered(title.trim_start()))),
                false => rows[0] = title,
            }
            rows.append(&mut left);
        }
        rows.extend(loaded(members));
        return rows.into();
    }
    let mut parts: Vec<Laid> = Vec::new();
    let mut run: Vec<Folded> = Vec::new();
    let flush = |run: &mut Vec<Folded>, parts: &mut Vec<Laid>| {
        if !run.is_empty() {
            let row = summary(run);
            let row = match verbose {
                true => row,
                false => format!("{row} (ctrl+o to expand)"),
            };
            parts.push(vec![row].into());
            run.clear();
        }
    };
    let runs = classic.then(|| runs(members));
    for member in runs.as_deref().unwrap_or(members) {
        if let Some((title, mut rows)) = refused(member) {
            flush(&mut run, &mut parts);
            let last = rows.pop_if(|_| verbose && !title.is_empty());
            parts.push(
                match last.as_deref().and_then(|row| row.strip_prefix(RESULT)) {
                    Some(row) => expanded_call(&title, &[row.to_owned()], width, None, true),
                    None => rows.into(),
                },
            );
            continue;
        }
        if member.kind == Kind::Loaded {
            flush(&mut run, &mut parts);
            if let Some(call) = parts.last_mut() {
                call.append(loaded(std::slice::from_ref(member)).into());
            }
            continue;
        }
        if member.kind == Kind::Unshown {
            if let Some((title, _)) = member.detail.as_ref().filter(|_| verbose && classic) {
                flush(&mut run, &mut parts);
                parts.push(vec![title.clone()].into());
            }
            continue;
        }
        if member.kind == Kind::Compacted {
            if let Some((_, lines)) = member.detail.as_ref().filter(|_| alone == Alone::Every) {
                flush(&mut run, &mut parts);
                parts.push(compact_summary(lines, width));
            }
            continue;
        }
        let shown = match (&member.detail, verbose) {
            (Some(detail), true) => Some(detail),
            (Some(detail), false) if member.kind == Kind::Command => Some(detail),
            (None, false) if member.kind == Kind::Command => {
                flush(&mut run, &mut parts);
                parts.push(vec![summary(std::slice::from_ref(member))].into());
                continue;
            }
            _ => None,
        };
        let Some((title, result)) = shown else {
            run.push(member.clone());
            continue;
        };
        flush(&mut run, &mut parts);
        if member.is_thought() {
            parts.push(thought_rows(title, width));
            continue;
        }
        let apart = match alone {
            Alone::No => false,
            Alone::Commands => member.kind == Kind::Command,
            Alone::Every => true,
        };
        // fixtures/terminal/control-characters-120x40.json, bash-classic.
        let preview = if member.failed { 10 } else { 3 };
        let preview = (!verbose).then_some(preview);
        parts.push(expanded_call(title, result, width, preview, apart));
    }
    flush(&mut run, &mut parts);
    let mut laid = Laid::default();
    for (index, part) in parts.into_iter().enumerate() {
        if index > 0 {
            laid.push(String::new());
        }
        laid.append(part);
    }
    laid
}

#[cfg(test)]
mod tests {
    use super::{bash_kind, classic_active, rows, summary, Folded, Kind};

    fn call(kind: Kind) -> Folded {
        Folded {
            id: String::new(),
            kind,
            path: None,
            failed: false,
            detail: None,
        }
    }

    fn bash(command: &str, result: &[&str]) -> Folded {
        Folded {
            id: String::new(),
            kind: bash_kind(Some(command)),
            path: None,
            failed: false,
            detail: Some((
                format!("● Bash({command})"),
                result.iter().map(|row| (*row).to_owned()).collect(),
            )),
        }
    }

    fn read(path: &str) -> Folded {
        Folded {
            path: Some(path.to_owned()),
            detail: Some((format!("● Read({path})"), vec!["Read 3 lines".to_owned()])),
            ..call(Kind::Read)
        }
    }

    /// control-characters-120x40.json, bash-classic: the failed command stands on its own with ten
    /// lines of its error.
    #[test]
    fn classic_shows_a_failed_command_with_ten_lines_of_its_error() {
        let lines: Vec<String> = (0..17).map(|line| format!("line{line}")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let failed = Folded {
            failed: true,
            ..bash("sed -n p ctl.txt; (exit 3)", &lines)
        };
        let rows = rows(&[failed], 120, false, true);
        assert_eq!(rows[0], "● Bash(sed -n p ctl.txt; (exit 3))");
        assert_eq!(rows[1], "  ⎿ \u{a0}line0");
        assert_eq!(
            rows[10..],
            ["     line9", "     … +7 lines (ctrl+o to expand)"]
        );
    }

    /// chunk-da1c6w77.js `x`: outside the detailed transcript the classic renderer shows two lines
    /// and 160 characters of a command at most, and cuts neither at the limit.
    #[test]
    fn classic_cuts_a_command_after_two_lines_or_160_characters() {
        let shown = |command: &str| rows(&[bash(command, &[])], 200, false, true).join("|");
        assert_eq!(shown(": a\n: b"), "● Bash(: a|      : b)");
        assert_eq!(shown(": a\n: b\n: c"), "● Bash(: a|      : b…)");
        let full = format!(": {}", "x".repeat(158));
        assert_eq!(shown(&full), format!("● Bash({full})"));
        assert_eq!(shown(&format!("{full}y")), format!("● Bash({full}…)"));
    }

    /// grouped-bash-120x40.json, singles, mixed and boundaries: the collapsed rows.
    #[test]
    fn the_group_counts_each_kind_in_the_recorded_order() {
        assert_eq!(summary(&[bash("cat sample.txt", &[])]), "  Read 1 file");
        assert_eq!(
            summary(&[bash("grep needle sample.txt", &[])]),
            "  Searched for 1 pattern"
        );
        assert_eq!(summary(&[bash("ls", &[])]), "  Listed 1 directory");
        assert_eq!(
            summary(&[bash("printf hello", &[])]),
            "  Ran 1 shell command"
        );
        assert_eq!(
            summary(&[bash("cat sample.txt | grep needle", &[])]),
            "  Searched for 1 pattern"
        );
        assert_eq!(
            summary(&[bash("cat sample.txt && mkdir made", &[])]),
            "  Ran 1 shell command"
        );
        let failed = Folded {
            failed: true,
            ..bash("cat missing.txt", &[])
        };
        assert_eq!(
            summary(std::slice::from_ref(&failed)),
            "  Read 1 file · 1 failed"
        );
        let mixed = [
            bash("cat sample.txt", &[]),
            read("sample.txt"),
            call(Kind::Search),
            bash("grep needle sample.txt", &[]),
            bash("ls", &[]),
        ];
        assert_eq!(
            summary(&mixed),
            "  Searched for 2 patterns, read 1 file, listed 1 directory"
        );
        let ran = [
            bash("cat sample.txt", &[]),
            bash("printf hello", &[]),
            bash("head -1 sample.txt", &[]),
        ];
        assert_eq!(summary(&ran), "  Read 2 files, ran 1 shell command");
        let failing = [
            failed,
            read("sample.txt"),
            bash("grep needle sample.txt", &[]),
        ];
        assert_eq!(
            summary(&failing),
            "  Searched for 1 pattern, read 1 file · 1 failed"
        );
        assert_eq!(
            summary(&[call(Kind::Search), call(Kind::Search), call(Kind::Search)]),
            "  Searched for 3 patterns"
        );
        assert_eq!(
            summary(&[call(Kind::List), call(Kind::List)]),
            "  Listed 2 directories"
        );
    }

    /// An active group counts no failures: the reference adds them only once the group is done
    /// (chunk-d6s07s7y.js, dR: `!M&&Wd>0`).
    #[test]
    fn the_classic_active_run_shows_no_failures() {
        let failed = Folded {
            failed: true,
            ..bash("cat missing.txt", &[])
        };
        let members = [failed, bash("grep needle sample.txt", &[])];
        assert_eq!(
            classic_active(&members, 120, "● ").0,
            ["● Searching for 1 pattern, reading 1 file… (ctrl+o to expand)"]
        );
    }

    /// grouped-other-tools-120x40.json, one, two and classic-two: a Task call counts nothing and
    /// only the classic detailed transcript names it.
    #[test]
    fn a_task_call_is_named_only_in_the_classic_detail() {
        let task = Folded {
            detail: Some(("● TaskList".to_owned(), Vec::new())),
            ..call(Kind::Unshown)
        };
        let members = [read("sample.txt"), task.clone()];
        assert_eq!(rows(&members, 120, false, false), ["  Read 1 file"]);
        assert_eq!(
            rows(&members, 120, true, true),
            [
                "● Read(sample.txt)",
                "  ⎿ \u{a0}Read 3 lines",
                "",
                "● TaskList"
            ]
        );
        for (verbose, classic) in [(false, false), (true, false), (false, true)] {
            assert!(rows(std::slice::from_ref(&task), 120, verbose, classic).is_empty());
        }
    }

    /// grouped-bash-120x40.json, classic c4-done and c4-detail: a plain shell command breaks the
    /// classic group into its own call; the detailed transcript shows every call.
    #[test]
    fn the_classic_group_splits_at_a_plain_shell_command() {
        let members = [
            bash("cat sample.txt", &["alpha"]),
            bash("printf hello", &["hello"]),
            read("sample.txt"),
            bash("ls", &["sample.txt"]),
        ];
        assert_eq!(
            rows(&members, 120, false, true),
            [
                "  Read 1 file (ctrl+o to expand)",
                "",
                "● Bash(printf hello)",
                "  ⎿ \u{a0}hello",
                "",
                "  Read 1 file, listed 1 directory (ctrl+o to expand)",
            ]
        );
        assert_eq!(
            rows(&members, 120, false, false),
            ["  Read 1 file, listed 1 directory, ran 1 shell command"]
        );
        assert_eq!(
            rows(&members, 120, true, false),
            [
                "● Bash(cat sample.txt)",
                "  ⎿ \u{a0}alpha",
                "",
                "● Bash(printf hello)",
                "  ⎿ \u{a0}hello",
                "",
                "● Read(sample.txt)",
                "  ⎿ \u{a0}Read 3 lines",
                "",
                "● Bash(ls)",
                "  ⎿ \u{a0}sample.txt",
            ]
        );
    }
}
