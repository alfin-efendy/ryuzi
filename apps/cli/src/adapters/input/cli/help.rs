//! Root help, laid out by the rule recorded in `fixtures/cli/root-help.json` for a given width:
//! 80 columns in a pipe, the terminal's width on a terminal (`fixtures/terminal/help-120x40.json`).
//! The option rows also name the options an unknown spelling is compared with.

/// Help width when stdout is not a terminal.
pub(super) const PIPED_WIDTH: usize = 80;
/// The term column never grows past this; a longer term stands on its own line.
const MAX_TERM_WIDTH: usize = 36;
/// Below this many cells beside the term column, every term stands on its own line.
const MIN_DESCRIPTION_WIDTH: usize = 30;
/// Indent of a description below a term that stands on its own line.
const LONG_TERM_INDENT: usize = 6;

const USAGE: &str = "Usage: ryuzi [options] [command] [prompt]";
const DESCRIPTION: &str =
    "Ryuzi - starts an interactive session by default, use -p/--print for non-interactive output";

/// The `--model` signature, also quoted by its missing-value diagnostic.
pub(super) const MODEL: &str = "--model <model>";
/// The `--output-format` signature, also quoted by its missing-value diagnostic.
pub(super) const OUTPUT_FORMAT: &str = "--output-format <format>";
/// The `--input-format` signature, also quoted by its value diagnostics.
pub(super) const INPUT_FORMAT: &str = "--input-format <format>";

/// A term and its unwrapped description.
type Row = (&'static str, &'static str);

// Row text is the characterized contract with Ryuzi's identity substituted (ADR 0001). The spans
// the fixture lists under `identity.undecided` carry Ryuzi's own wording, as ADR 0003 maps them:
// the --bare, --chrome, --cloud, --desktop, --environment, --model, --no-chrome and --safe-mode
// rows and the purge and setup-token commands.

const ARGUMENTS: &[Row] = &[("prompt", "Your prompt")];

