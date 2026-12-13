//! The names a marketplace manifest may give a marketplace and its plugins, and how a plugin
//! operand names a plugin, as the comparator's marketplace schema and its `plugin` forms check
//! them (evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, groups c and d; the rules no case
//! measured are a static reading of the schema).

/// The comparator vendor's own marketplace names: none of them counts as impersonating it, and a
/// directory marketplace may not use one.
const OFFICIAL: [&str; 19] = [
    "claude-code-marketplace",
    "claude-code-plugins",
    "claude-plugins-official",
    "anthropic-marketplace",
    "anthropic-plugins",
    "agent-skills",
    "anthropic-agent-skills",
    "life-sciences",
    "knowledge-work-plugins",
    "claude-for-legal",
    "claude-for-financial-services",
    "financial-services-plugins",
    "first-party-plugins",
    "claude-tag-plugins",
    "claude-community",
    "claude-plugins-community",
    "healthcare",
    "anthropic-plugin-directory",
    "claude-plugin-directory",
];

/// The marketplace names kept for plugins that come from elsewhere, with what they are kept for
/// in Ryuzi's words (ADR 0003, ADR 0005; ADR 0022's neutral span for the vendor's hosted
/// account).
const RESERVED: [(&str, &str); 5] = [
    ("inline", "--plugin-dir session plugins"),
    ("builtin", "built-in plugins"),
    ("skills-dir", "plugins auto-loaded from .ryuzi/skills/"),
    ("synced", "plugins synced from your hosted account"),
    ("claude-plugin-test", "plugins loaded by ryuzi plugin test"),
];

/// The names JavaScript's objects inherit, which the comparator's add refuses to register.
const INHERITED: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// What follows "anthropic" or "claude" at the start of a name that claims to be the vendor's.
const CLAIMS: [&str; 5] = [
    "marketplace",
    "plugins",
    "official",
    "directory",
    "directories",
];

/// Why the marketplace schema refuses the name `name`, each issue in the schema's order; empty
/// when it accepts it.
pub fn market_issues(name: &str) -> Vec<String> {
    let mut issues = Vec::new();
    if name.is_empty() {
        issues.push("Marketplace must have a name".to_owned());
    }
    if name.contains(' ') {
        issues.push(
            "Marketplace name cannot contain spaces. Use kebab-case (e.g., \"my-marketplace\")"
                .to_owned(),
        );
    }
    if name.chars().any(is_control_or_bidi) {
        issues.push(
            "Marketplace name cannot contain control or bidirectional-formatting characters"
                .to_owned(),
        );
    }
    if name.contains(['/', '\\']) || name.contains("..") || name == "." {
        issues.push(
            "Marketplace name cannot contain path separators (/ or \\), \"..\" sequences, or be \
             \".\""
                .to_owned(),
        );
    }
    if impersonates(name) {
        issues.push(
            "Marketplace name impersonates an official Anthropic/Claude marketplace".to_owned(),
        );
    }
    let lower = name.to_lowercase();
    if let Some((_, kept_for)) = RESERVED.iter().find(|(reserved, _)| *reserved == lower) {
        issues.push(format!(
            "Marketplace name \"{lower}\" is reserved for {kept_for}"
        ));
    }
    issues
}

/// Whether `name` is one of the vendor's own marketplace names, which only its GitHub
/// organization may use.
pub fn is_official(name: &str) -> bool {
    OFFICIAL.contains(&name.to_lowercase().as_str())
}

/// Whether `name` can be the part of a plugin id after '@': a letter or digit, then letters,
/// digits, '-', '.' and '_'.
pub fn is_id_part(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
}

/// Whether `name` is a member every JavaScript object inherits.
pub fn is_inherited(name: &str) -> bool {
    INHERITED.contains(&name)
}

/// Whether `name` can be a folder of its own under the profile's marketplaces folder: not `.git`,
/// no path, and on Windows no trailing dot or space, no ':', no device name and no short name.
pub fn is_plain_folder(name: &str) -> bool {
    let folded = name.to_lowercase();
    if folded.trim_end_matches(['.', ' ']) == ".git" {
        return false;
    }
    let dots_only = name.starts_with('.') && name.chars().all(|c| c == '.' || c == ' ');
    if name.is_empty() || name.contains(['/', '\\']) || dots_only {
        return false;
    }
    !cfg!(windows)
        || !(name.ends_with(['.', ' ']) || name.contains(':') || is_device(name) || is_short(name))
}

