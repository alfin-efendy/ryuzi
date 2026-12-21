//! The /powerup lessons (powerup-120x40 and powerup-frames-120x40, D18).
use super::keybindings::{self, Binding, Context};
use super::{view, wrap, Key};
use crate::adapters::output::profile;
use std::time::{Duration, Instant};

struct Lesson {
    id: &'static str,
    title: &'static str,
    hint: &'static str,
    intro: &'static str,
    demo: &'static [[&'static str; 3]],
    notes: &'static [&'static str],
}

// Keep the visible order here. Branching, /init, cross-device, GitHub installation, worktrees and
// fast mode have no counterpart to try in this shell.
const LESSONS: &[Lesson] = &[
    Lesson {
        id: "at-mentions",
        title: "Talk to your codebase",
        hint: "@ files, line refs",
        intro: "Type @ anywhere in your prompt to find and attach a file. Ryuzi reads it before answering.",
        demo: &[
            ["> what does @", "type a file name…", ""],
            ["> what does @src/auth.ts", "  ❯ src/auth.ts", "   src/auth.test.ts"],
            ["> what does @src/auth.ts do?", "◐ Reading src/auth.ts…", ""],
            ["> what does @src/auth.ts do?", "Exports validateToken() which", "checks JWT expiry and signature."],
        ],
        notes: &[
            "Reference specific lines with src/app.ts:42 and Ryuzi jumps straight there. Works in both directions: Ryuzi cites files the same way, so you can open them in your editor.",
            "Also try: @src/ to attach a whole directory.",
        ],
    },
    Lesson {
        id: "modes",
        title: "Steer with modes",
        hint: "shift+tab, plan, auto",
        intro: "Press shift+tab to cycle permission modes. Each mode changes how much Ryuzi asks before acting:",
        demo: &[],
        notes: &[
            "  default — ask before every edit\n  accept edits — edit freely, ask for commands\n  plan — research and propose, never touch files\n  auto — Ryuzi decides what is safe",
            "Use plan for big refactors you want to review first. Use auto for long unattended tasks. Run /permissions to pre-allow specific commands so Ryuzi stops asking about them.",
        ],
    },
    Lesson {
        id: "undo",
        title: "Undo anything",
        hint: "/rewind, Esc-Esc",
        intro: "Ryuzi checkpoints your files before every edit. Press Esc Esc to open /rewind and go back to any earlier point: code, conversation, or both.",
        demo: &[
            ["✓ Updated regex in parser.ts", "8 tests failing", ""],
            ["press Esc Esc", "Rewind to:", "  ❯ before parser.ts edit"],
            ["✓ parser.ts restored", "> try a simpler approach", "◐ thinking…"],
        ],
        notes: &[
            "Went down the wrong path? Rewind to before the detour and try a different prompt. Your git history stays clean.",
            "Also: /clear starts fresh and keeps your files.",
        ],
    },
    Lesson {
        id: "background",
        title: "Run in the background",
        hint: "tasks, /tasks",
        intro: "Long builds and test suites do not have to block you. Add & to any bash command and it runs in the background — you keep chatting, Ryuzi notifies you when it finishes.",
        demo: &[
            ["> run the test suite &", "task started in background", ""],
            ["> now fix the lint in app.ts", "◐ Editing app.ts…", "◐ bun test · 12s"],
            ["> now fix the lint in app.ts", "✓ Removed unused import", "◐ bun test · 28s"],
            ["> now fix the lint in app.ts", "✓ Removed unused import", "✓ bun test · 284 pass"],
        ],
        notes: &[
            "Run /tasks to see what's running. Ryuzi can read the output and react to failures.",
            "Subagents show up there too.",
        ],
    },
    Lesson {
        id: "memory",
        title: "Teach Ryuzi your rules",
        hint: "AGENTS.md, /memory",
        intro: "Drop an AGENTS.md file in your repo and Ryuzi reads it at the start of every session. Put your conventions there: test commands, style rules, do-not-touch directories.",
        demo: &[
            ["─ AGENTS.md ─", "Run tests with: bun test", "Never edit src/legacy/"],
            ["> add tests for the cache", "◐ reading AGENTS.md…", ""],
            ["> add tests for the cache", "Writing cache.test.ts,", "running bun test to verify."],
        ],
        notes: &[
            "Run /memory to edit it inline.",
            "Works at three levels: repo, your home directory (all projects), and per-directory overrides.",
        ],
    },
    Lesson {
        id: "mcp",
        title: "Extend with tools",
        hint: "MCP, /mcp",
        intro: "MCP servers give Ryuzi new tools: read your Slack, query your database, control your browser. Run /mcp to browse and connect servers.",
        demo: &[
            ["> /mcp", "Connected servers:", "  ✓ slack    ✓ github"],
            ["> anything urgent in #eng?", "◐ slack · reading channel…", ""],
            ["Boris posted about the merge", "freeze. Also 3 PRs await", "your review on github."],
        ],
        notes: &[
            "Once connected, ask Ryuzi to \"check my calendar\" or \"search our Notion\".",
            "From your shell, run ryuzi mcp add my-server -- node ./my-server.js to add one.",
        ],
    },
    Lesson {
        id: "automate",
        title: "Automate your workflow",
        hint: "skills, hooks",
        intro: "Save a prompt to .ryuzi/skills/deploy/SKILL.md and it becomes /deploy. Run /skills to see what you have.",
        demo: &[
            ["> /deploy staging", "◐ skill: deploy", ""],
            ["✓ built", "✓ tests pass", "◐ pushing to staging…"],
            ["✓ deployed", "staging.app.com", "PostToolUse hook ran prettier"],
        ],
        notes: &["Hooks run your scripts on events: before a tool call, after a response, on session start. Use them to enforce rules or add context. Run /hooks to see what runs when."],
    },
    Lesson {
        id: "subagents",
        title: "Multiply yourself",
        hint: "subagents",
        intro: "Ryuzi can run subagents to work in parallel. Try \"use subagents to search these 5 directories\".",
        demo: &[
            ["> find any error handling bugs", "◐ Running 3 subagents…", ""],
            ["◐ agent-1 · scanning api", "◐ agent-2 · scanning utils", "◐ agent-3 · scanning cli"],
            ["✓ agent-1 · found reject", "◐ agent-2 · scanning utils", "✓ agent-3 · no issues"],
            ["Found 2 issues:", "  api/fetch.ts:42 unhandled", "  utils/retry.ts:18 swallowed"],
        ],
        notes: &["Subagents run in isolated context."],
    },
    Lesson {
        id: "model-dial",
        title: "Dial the model",
        hint: "/model, /effort",
        intro: "Run /model to switch models.",
        demo: &[
            ["> /effort high", "effort set to high", ""],
            ["> why is the list page slow?", "◐ thinking deeply…", ""],
            ["Three hypotheses, ranked:", " 1. N+1 query in loader", " 2. missing index on users"],
        ],
        notes: &["/effort controls how long Ryuzi thinks before answering. high for tricky bugs, low when you just need a quick edit."],
    },
];