const OPTIONS: &[Row] = &[
    ("--add-dir <directories...>", "More directories Ryuzi can access"),
    ("--agent <agent>", "Agent for the current session. Overrides the 'agent' setting."),
    ("--agents <json-or-file>", "JSON object defining custom agents, or with --print the path to a file that holds one (e.g. '{\"reviewer\": {\"description\": \"Reviews code\", \"prompt\": \"You are a code reviewer\"}}')"),
    ("--allow-dangerously-skip-permissions", "Enable bypassing all permission checks as an option, without it being enabled by default. Recommended only for sandboxes with no internet access."),
    ("--allowedTools, --allowed-tools <tools...>", "Comma or space-separated list of tool names to allow (e.g. \"Bash(git *) Edit\")"),
    ("--append-system-prompt <prompt>", "Add text to the end of the default system prompt"),
    ("--autocompact <auto|tokens>", "Auto-compact window size (auto, or at least 100k tokens)"),
    ("--ax-screen-reader", "Render screen-reader friendly output (flat text, no decorative borders or animations)."),
    ("--bg, --background", "Start the session in the background and return immediately. Prints the id that `ryuzi attach`, `logs`, `stop` and `rm` take; `ryuzi agents` lists them. With --resume <session-id>, continues that session in the background under the same ID, or starts a copy and says so when the session is already running"),
    ("--bare", "Minimal mode: skip hooks (those defined in settings and by installed plugins; features built into Ryuzi and the hooks of your organization's managed plugins are unaffected), LSP, plugin sync, attribution, auto-memory, background prefetches, keychain reads, and AGENTS.md auto-discovery. Sets RYUZI_SIMPLE=1. Provider credentials come only from environment variables or apiKeyHelper via --settings (Ryuzi's saved credential store is never read). Skills still resolve via /skill-name. Explicitly provide context via: --system-prompt[-file], --append-system-prompt[-file], --add-dir (AGENTS.md dirs), --mcp-config, --settings, --agents, --plugin-dir."),
    ("--betas <betas...>", "Beta headers to include in API requests (API key users only)"),
    ("--brief", "Turn on the SendUserMessage tool, which Ryuzi uses to message you"),
    ("--chrome", "Turn on browser integration"),
    ("--cloud [description|session_id|url]", "Create a cloud session with the given description, or attach to an existing one by session ID or hosted session URL"),
    ("-c, --continue", "Continue the most recent conversation in the current directory"),
    ("--dangerously-skip-permissions", "Bypass all permission checks. Recommended only for sandboxes with no internet access."),
    ("--yolo", "Same as --dangerously-skip-permissions."),
    ("-d, --debug [filter]", "Enable debug mode with optional category filtering (e.g., --debug=hooks,mcp or --debug='!hooks,!mcp')"),
    ("--debug-file <path>", "Write debug logs to a specific file path (implicitly enables debug mode)"),
    ("--desktop", "Open in the desktop app instead of the terminal (with --continue or --resume <id> to pick the session)"),
    ("--disable-slash-commands", "Disable all skills and commands"),
    ("--disallowedTools, --disallowed-tools <tools...>", "Comma or space-separated list of tool names to deny (e.g. \"Bash(git *) Edit\")"),
    ("--effort <level>", "Effort level for the current session (low, medium, high, xhigh, max)"),
    ("--environment <environment_id>", "Create a new cloud session that runs on the given self-hosted environment (hosted environment ID)."),
    ("--exclude-dynamic-system-prompt-sections", "Move per-machine sections (cwd, env info, memory paths, git status) from the system prompt into the first user message. Improves cross-user prompt-cache reuse. Only applies with the default system prompt (ignored with --system-prompt). (default: false)"),
    ("--fallback-model <model>", "Models to fall back to when the main model is busy or unavailable (comma-separated, in order). The main model is tried again at the start of each turn."),
    ("--file <specs...>", "Files to download at startup. Format: file_id:relative_path (e.g., --file file_abc:doc.txt file_def:img.png)"),
    ("--fork-session", "When resuming, create a new session ID instead of reusing the original (use with --resume or --continue)"),
    ("--forward-subagent-text", "Forward subagent text and thinking blocks as assistant/user messages with parent_tool_use_id set (only works with --print and --output-format=stream-json)"),
    ("--from-pr [value]", "Resume a session linked to a PR by number or URL, or pick from a list (optionally with a search term)"),
    ("-h, --help", "Display help for command"),
    ("--ide", "Automatically connect to IDE on startup if exactly one valid IDE is available"),
    ("--include-hook-events", "Include all hook lifecycle events in the output stream (only works with --output-format=stream-json)"),
    ("--include-partial-messages", "Include partial message chunks as they arrive (only works with --print and --output-format=stream-json)"),
    (INPUT_FORMAT, "Input format (only works with --print): \"text\" (default), or \"stream-json\" (realtime streaming input) (choices: \"text\", \"stream-json\")"),
    ("--json-schema <schema>", "JSON Schema for structured output validation (only works with --print). Example: {\"type\":\"object\",\"properties\":{\"name\":{\"type\":\"string\"}},\"required\":[\"name\"]}"),
    ("--max-budget-usd <amount>", "Maximum dollar amount to spend on API calls (only works with --print)"),
    ("--mcp-config <configs...>", "Load MCP servers from JSON files or strings (space-separated)"),
    (MODEL, "Model for the current session. Use a provider catalog model ID or provider::model-id."),
    ("-n, --name <name>", "Set a display name for this session (shown in the prompt box, /resume picker, and terminal title). Also names a new cloud session."),
    ("--no-chrome", "Turn off browser integration"),
    ("--no-session-persistence", "Don't save sessions to disk; they can't be resumed (only works with --print)"),
    (OUTPUT_FORMAT, "Output format (only works with --print): \"text\" (default), \"json\" (single result), or \"stream-json\" (realtime streaming) (choices: \"text\", \"json\", \"stream-json\")"),
    // ADR 0025: no auto mode, so its choice is left out and the row re-wraps.
    ("--permission-mode <mode>", "Permission mode to use for the session (choices: \"acceptEdits\", \"bypassPermissions\", \"manual\", \"dontAsk\", \"plan\")"),
    ("--permission-prompts <target>", "Who answers permission prompts with --print: \"host\" (the SDK host or --permission-prompt-tool) or \"none\" (nobody: anything that would prompt is denied automatically; the permission mode still decides everything else) (choices: \"host\", \"none\", default: \"host\")"),
    ("--plugin-dir <path>", "Load a plugin from a directory or .zip for this session only; a folder of plugins loads each child (repeatable: --plugin-dir A --plugin-dir B.zip) (default: [])"),
    ("--plugin-url <url>", "Fetch a plugin .zip from a URL for this session only (repeatable: --plugin-url A --plugin-url B) (default: [])"),
    ("-p, --print", "Print response and exit (useful for pipes). Note: The workspace trust dialog is skipped when Ryuzi is run in non-interactive mode (via -p, or when stdout is not a TTY, e.g. piped or redirected output). Only use this in directories you trust. Settings files that fail validation are silently ignored in this mode (no error dialog is shown)."),
    ("--prompt-suggestions [value]", "Turn on prompt suggestions. In print/SDK mode, sends a prompt_suggestion message after each turn with a predicted next user prompt (choices: \"true\", \"false\", \"1\", \"0\", \"yes\", \"no\", \"on\", \"off\", preset: \"true\")"),
    ("--remote-control [name]", "Start an interactive session with Remote Control enabled (optionally named)"),
    ("--remote-control-session-name-prefix <prefix>", "Prefix for auto-generated Remote Control session names (default: hostname)"),
    ("--replay-user-messages", "Re-emit user messages from stdin back on stdout for acknowledgment (only works with --input-format=stream-json and --output-format=stream-json)"),
    ("--restricted", "Restricted mode: removes the built-in tools that run commands or code (Bash, PowerShell and the other code-running tools) and WebFetch unless --tools names them, and ignores user, project and local settings files (managed settings and --settings still apply; add --strict-mcp-config to skip MCP servers too). Also starts no plugin language servers, confines the file tools to the working directories (--add-dir included), refuses bypassPermissions, and lets only a person or the configured permission handler approve writes to settings, git and tool-configuration files."),
    ("-r, --resume [value]", "Resume a conversation by session ID or name, or pick from a list (optionally with a search term)"),
    ("--safe-mode", "Start with all customizations (AGENTS.md, skills, installed plugins, hooks, MCP servers, custom commands and agents, output styles, workflows, custom themes, keybindings, and more) disabled — useful for troubleshooting a broken configuration. Admin-managed (policy) settings and the hooks of managed plugins still apply. Auth, model selection, built-in tools and plugins, and permissions work normally. Sets RYUZI_SAFE_MODE=1."),
    ("--session-id <uuid>", "Use a specific session ID for the conversation (must be a valid UUID)"),
    ("--setting-sources <sources>", "Comma-separated list of setting sources to load (user, project, local)."),
    ("--settings <file-or-json>", "Settings file or JSON string to load more settings from"),
    ("--strict-mcp-config", "Only use MCP servers from --mcp-config, ignoring all other MCP configurations"),
    ("--system-prompt <prompt>", "System prompt to use for the session"),
    ("--system-prompt-snapshot <on|off>", "Record the system prompt once per conversation and reuse it verbatim on every request and resume. on (the default, except under --bare outside cloud and background sessions): the prompt is rendered on the conversation's first request — a --system-prompt or --append-system-prompt included — sent, and recorded; every later request and resume sends the record as-is, even when a later launch passes different text, until the conversation is compacted. off: never record; the prompt is rendered fresh every request (for iterating on prompt text). (choices: \"on\", \"off\")"),
    ("--teleport [session]", "Resume a teleport session, optionally specify session ID"),
    ("--tmux", "Create a tmux session for the worktree (requires --worktree). Uses iTerm2 native panes when available; use --tmux=classic for traditional tmux."),
    ("--tools <tools...>", "Built-in tools to make available: \"\" for none, \"default\" for the default set, or tool names (e.g. \"Bash,Edit,Read\")"),
    ("--verbose", "Override the verbose setting"),
    ("-v, --version", "Output the version number"),
    ("-w, --worktree [name]", "Create a git worktree for this session (optionally named)"),
];

