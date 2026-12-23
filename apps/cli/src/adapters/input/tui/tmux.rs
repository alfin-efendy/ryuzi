//! The notice of a shell that runs inside a tmux session: its name and how to detach.

use crate::adapters::input::debug::truthy;

/// The notice the `RYUZI_TMUX_*` variables that `var` reads ask for.
pub fn notice(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let session = var("RYUZI_TMUX_SESSION").filter(|name| !name.is_empty())?;
    // The recording writes a missing prefix as this word.
    let prefix = var("RYUZI_TMUX_PREFIX").unwrap_or_else(|| "undefined".into());
    let detach = match truthy(var("RYUZI_TMUX_PREFIX_CONFLICTS")) {
        true => format!("{prefix} {prefix} d (press prefix twice - Ryuzi uses {prefix})"),
        false => format!("{prefix} d"),
    };
    Some(format!("tmux session: {session} · detach with {detach}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Every case of fixtures/background/tmux-hints-120x40.json: the row that names the session,
    /// or none, from the case's variables. The `CLAUDE_CODE_` names are read as `RYUZI_`
    /// (ADR 0004) and the comparator's name in the explanation is Ryuzi's (ADR 0001).
    #[test]
    fn each_recorded_environment_gives_its_recorded_row() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/background/tmux-hints-120x40.json"
        ))
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let env = case["env"].as_object().unwrap();
            let row = ["start", "detailed"]
                .iter()
                .filter_map(|shot| case["snapshots"][shot].as_object())
                .flat_map(|rows| rows.values())
                .filter_map(|row| row.as_str())
                .find(|row| row.contains("tmux session:"))
                .map(|row| {
                    row.trim_start_matches(['▎', ' '])
                        .replace("Claude uses", "Ryuzi uses")
                });
            let shown = notice(|name| {
                let theirs = name.replace("RYUZI_", "CLAUDE_CODE_");
                Some(env.get(&theirs)?.as_str()?.to_owned())
            });
            assert_eq!(shown, row, "{}", case["name"]);
        }
    }
}