/// How `RYUZI_POWERUP_ONBOARDING` offers the lessons after the onboarding it repeats: a notice
/// only the detailed transcript shows, or a step after the security notes (chunk-2r2g79xs.js kVi,
/// read under Ryuzi's name, ADR 0004). Other values offer nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Banner,
    Step,
}

impl Offer {
    pub fn from_environment() -> Option<Offer> {
        match std::env::var("RYUZI_POWERUP_ONBOARDING").as_deref() {
            Ok("banner") => Some(Offer::Banner),
            Ok("step") => Some(Offer::Step),
            _ => None,
        }
    }
}

/// The offer's words with Ryuzi's name (chunk-2r2g79xs.js rUt).
pub const HEADING: &str = "Learn the moves";
pub const BODY: &str = "Quick lessons on the things power users do — plan mode, undo, subagents, memory. About 5 minutes. Come back any time with /powerup.";
pub const BANNER: &str = "New here? Type /powerup for a 5-minute tour — modes, undo, @-mentions, and how to teach Ryuzi your rules.";

/// How many lessons the list shows (D18).
pub fn lesson_count() -> usize {
    LESSONS.len()
}

/// The reference's lessons that D18 hides. Their saved ids are kept but not counted.
const HIDDEN: &[&str] = &["cross-device"];

const MODES: &[&str] = &[
    "  default",
    "⏵⏵ accept edits on",
    "⏸ plan mode on",
    "⏵⏵ auto mode on",
];
const TICK: Duration = Duration::from_secs(3);