/// Ryuzi's own commands, absent from the comparator and listed alphabetically in COMMANDS.
const OWN_COMBO: Row = ("combo", "List, set or delete Combos");
const OWN_USAGE: Row = (
    "usage",
    "Show the quota of the signed-in subscription accounts",
);

const COMMANDS: &[Row] = &[
    ("accept-program [path]", "Let Ryuzi run a moved or newly installed program, such as git or bwrap. With no path, list what changed."),
    ("agents [options]", "Manage background agents"),
    ("attach <id|name>", "Open a background session in this terminal. <id> is the short id that `ryuzi --bg` prints and `ryuzi agents` lists. Part of the session name works too"),
    ("auth", "Manage authentication"),
    ("auto-mode", "Inspect or reset auto mode configuration"),
    OWN_COMBO,
    ("doctor", "Check the health of your Ryuzi installation. Reads settings files in the current directory without a trust prompt."),
    ("gateway [options]", "Run the enterprise auth/telemetry gateway"),
    ("import [options] [source]", "Import config from another AI coding agent into Ryuzi"),
    ("install [options] [target]", "Install the Ryuzi native build. Use [target] to pick a version (stable, latest, or a version number)"),
    ("logs <id|name>", "Print a background session's recent terminal output"),
    ("mcp", "Configure and manage MCP servers"),
    ("plugin|plugins", "Manage Ryuzi plugins"),
    ("purge [options] [path]", "Delete a project's Ryuzi data (transcripts, tasks, file history, and its entry in ~/.ryuzi.json) from this computer only"),
    ("respawn [options] [id]", "Restart a background session, or all of them with --all, so it runs the current Ryuzi version"),
    ("rm <id>", "If it's safe, remove a background session from the list and delete its worktree. Its conversation is kept: `ryuzi --resume` lists it. Works on sessions that have already exited"),
    ("setup-token", "Set up a long-lived authentication token (requires an account plan)"),
    ("stop|kill <id>", "Stop a background session. Its conversation is kept: `ryuzi attach <id>` opens it again, `ryuzi --resume` works once it is stopped"),
    ("ultrareview [options] [target]", "Run a cloud-hosted multi-agent code review of the current branch (or a PR number / base branch) and print the findings"),
    ("update|upgrade", "Check for updates and install if available; package-manager installs update through the package manager"),
    OWN_USAGE,
];

