//! Whether an Action may run (the original product design "Action and permission"; ADR 0025): the
//! permission mode, the rules from the command line and the settings files, and the decision for
//! one call, made before any effect. Rules keep the comparator's syntax: a tool name alone, or a
//! tool name with its content in parentheses, such as `Bash(git *)` or `Edit(src/**)`
//! (fixtures/settings/permission-rule-forms-print.json).

mod certain;
mod clamp;
mod command_class;
mod globs;
mod hook_paths;
mod operands;
mod outside;
mod places;
mod policy;
mod shell_lexing;
mod types;
pub use clamp::{parsed as parsed_entry, BadEntry as BadClampEntry, Clamp, Outside};
pub use command_class::{command_class, only_reads, CommandClass};
pub(crate) use operands::action as bash_action;
use operands::{
    dangerous_removal, file_command, flagged, outside_question, path_needs_approval, read_free,
    redirection_path, unchecked_operand, FILE_COMMANDS,
};
pub use operands::{echoes_home, mkdir_output};
pub(crate) use shell_lexing::command_parts;
#[cfg(test)]
use shell_lexing::plain_command_words;
use shell_lexing::{
    bash_readings, before_comment, decimal, digits_before_redirect, has_here_document,
    here_document_lines, joined_lines, lex, mark_home, opened_groups, part_has_unicode_blank,
    readings_with, redirection_end, shell_blanks, shell_words, tokens, unicode_blank,
    unquoted_substitutions, without_comments, word_space, word_text, Read, HOME_MARK,
    MOST_READINGS,
};
pub use shell_lexing::{command_substitution, hidden, leading_assignments, split_command};
mod wrappers;
pub use wrappers::ends_in_wrapper;

use globs::{bash_matches, has_wildcard, inside, normalize, path_matches, wildcard};
pub use globs::{posix_path, read_folder_rule, same_path, same_spelling};
use hook_paths::{
    check_hook_paths, hook_option_value, mentions_protected_name, protected_name,
    protected_pattern, shell_path, shell_targets_allowed, tree_names_root, tree_word_and_root,
    written_absolute, HookShell, Protected,
};
pub use places::Places;
pub use policy::{supported_host_name, Policy};
pub use types::{
    Ask, Call, Decision, DeclaredMode, Denial, Grant, HookBlock, Kind, Launch, McpServer, Mode,
    Rule, Source, SourceSettings,
};

#[cfg(test)]
mod tests {
    use super::{Places, Rule};
    use std::path::PathBuf;

    pub(super) fn rule(text: &str) -> Rule {
        Rule::parse(text).unwrap()
    }

    pub(super) fn places() -> Places {
        Places {
            working: vec![PathBuf::from(fixture_path!("ws"))],
            home: Some(PathBuf::from(fixture_path!())),
        }
    }

    pub(super) fn removal_places() -> Places {
        Places {
            working: vec![PathBuf::from(fixture_path!("outer", "ws"))],
            home: Some(PathBuf::from(fixture_path!())),
        }
    }
}