pub struct Panel {
    selected: usize,
    viewing: bool,
    mode: usize,
    completed: Vec<String>,
    models: String,
    started: Instant,
    tick: usize,
    hints: Hints,
}

/// The keys the list's and a lesson's hints name, from the bindings profile.
struct Hints {
    navigate: Option<String>,
    view: Option<String>,
    close: Option<String>,
    done: Option<String>,
    back: Option<String>,
}

impl Hints {
    fn of(table: &[Binding]) -> Self {
        let select = |action| keybindings::hint_keys(table, action, Context::Select);
        let confirm = |action| keybindings::hint_keys(table, action, Context::Confirmation);
        Self {
            navigate: keybindings::hint_pair(
                table,
                ["select:previous", "select:next"],
                Context::Select,
            ),
            view: select("select:accept"),
            close: confirm("confirm:no"),
            done: confirm("confirm:yes"),
            back: confirm("confirm:no"),
        }
    }
}

/// A hint row: each key with what it does, in the order given, leaving out an action no key runs.
fn hint_row(parts: [(&Option<String>, &str); 3]) -> String {
    let parts: Vec<String> = parts
        .iter()
        .filter_map(|(keys, verb)| keys.as_ref().map(|keys| format!("{keys} to {verb}")))
        .collect();
    format!("  {}", parts.join(" · "))
}

impl Panel {
    pub fn new(started: Instant, models: Vec<String>) -> Self {
        Self {
            selected: 0,
            viewing: false,
            mode: 0,
            completed: profile::powerups_unlocked(),
            models: models.join(", "),
            started,
            tick: 0,
            hints: Hints::of(keybindings::table()),
        }
    }

    /// The keys of the hint rows, from `table`.
    pub fn bind(&mut self, table: &[Binding]) {
        self.hints = Hints::of(table);
    }

