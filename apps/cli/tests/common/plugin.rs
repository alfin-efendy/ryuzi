use std::fs;
use std::path::Path;

use super::json::Json;

/// The fixture's text with the comparator's plugin names in Ryuzi's (ADR 0046).
pub fn ryuzi_names(text: &str) -> String {
    text.replace(".claude-plugin", ".ryuzi-plugin")
        .replace("CLAUDE_PLUGIN_ROOT", "RYUZI_PLUGIN_ROOT")
        .replace("CLAUDE_PLUGIN_DATA", "RYUZI_PLUGIN_DATA")
}

/// The hook script the plugin's hook runs: it writes a marker beside the workspace, so a test
/// can tell that the hook ran.
const HOOK_SCRIPT: &str = "#!/bin/sh\necho ran > \"$RYUZI_PLUGIN_ROOT/../hook-ran\"\n";

/// Writes the plugin of plugin-dir-print.json into `dir` ('valid' or 'invalidManifest').
pub fn write_plugin(dir: &Path, contributions: &str) {
    let fixture = super::fixture("extensions/plugin-dir-print.json");
    let valid = &fixture["contributions"]["valid"];
    let Json::Object(files) = valid else {
        panic!("no valid contributions")
    };
    for (name, content) in files {
        let relative = ryuzi_names(name.strip_prefix("c10-plugin/").unwrap());
        let content = match relative.as_str() {
            "hooks/c10-hook.sh" => HOOK_SCRIPT.to_owned(),
            ".ryuzi-plugin/plugin.json" if contributions == "invalidManifest" => fixture
                ["contributions"]["invalidManifest"]["c10-plugin/.claude-plugin/plugin.json"]
                .str()
                .to_owned(),
            _ => ryuzi_names(content.str()),
        };
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// Writes the directory marketplace of enabled-plugins-and-disable-all-hooks-print.json into
/// `workspace`, with the plugin as `plugins/c10-plugin`.
pub fn write_market(workspace: &Path) {
    let market = workspace.join("c10-market");
    let manifest = market.join(".ryuzi-plugin").join("marketplace.json");
    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(
        manifest,
        "{\n  \"name\": \"c10-market\",\n  \"owner\": {\n    \"name\": \"C10 probe\"\n  },\n  \"plugins\": [\n    {\n      \"name\": \"c10-plugin\",\n      \"source\": \"./plugins/c10-plugin\",\n      \"description\": \"C10 probe plugin\"\n    }\n  ]\n}\n",
    )
    .unwrap();
    write_plugin(&market.join("plugins").join("c10-plugin"), "valid");
}