/// A Windows device name, with or without an extension.
fn is_device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let stem = stem.to_lowercase();
    if ["con", "prn", "aux", "nul"].contains(&stem.as_str()) {
        return true;
    }
    let mut chars = stem.chars();
    let prefix: String = chars.by_ref().take(3).collect();
    let rest: Vec<char> = chars.collect();
    (prefix == "com" || prefix == "lpt")
        && matches!(rest.as_slice(), [c] if c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
}

/// A Windows 8.3 short name, such as `abcdef~1`.
fn is_short(name: &str) -> bool {
    let (stem, extension) = match name.split_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (name, None),
    };
    let units = |text: &str| text.encode_utf16().count();
    let extension_fits = extension
        .is_none_or(|extension| !extension.contains('.') && (1..=3).contains(&units(extension)));
    let Some((before, digits)) = stem.rsplit_once('~') else {
        return false;
    };
    (3..=8).contains(&units(stem))
        && extension_fits
        && (1..=6).contains(&units(before))
        && (1..=6).contains(&digits.len())
        && digits.chars().all(|c| c.is_ascii_digit())
}

/// Whether the marketplace schema accepts `name` as a plugin's name in a marketplace: not empty,
/// no space, no control or bidirectional-formatting character. An entry with another name is
/// left out of the marketplace.
pub fn is_plugin_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(' ') && !name.chars().any(is_control_or_bidi)
}

/// The sources whose plugins no marketplace backs, which an install refuses by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unbacked {
    /// `@inline`: a `--plugin-dir` plugin.
    Inline,
    /// `@skills-dir`: a plugin made from the profile's skills folder.
    SkillsDir,
    /// `@synced`: a plugin synced from an account.
    Synced,
}

/// How a plugin operand names a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    /// The plugin `name`, from the marketplace `market` or, without one, from any.
    Plugin {
        name: String,
        market: Option<String>,
    },
    /// A plugin of a source no marketplace backs.
    Unbacked(Unbacked),
}

/// What the plugin operand `operand` names, as the comparator reads it: a reserved source after
/// the last '@' (in any case) is that source; otherwise the name is what comes before the first
/// '@' and the marketplace what comes between it and the next.
pub fn operand(operand: &str) -> Operand {
    if let Some((_, after)) = operand
        .rsplit_once('@')
        .filter(|(before, _)| !before.is_empty())
    {
        match after.to_lowercase().as_str() {
            "inline" => return Operand::Unbacked(Unbacked::Inline),
            "skills-dir" => return Operand::Unbacked(Unbacked::SkillsDir),
            "synced" => return Operand::Unbacked(Unbacked::Synced),
            _ => {}
        }
    }
    if is_scoped_package(operand) || !operand.contains('@') {
        return Operand::Plugin {
            name: operand.to_owned(),
            market: None,
        };
    }
    let mut parts = operand.split('@');
    let name = parts.next().unwrap_or_default().to_owned();
    let market = parts.next().filter(|market| !market.is_empty());
    Operand::Plugin {
        name,
        market: market.map(str::to_owned),
    }
}

/// An npm package name with a scope, such as `@scope/name`.
fn is_scoped_package(text: &str) -> bool {
    let part = |part: &str| {
        let mut chars = part.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-._".contains(c))
    };
    !text.contains("..")
        && !text.contains("//")
        && text
            .strip_prefix('@')
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(scope, name)| part(scope) && part(name))
}

/// Whether the marketplace name `market` can be typed in the advice to update it: a word
/// character, then word characters, '.', '@' and '-'.
pub fn is_typable(market: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut chars = market.chars();
    chars.next().is_some_and(word) && chars.all(|c| word(c) || matches!(c, '.' | '@' | '-'))
}