    /// The contexts whose keys the open view reads (chunk-s7715qhf.js `_7n`): the list is a
    /// Select inside a dialog whose `confirm:no` closes it, and a lesson is the dialog alone,
    /// with `confirm:yes` marking it done.
    pub fn contexts(&self) -> &'static [Context] {
        if self.viewing {
            &[Context::Confirmation]
        } else {
            &[Context::Select, Context::Confirmation]
        }
    }

    /// Whether the open view runs `action`. A key whose binding in one of its contexts names
    /// another action goes on to the next context: Esc is the Select's `select:cancel`, which
    /// the list does not run, so the dialog's `confirm:no` closes it
    /// (list-bindings-120x40.json, powerup-confirm).
    pub fn handles(&self, action: &str) -> bool {
        if self.viewing {
            matches!(action, "confirm:no" | "confirm:yes")
        } else {
            matches!(
                action,
                "select:previous"
                    | "select:next"
                    | "select:first"
                    | "select:last"
                    | "select:accept"
                    | "confirm:no"
            )
        }
    }

    /// Whether `binding` is read while the panel is open: another context's, an unbinding, or
    /// one of the actions [`Panel::handles`].
    pub fn keeps(&self, binding: &Binding) -> bool {
        !self.contexts().contains(&binding.context)
            || binding
                .action
                .as_deref()
                .is_none_or(|action| self.handles(action))
    }

    /// Runs a bound action; true only when it closes the list. Practice never changes Session
    /// permissions.
    pub fn act(&mut self, action: &str) -> std::io::Result<bool> {
        let count = LESSONS.len();
        let lesson = &LESSONS[self.selected];
        match (self.viewing, action) {
            (false, "select:previous") => self.selected = (self.selected + count - 1) % count,
            (false, "select:next") => self.selected = (self.selected + 1) % count,
            (false, "select:first") => self.selected = 0,
            (false, "select:last") => self.selected = count - 1,
            (false, "confirm:no") => return Ok(true),
            (false, "select:accept") => {
                self.viewing = true;
                self.mode = 0;
                self.advance(Instant::now());
            }
            (true, "confirm:no") => self.viewing = false,
            (true, "confirm:yes") => {
                let known: Vec<_> = LESSONS
                    .iter()
                    .map(|l| l.id)
                    .chain(HIDDEN.iter().copied())
                    .collect();
                self.completed = profile::unlock_powerup(lesson.id, &known)?;
                self.viewing = false;
            }
            _ => {}
        }
        Ok(false)
    }

    /// A key no binding of the open view reads: Shift+Tab cycles the modes of the lesson that
    /// has no demo.
    pub fn key(&mut self, key: Key) -> std::io::Result<bool> {
        if self.viewing && key == Key::BackTab && LESSONS[self.selected].demo.is_empty() {
            self.mode = (self.mode + 1) % MODES.len();
        }
        Ok(false)
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        let rows = if self.viewing {
            self.lesson_rows(width)
        } else {
            self.list_rows(width)
        };
        rows.iter().map(|row| view::cut(row, width)).collect()
    }

    fn list_rows(&self, width: usize) -> Vec<String> {
        let done = |lesson: &Lesson| self.completed.iter().any(|id| id == lesson.id);
        let count = LESSONS.iter().filter(|lesson| done(lesson)).count();
        let mut rows = vec![
            "▔".repeat(width),
            "  Power-ups".into(),
            format!("  {count}/{} done", LESSONS.len()),
        ];
        let intro = if count == LESSONS.len() {
            "All powered up. Now go build something."
        } else {
            "Each power-up teaches one thing Ryuzi can do that most people miss. Open one, read it, try it, mark it done."
        };
        paragraph(&mut rows, intro, width);
        rows.push(String::new());
        // The widest title and a margin of three cells (chunk-3vk0yzws.js It).
        let title = LESSONS
            .iter()
            .map(|l| wrap::cells(l.title))
            .max()
            .unwrap_or(0)
            + 3;
        for (i, lesson) in LESSONS.iter().enumerate() {
            let focus = if self.selected == i { "❯" } else { " " };
            let mark = if done(lesson) { "✔" } else { "◯" };
            rows.push(format!(
                "  {focus} {mark} {:<title$}{}",
                lesson.title, lesson.hint
            ));
        }
        rows.push(String::new());
        rows.push(hint_row([
            (&self.hints.navigate, "navigate"),
            (&self.hints.view, "view"),
            (&self.hints.close, "close"),
        ]));
        rows
    }

    // The demo cycle is shared across lessons. Opening one partway through a
    // tick shows the current frame for the remainder of that tick.
    pub fn advance(&mut self, now: Instant) {
        self.tick = (now.duration_since(self.started).as_secs() / TICK.as_secs()) as usize;
    }

    pub fn deadline(&self) -> Option<Instant> {
        (self.viewing && !LESSONS[self.selected].demo.is_empty())
            .then(|| self.started + TICK * (self.tick as u32 + 1))
    }

    fn lesson_rows(&self, width: usize) -> Vec<String> {
        let lesson = &LESSONS[self.selected];
        let mut rows = vec!["▔".repeat(width), format!("  {}", lesson.title)];
        if self.completed.iter().any(|id| id == lesson.id) {
            rows.push("  done".into());
        }
        let mut intro = lesson.intro.to_owned();
        if lesson.id == "model-dial" && !self.models.is_empty() {
            intro.push_str(&format!(" {}. Each trades speed for depth.", self.models));
        }
        paragraph(&mut rows, &intro, width);
        let ([first, second, third], badge) = if lesson.demo.is_empty() {
            (["Press shift+tab now", "", MODES[self.mode]], "◆ try it")
        } else {
            (lesson.demo[self.tick % lesson.demo.len()], "◐ demo")
        };
        rows.extend([
            String::new(),
            format!("  ╭{}╮", "─".repeat(46)),
            format!(
                "  │ {first:<space$}{badge} │",
                space = 44 - wrap::cells(badge)
            ),
            format!("  │ {second:<44} │"),
            format!("  │ {third:<44} │"),
            format!("  ╰{}╯", "─".repeat(46)),
        ]);
        for note in lesson.notes {
            paragraph(&mut rows, note, width);
        }
        rows.push(String::new());
        rows.push(hint_row([
            (&self.hints.done, "mark done"),
            (&self.hints.back, "go back"),
            (&None, ""),
        ]));
        rows
    }
}

fn paragraph(rows: &mut Vec<String>, text: &str, width: usize) {
    rows.push(String::new());
    for line in text.lines() {
        let indent = if line.starts_with("  ") { "    " } else { "  " };
        for row in wrap::words(line, width.saturating_sub(indent.len() + 2)) {
            rows.push(format!("{indent}{row}"));
        }
    }
}
