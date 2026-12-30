//! Project descriptions in the command and mention lists.
use super::*;
use serde_json::Value;

fn project(data: &Value) -> Scratch {
    let workspace = Scratch::new(data["case"].as_str().unwrap());
    for (file, text) in data["contributions"]["workspace"].as_object().unwrap() {
        let path = workspace.0.join(file.replace(".claude/", ".ryuzi/"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text.as_str().unwrap()).unwrap();
    }
    workspace
}

// Absolute path matches depend on the name of the probe folder. Give the index
// the recorded candidates under a stable root, independent of RYUZI_TEST_ROOT.
#[derive(Debug)]
struct ProjectPaths(Vec<String>);

impl Paths for ProjectPaths {
    fn top_level(&self) -> Vec<String> {
        vec![".ryuzi\\".into()]
    }

    fn index(&self) -> mention::Index {
        mention::Index::new(self.0.clone())
    }
}

fn check_draft(shell: &Shell, step: &Value, expected: &[String]) {
    let rows = shell.screen();
    assert_eq!(rows[36], "─".repeat(120));
    assert_eq!(rows[37], step["rowsChanged"]["37"]);
    assert_eq!(rows[38], rows[36]);
    assert_eq!(rows[39], "  ⏸ manual mode on");
    let cursor = &step["drawnCursor"];
    assert_eq!(
        shell.inverse(),
        [(37, cursor["column"].as_u64().unwrap() as usize)]
    );
    // TestBackend stores a space in the second cell of each wide grapheme.
    use unicode_segmentation::UnicodeSegmentation;
    for (actual, line) in rows[36 - expected.len()..36].iter().zip(expected) {
        let padded: String = line
            .graphemes(true)
            .map(|g| {
                if draft::grapheme_cells(g) == 2 {
                    format!("{g} ")
                } else {
                    g.into()
                }
            })
            .collect();
        assert_eq!(actual, &padded);
    }
}

#[test]
fn descriptions_wide_120x40() {
    replay(include_str!(
        "../../../../../../../tests/fixtures/discovery/descriptions-wide-120x40.json"
    ));
}

#[test]
fn descriptions_yaml_120x40() {
    replay(include_str!(
        "../../../../../../../tests/fixtures/discovery/descriptions-yaml-120x40.json"
    ));
}

fn replay(raw: &str) {
    let data: Value = serde_json::from_str(raw).unwrap();
    let workspace = project(&data);
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let mut shell = contribution_shell(
        &mut boot,
        talk(chat(std::slice::from_ref(&provider))).0,
        &workspace.0,
        vec![],
    );
    // The three short probe agent paths tie in the index. Supply the
    // recording's enumeration order rather than depending on read_dir.
    let mut paths: Vec<_> = data["contributions"]["workspace"]
        .as_object()
        .unwrap()
        .keys()
        .rev()
        .map(|name| name.replace(".claude/", ".ryuzi/").replace('/', "\\"))
        .collect();
    let absolute: Vec<_> = paths
        .iter()
        .map(|path| format!(r"D:\wide-path-a\ws\{path}"))
        .collect();
    paths.extend(
        mention::folders(&absolute, '\\')
            .into_iter()
            .filter(|p| p.contains(".ryuzi")),
    );
    paths.extend(absolute);
    shell.composer = Composer::new(
        shell.skills.as_ref().unwrap().catalog.clone(),
        Some(Box::new(ProjectPaths(paths))),
    )
    .with_agents({
        let mut agents = agents::project(&workspace.0);
        agents.sort_by(|a, b| a.name.cmp(&b.name));
        agents
    });
    let start = shell.screen();
    assert_eq!(shell.inverse(), [(37, 2)]);
    assert_eq!(start[39], DEFAULT_FOOTER);
    let steps = data["launches"][0]["steps"].as_array().unwrap();
    let mut now = Instant::now();
    for (i, step) in steps.iter().enumerate() {
        let input = &step["input"];
        if let Some(text) = input["text"].as_str() {
            for c in text.chars() {
                assert!(shell
                    .input(Input::Key(Key::Char(c)), now, WIDTH, HEIGHT)
                    .is_empty());
            }
            if i == 0 {
                // Conhost captured just the first code point of each emoji.
                let list: Vec<_> = (31..36)
                    .map(|r| {
                        let Some(line) = step["rowsChanged"][r.to_string()].as_str() else {
                            return String::new();
                        };
                        // Without bundled skills descriptions start at 23 instead of 32.
                        let row: String =
                            line.chars().take(23).chain(line.chars().skip(32)).collect();
                        row.replace('👩', "👩‍💻")
                            .replace('🇮', "🇮🇩")
                            .replace('👍', "👍🏽")
                    })
                    .collect();
                check_draft(&shell, step, &list);
            } else {
                shell.wait_for_paths();
                let list: Vec<_> = (31..36)
                    .map(|r| {
                        step["rowsChanged"][r.to_string()]
                            .as_str()
                            .unwrap()
                            .replace("{workspace}", r"D:\wide-path-a\ws")
                            .replace(".claude", ".ryuzi")
                    })
                    .collect();
                check_draft(&shell, step, &list);
            }
        } else {
            let mut effects = Vec::new();
            for key in input["keys"].as_array().unwrap() {
                assert_eq!(key, "Ctrl+C");
                effects.extend(shell.input(Input::Key(Key::CtrlC), now, WIDTH, HEIGHT));
            }
            if i == 4 {
                assert_eq!(effects, [Effect::Exit]);
            } else {
                assert!(effects.is_empty());
            }
            assert!(shell.composer.draft().text().is_empty());
        }
        now += Duration::from_millis(input["readAfterMs"].as_u64().unwrap_or(0));
        shell.composer.expire(now);
    }
    assert!(shell.transcript.is_empty());
    assert!(provider.requests().is_empty());
    for (file, text) in data["contributions"]["workspace"].as_object().unwrap() {
        let path = workspace.0.join(file.replace(".claude/", ".ryuzi/"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), *text);
    }
}