/// A control character, or a bidirectional mark, embedding, override or isolate.
fn is_control_or_bidi(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Whether `name` claims to be one of the vendor's marketplaces: any name outside printable ASCII,
/// and names that join "anthropic" or "claude" with "official", or start with one of them
/// followed by a word such as "plugins", however they are separated.
fn impersonates(name: &str) -> bool {
    if is_official(name) {
        return false;
    }
    if !name.chars().all(|c| (' '..='~').contains(&c)) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    let trimmed = lower.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    if claims(&lower) || claims(trimmed) {
        return true;
    }
    let joined: String = lower.chars().filter(char::is_ascii_alphanumeric).collect();
    let together = [
        "officialanthropic",
        "officialclaude",
        "anthropicofficial",
        "claudeofficial",
    ];
    if together.iter().any(|word| joined.contains(word)) {
        return true;
    }
    let mut prefix = String::new();
    for segment in lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|segment| !segment.is_empty())
    {
        prefix.push_str(segment);
        if is_claimed_word(&prefix) {
            return true;
        }
        if prefix.len() > 21 {
            break;
        }
    }
    false
}

/// Whether the lowercase ASCII `text` has "official" and "anthropic" or "claude" next to each
/// other with only separators between, or starts with "anthropic" or "claude" and a claim word.
fn claims(text: &str) -> bool {
    let vendors = ["anthropic", "claude"];
    (0..text.len()).any(|at| {
        joins(text, at, &["official"], &vendors) || joins(text, at, &vendors, &["official"])
    }) || joins(text, 0, &vendors, &CLAIMS)
}

/// Whether `text` has one of `first` at `at`, then only separators, then one of `second`.
fn joins(text: &str, at: usize, first: &[&str], second: &[&str]) -> bool {
    let Some(rest) = text.get(at..) else {
        return false;
    };
    first.iter().any(|word| {
        rest.strip_prefix(word).is_some_and(|after| {
            let after = after.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
            second.iter().any(|claim| after.starts_with(claim))
        })
    })
}