/// The options of `agents` (fixtures/background/bg-launch-options-piped.json, `expected.help`)
/// that Ryuzi has: neither `--restricted` nor `--setting-sources`, and `--mcp-config` once.
const AGENTS_OPTIONS: &[Row] = &[
    ("--add-dir <directory>", "Another directory Ryuzi can access in dispatched sessions (repeatable)"),
    ("--agent <agent>", "Default agent for sessions dispatched from agent view. Overrides the 'agent' setting."),
    ("--all", "With --json: also include completed background sessions"),
    ("--allow-dangerously-skip-permissions", "Make bypass-permissions mode available to dispatched sessions without defaulting to it"),
    ("--cwd <path>", "Show only background sessions started under <path>"),
    ("--dangerously-skip-permissions", "Alias for --permission-mode bypassPermissions"),
    ("--effort <level>", "Default effort level for sessions dispatched from agent view"),
    ("-h, --help", "Display help for command"),
    ("--json", "Print active sessions (interactive and background) as a JSON array and exit (for scripts; works without a terminal)"),
    ("--mcp-config <config>", "MCP server configuration to apply to dispatched sessions"),
    ("--model <model>", "Default model for sessions dispatched from agent view"),
    ("--permission-mode <mode>", "Default permission mode for sessions dispatched from agent view"),
    ("--plugin-dir <path>", "Load plugins from this directory for the agent view and dispatched sessions; a folder of plugins loads each child (repeatable)"),
    ("--settings <file-or-json>", "Settings file or JSON string to apply to the agent view and dispatched sessions"),
    ("--strict-mcp-config", "Only use MCP servers from --mcp-config in dispatched sessions"),
];