/// "anthropic" or "claude" and a claim word, with an optional plural 's', and nothing else.
fn is_claimed_word(text: &str) -> bool {
    ["anthropic", "claude"]
        .iter()
        .filter_map(|vendor| text.strip_prefix(vendor))
        .any(|rest| {
            CLAIMS.contains(&rest)
                || rest
                    .strip_suffix('s')
                    .is_some_and(|rest| CLAIMS.contains(&rest))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACES: &str =
        "Marketplace name cannot contain spaces. Use kebab-case (e.g., \"my-marketplace\")";
    const CONTROL: &str =
        "Marketplace name cannot contain control or bidirectional-formatting characters";
    const PATH: &str =
        "Marketplace name cannot contain path separators (/ or \\), \"..\" sequences, or be \".\"";
    const IMPERSONATES: &str =
        "Marketplace name impersonates an official Anthropic/Claude marketplace";

    /// Groups c and d: the issues the comparator's add reported, in its order.
    #[test]
    fn the_schema_refuses_the_measured_names() {
        let cases: [(&str, &[&str]); 21] = [
            ("my market", &[SPACES]),
            ("a..b", &[PATH]),
            ("a/b", &[PATH]),
            ("a\\b", &[PATH]),
            (".", &[PATH]),
            ("", &["Marketplace must have a name"]),
            ("a\u{1}b", &[CONTROL, IMPERSONATES]),
            ("a\u{202E}b", &[CONTROL, IMPERSONATES]),
            ("a\u{200E}b", &[CONTROL, IMPERSONATES]),
            ("claude-marketplace", &[IMPERSONATES]),
            ("official-claude", &[IMPERSONATES]),
            ("caf\u{E9}", &[IMPERSONATES]),
            ("claude official", &[SPACES, IMPERSONATES]),
            ("my-claudeofficial", &[IMPERSONATES]),
            (
                "inline",
                &["Marketplace name \"inline\" is reserved for --plugin-dir session plugins"],
            ),
            (
                "Inline",
                &["Marketplace name \"inline\" is reserved for --plugin-dir session plugins"],
            ),
            (
                "builtin",
                &["Marketplace name \"builtin\" is reserved for built-in plugins"],
            ),
            (
                "skills-dir",
                &["Marketplace name \"skills-dir\" is reserved for plugins auto-loaded from .ryuzi/skills/"],
            ),
            (
                "synced",
                &["Marketplace name \"synced\" is reserved for plugins synced from your hosted account"],
            ),
            (
                "claude-plugin-test",
                &["Marketplace name \"claude-plugin-test\" is reserved for plugins loaded by ryuzi plugin test"],
            ),
            (
                "Claude-Plugin-Test",
                &["Marketplace name \"claude-plugin-test\" is reserved for plugins loaded by ryuzi plugin test"],
            ),
        ];
        for (name, issues) in cases {
            assert_eq!(market_issues(name), issues, "{name:?}");
        }
        for name in [
            "c10-market",
            "my.market",
            "claude-plugins-official",
            "a:b",
            ".git",
            "abc.",
            "con",
            "a!b",
            "constructor",
            "claudette",
            "anthropic-tools",
        ] {
            assert_eq!(market_issues(name), Vec::<String>::new(), "{name:?}");
        }
    }

    /// Static reading of the schema's impersonation rule, beyond the measured names.
    #[test]
    fn a_name_impersonates_the_vendor_by_its_words_however_separated() {
        for name in [
            "Anthropic_Plugins",
            "--claude-official",
            "x-official--anthropic",
            "claude.directories",
            "claude-pluginss",
            "anthropic-plugins-extra",
            "claude-plugins-x",
            "my-claude_official",
        ] {
            assert!(impersonates(name), "{name}");
        }
        for name in [
            "claude-code-plugins",
            "x-claude-plugins",
            "officially",
            "claude",
        ] {
            assert!(!impersonates(name), "{name}");
        }
    }

    #[test]
    fn a_marketplace_folder_is_a_plain_name() {
        for name in ["c10-market", "a.b", "con-tools", "lpt"] {
            assert!(is_plain_folder(name), "{name}");
        }
        for name in ["", ".git", ".GIT.", "a/b", "..", ". ."] {
            assert!(!is_plain_folder(name), "{name}");
        }
        if cfg!(windows) {
            for name in [
                "abc.",
                "con",
                "NUL.txt",
                "com1",
                "lpt\u{B9}",
                "a:b",
                "abcdef~1",
            ] {
                assert!(!is_plain_folder(name), "{name}");
            }
        }
    }

    #[test]
    fn plugin_ids_take_letters_digits_and_three_marks() {
        assert!(is_id_part("c10-market") && is_id_part("my.market") && is_id_part("a_b"));
        for name in ["", "-x", ".git", "a:b", "abcdef~1", "a!b", "caf\u{E9}"] {
            assert!(!is_id_part(name), "{name}");
        }
        assert!(is_typable("a..b") && is_typable("_x") && is_typable("a@b"));
        for market in ["my market", "-x", "march\u{E9}", ""] {
            assert!(!is_typable(market), "{market}");
        }
    }

    /// Groups c and d (c02, c04, c06, c07, c40, c41, d25, d27): how the comparator's install read
    /// these operands.
    #[test]
    fn an_operand_names_a_plugin_and_its_marketplace() {
        let plugin = |name: &str, market: Option<&str>| Operand::Plugin {
            name: name.into(),
            market: market.map(str::to_owned),
        };
        assert_eq!(
            operand("c10-plugin@c10-market"),
            plugin("c10-plugin", Some("c10-market"))
        );
        assert_eq!(
            operand("c10-plugin@x@c10-market"),
            plugin("c10-plugin", Some("x"))
        );
        assert_eq!(operand("c10-plugin"), plugin("c10-plugin", None));
        assert_eq!(operand("@c10-market"), plugin("", Some("c10-market")));
        // d27: a scoped package name is a plugin's name; with a marketplace after it, it is not.
        assert_eq!(operand("@scope/name"), plugin("@scope/name", None));
        assert_eq!(
            operand("@scope/name@c10-market"),
            plugin("", Some("scope/name"))
        );
        assert_eq!(operand("x@"), plugin("x", None));
        assert_eq!(
            operand("c10-plugin@Inline"),
            Operand::Unbacked(Unbacked::Inline)
        );
        assert_eq!(
            operand("c10-plugin@skills-dir"),
            Operand::Unbacked(Unbacked::SkillsDir)
        );
        assert_eq!(
            operand("c10-plugin@synced"),
            Operand::Unbacked(Unbacked::Synced)
        );
        assert_eq!(operand("@inline"), plugin("", Some("inline")));
    }

    #[test]
    fn a_plugin_name_has_no_space_or_control_character() {
        assert!(is_plugin_name("c10-plugin") && is_plugin_name("pl\u{FC}gin"));
        for name in ["", "c10 plugin", "c10\u{7}plugin", "a\u{2066}b"] {
            assert!(!is_plugin_name(name), "{name:?}");
        }
    }
}