/// Renders root help `columns` wide, ending in LF.
pub(super) fn render(columns: usize) -> String {
    let sections = [
        ("Arguments:", ARGUMENTS),
        ("Options:", OPTIONS),
        ("Commands:", COMMANDS),
    ];
    laid_out(USAGE, DESCRIPTION, &sections, columns)
}

/// Renders the help of `agents` as [`render`] does the root's.
pub(super) fn agents(columns: usize) -> String {
    let sections = [("Options:", AGENTS_OPTIONS)];
    laid_out(
        "Usage: ryuzi agents [options]",
        "Manage background agents",
        &sections,
        columns,
    )
}

/// A command's help: its usage line, what it is and its `sections` of rows.
fn laid_out(usage: &str, description: &str, sections: &[(&str, &[Row])], columns: usize) -> String {
    let term_width = sections
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .map(|(term, _)| width(term))
        .max()
        .unwrap_or(0)
        .min(MAX_TERM_WIDTH);

    let mut lines = vec![usage.to_owned(), String::new()];
    lines.extend(wrap(description, columns));
    for (title, rows) in sections {
        lines.push(String::new());
        lines.push((*title).to_owned());
        for (term, description) in *rows {
            push_row(&mut lines, term, description, term_width, columns);
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn push_row(
    lines: &mut Vec<String>,
    term: &str,
    description: &str,
    term_width: usize,
    columns: usize,
) {
    // Two-space indent, the padded term column and a two-space gap precede each description line.
    let indent = term_width + 4;
    let description_width = columns.saturating_sub(indent);
    if width(term) > term_width || description_width < MIN_DESCRIPTION_WIDTH {
        let indent = " ".repeat(LONG_TERM_INDENT);
        lines.push(format!("  {term}"));
        lines.extend(
            wrap(description, columns.saturating_sub(LONG_TERM_INDENT))
                .into_iter()
                .map(|line| format!("{indent}{line}")),
        );
        return;
    }
    let mut wrapped = wrap(description, description_width).into_iter();
    let first = wrapped.next().unwrap_or_default();
    lines.push(format!("  {term:<term_width$}  {first}"));
    lines.extend(wrapped.map(|line| format!("{}{line}", " ".repeat(indent))));
}

/// Wraps greedily at spaces. A word wider than `limit` keeps a line to itself.
fn wrap(text: &str, limit: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut words = text.split(' ');
    let mut line = words.next().unwrap_or_default().to_owned();
    let mut line_width = width(&line);
    for word in words {
        let word_width = width(word);
        if line_width + 1 + word_width <= limit {
            line.push(' ');
            line.push_str(word);
            line_width += 1 + word_width;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
            line_width = word_width;
        }
    }
    lines.push(line);
    lines
}

/// Whether help lists `spelling` as a name of one of its options, such as `-v` or `--version`.
pub(super) fn lists_option(spelling: &str) -> bool {
    term(spelling).is_some()
}

/// The term help lists for the option `spelling` names, such as `-d, --debug [filter]` for `-d`.
pub(super) fn term(spelling: &str) -> Option<&'static str> {
    OPTIONS
        .iter()
        .map(|(term, _)| *term)
        .find(|term| names(term).any(|name| name == spelling))
}

/// The long name of each option that an unknown spelling is compared with. Where an option has
/// two long names, such as `--bg, --background`, the second one stands for it. Ryuzi's own
/// `--yolo` (ADR 0061) is not one: the reference suggests none for `--foo`
/// (fixtures/cli/combined-short-and-verbose-forms.json).
pub(super) fn suggestion_candidates() -> impl Iterator<Item = &'static str> {
    OPTIONS
        .iter()
        .filter_map(|(term, _)| names(term).filter(|name| name.starts_with("--")).last())
        .filter(|name| *name != "--yolo")
}

/// The names in an option's term, without its argument: `-d` and `--debug` in
/// `-d, --debug [filter]`.
pub(super) fn names(term: &'static str) -> impl Iterator<Item = &'static str> {
    term.split([' ', ','])
        .take_while(|token| !token.starts_with(['<', '[']))
        .filter(|token| !token.is_empty())
}

/// Visible width of help text, which holds no wide or combining characters.
fn width(text: &str) -> usize {
    text.chars().count()
}
