//! `plugin install` against the recordings of 13 to 15 December 2026: what an operand names, what
//! an entry's source may be, the version and folder of the copy, and the settings it is enabled in.
//! They give a line whole, or by its start, its length and the places of some words. Ryuzi's line
//! is compared with the comparator's names put back, so that these numbers hold.
//!
//! What Ryuzi does otherwise on purpose, which the gap of f10-extensions-and-hooks R58 names: an
//! install that is refused writes nothing, where the comparator leaves an empty `enabledPlugins`
//! and, once an entry was looked at, an empty `plugins/cache`; and the vendor's directory of
//! plugins is neither asked nor named.

use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;
use crate::common::json::{quote, Json};
use crate::common::FreshDirs;
use crate::run::{
    assert_stdout, at, count, files, json_of, launch, launch_with, market, path_of, referred,
    ryuzis, seed_known, shown, trusted, write,
};

const KEY: &str = "c10-plugin@c10-market";
/// Where a recording has the install record, the settings and the lines of an install.
const INSTALL: &str = "extensions/enabled-plugins-and-disable-all-hooks-print.json";
/// The user settings the entry and version recordings begin with.
const SETTINGS: &str = "{\n  \"disableAutoMode\": \"disable\"\n}";

/// Ryuzi's line with the comparator's names.
fn comparators(line: &str) -> String {
    line.replace("ryuzi plugin ", "claude plugin ")
        .replace("your hosted account with", "your claude.ai account with")
        .replace("in your hosted account", "at claude.ai")
        .replace(".ryuzi-plugin", ".claude-plugin")
}

/// The line on `stream`, without its line feed and with the comparator's names.
fn line_of(stream: &str, name: &str) -> String {
    let line = stream.strip_suffix('\n');
    let line = line.unwrap_or_else(|| panic!("{name}: {stream:?} is no line"));
    assert!(!line.contains('\n'), "{name}: {stream:?} is one line");
    comparators(line)
}

/// Compares `line` with the recording's `{length, prefix, omitted, update}`.
fn assert_abridged(line: &str, recorded: &Json, name: &str) {
    assert_eq!(recorded["line"].integer(), 1);
    assert_eq!(
        line.chars().count(),
        count(&recorded["length"]),
        "{name}: {line}"
    );
    let Some(prefix) = recorded.get("prefix") else {
        return;
    };
    assert!(line.starts_with(prefix.str()), "{name}: {line}");
    let omitted = &recorded["omitted"];
    let rest = at(line, &omitted["offset"], 0);
    assert_eq!(rest.chars().count(), count(&omitted["length"]), "{name}");
    assert!(line.ends_with(&rest), "{name}");
    let markers = omitted.get("markers").map(Json::strings);
    for marker in markers.unwrap_or_default() {
        assert!(rest.contains(&marker), "{name}: {marker:?} in {rest:?}");
    }
    if let Some(update) = recorded.get("update") {
        assert_eq!(at(line, update, 0), "update", "{name}");
    }
}

/// Compares `line` with the recording's `{len, first60, …}`, whose places count `{ws}` as nine
/// characters.
fn assert_measured(line: &str, recorded: &Json, name: &str) {
    let expanded = |text: &str| text.replace("{ws}", "{run}\\ws");
    let line = expanded(line);
    let part = |place: &Json| -> String {
        let from = count(&place["offset"]);
        line.chars().skip(from).take(count(&place["len"])).collect()
    };
    assert_eq!(recorded["line"].integer(), 1);
    assert_eq!(
        line.chars().count(),
        count(&recorded["len"]),
        "{name}: {line}"
    );
    let start: String = line.chars().take(60).collect();
    assert_eq!(start, recorded["first60"].str(), "{name}");
    if let Some(text) = recorded.get("functionalText") {
        assert!(line.starts_with(text.str()), "{name}: {line}");
    }
    let Json::Object(members) = recorded else {
        panic!("no measure")
    };
    for (member, place) in members {
        if let Some(value) = place.get("value") {
            assert_eq!(part(place), expanded(value.str()), "{name}: {member}");
        }
        let markers = place.get("markers").map(Json::strings);
        let marker = place.get("marker").map(|marker| marker.str().to_owned());
        for marker in markers.unwrap_or_default().into_iter().chain(marker) {
            assert!(part(place).contains(&marker), "{name}: {member}");
        }
    }
    match recorded.get("updateSuffix") {
        None => {}
        Some(Json::Null) => {
            let guidance = &recorded["guidance"];
            let end = count(&guidance["offset"]) + count(&guidance["len"]);
            assert_eq!(line.chars().count(), end, "{name}: {line}");
        }
        Some(suffix) => assert_eq!(
            part(suffix),
            format!(
                "; `{} {}` re-records its version, {} to {}",
                suffix["command"].str(),
                suffix["tokens"].strings().join(" "),
                suffix["fromVersion"].str(),
                suffix["toVersion"].str()
            ),
            "{name}"
        ),
    }
}

/// What the recordings say an install left.
struct Installed<'a> {
    key: &'a str,
    scope: &'a str,
    version: &'a str,
    /// The folder of the copy, below `plugins/cache`.
    cache: &'a str,
    commit: Option<String>,
    /// A file of the plugin beside its manifest.
    beside: Option<&'a str>,
}

impl<'a> Installed<'a> {
    fn at(scope: &'a str, version: &'a str, cache: &'a str) -> Installed<'a> {
        Installed {
            key: KEY,
            scope,
            version,
            cache,
            commit: None,
            beside: None,
        }
    }

    /// The install a recording has as `{key, version, cache}`.
    fn recorded(recorded: &'a Json) -> Installed<'a> {
        Installed {
            key: recorded["key"].str(),
            ..Installed::at("user", recorded["version"].str(), recorded["cache"].str())
        }
    }

    /// `installed_plugins.json` as the recordings have it.
    fn records(&self) -> Json {
        let fixture = common::fixture(INSTALL);
        let text = fixture["cases"][7]["afterPrep"]["profile"][1].str();
        let text = text.strip_prefix("plugins/installed_plugins.json: ");
        let mut records = Json::parse(text.expect("the records"));
        let Json::Object(members) = &mut records else {
            panic!("no records")
        };
        assert_eq!(members[0], ("version".into(), Json::Number(2.0)));
        let Json::Object(plugins) = &mut members[1].1 else {
            panic!("no plugins")
        };
        plugins[0].0 = self.key.to_owned();
        let Json::Array(records_of) = &mut plugins[0].1 else {
            panic!("no record")
        };
        let Json::Object(record) = &mut records_of[0] else {
            panic!("no record")
        };
        for (member, value) in record.iter_mut() {
            let text = match member.as_str() {
                "scope" => self.scope.to_owned(),
                "version" => self.version.to_owned(),
                "installPath" => format!(
                    "{{profileDir}}\\plugins\\cache\\{}",
                    self.cache.replace('/', "\\")
                ),
                _ => continue,
            };
            *value = Json::String(text);
        }
        let mut add = |member: &str, text: String| {
            record.push((member.to_owned(), Json::String(text)));
        };
        if let Some(commit) = &self.commit {
            add("gitCommitSha", commit.clone());
        }
        if self.scope != "user" {
            add("projectPath", "{ws}".to_owned());
        }
        records
    }
}

/// A seeded run, and its files before the launch.
struct Run {
    dirs: FreshDirs,
    before: Vec<(PathBuf, String)>,
}

impl Run {
    fn seeded(dirs: FreshDirs) -> Run {
        Run {
            before: files(&dirs),
            dirs,
        }
    }

    fn profile(&self, name: &str) -> PathBuf {
        self.dirs.dir("config").join(name)
    }

    /// The settings file of `scope`.
    fn settings(&self, scope: &str) -> PathBuf {
        match scope {
            "user" => self.profile("settings.json"),
            _ => self.dirs.workspace.join(".ryuzi/settings.json"),
        }
    }

    /// The launch changed no file and made neither a cache nor an install record.
    fn assert_nothing_written(&self, name: &str) {
        assert_eq!(files(&self.dirs), self.before, "{name}: a file changed");
        for path in ["plugins/installed_plugins.json", "plugins/cache"] {
            assert!(!self.profile(path).exists(), "{name}: {path}");
        }
    }

    /// The launch enabled the plugin in the settings of its scope, which then have `enabled`,
    /// recorded it and copied its files, and changed nothing else.
    fn assert_installed(&self, installed: &Installed, enabled: &Json, name: &str) {
        let settings = self.settings(installed.scope);
        let records = self.profile("plugins/installed_plugins.json");
        let copy = self.profile("plugins/cache").join(installed.cache);
        let manifest = copy.join(".ryuzi-plugin").join("plugin.json");
        let mut made = vec![settings.clone(), records.clone(), manifest];
        made.extend(installed.beside.map(|file| copy.join(file)));
        let same = |one: &Path, other: &Path| one.components().eq(other.components());
        let changed: Vec<(PathBuf, String)> = files(&self.dirs)
            .into_iter()
            .filter(|file| !self.before.contains(file))
            .collect();
        for path in &made {
            let there = changed.iter().any(|(changed, _)| same(changed, path));
            assert!(there, "{name}: {path:?} is not written");
        }
        assert_eq!(changed.len(), made.len(), "{name}: {changed:?}");
        for (path, text) in &changed {
            if path.starts_with(&copy) {
                let source = self.before.iter().any(|(_, seeded)| seeded == text);
                assert!(source, "{name}: {path:?} is no copy");
            }
        }

        let before = self.before.iter().find(|(path, _)| same(path, &settings));
        let mut members = match before.map(|(_, text)| Json::parse(text)) {
            Some(Json::Object(members)) => members,
            _ => Vec::new(),
        };
        match members.iter_mut().find(|(key, _)| key == "enabledPlugins") {
            Some((_, value)) => *value = enabled.clone(),
            None => members.push(("enabledPlugins".into(), enabled.clone())),
        }
        let Json::Object(mut found) = json_of(&settings) else {
            panic!("{name}: no settings")
        };
        // Their order is that of plugin-settings-key-order-print.json, not of the seed.
        for members in [&mut members, &mut found] {
            members.sort_by(|(one, _), (other, _)| one.cmp(other));
        }
        assert_eq!(found, members, "{name}");

        let text = shown(&self.dirs, &fs::read_to_string(&records).unwrap());
        assert_eq!(Json::parse(&text), installed.records(), "{name}");
        assert!(
            text.starts_with("{\n  \"version\": 2,\n  \"plugins\": {\n    \"")
                && text.ends_with('}'),
            "{name}: {text}"
        );
    }
}

/// `{key: true}`.
fn only(key: &str) -> Json {
    Json::Object(vec![(key.to_owned(), Json::Bool(true))])
}

/// Writes the marketplace `name` with one plugin into the workspace's `folder`; `metadata` is a
/// member of its manifest.
fn write_market(dirs: &FreshDirs, folder: &str, name: &str, entry: &Json, metadata: Option<&Json>) {
    let mut members = vec![
        ("name".to_owned(), Json::String(name.to_owned())),
        ("owner".to_owned(), Json::parse(r#"{"name": "C10 Probe"}"#)),
        ("plugins".to_owned(), Json::Array(vec![entry.clone()])),
    ];
    members.extend(metadata.map(|metadata| ("metadata".to_owned(), metadata.clone())));
    let manifest = dirs.workspace.join(folder).join(".ryuzi-plugin");
    write(
        &manifest.join("marketplace.json"),
        &Json::Object(members).to_text(),
    );
}

/// The entry of a plugin in the folder `source` names.
fn entry(plugin: &str, source: &str, version: Option<&str>) -> Json {
    let member = |name: &str, value: &str| (name.to_owned(), Json::String(value.to_owned()));
    let mut members = vec![member("name", plugin), member("source", source)];
    members.extend(version.map(|version| member("version", version)));
    Json::Object(members)
}

/// Writes the manifest of `plugin` into the plugin folder `folder`.
fn write_manifest(folder: &Path, plugin: &str, version: Option<&str>) {
    let version = version.map(|version| format!(",\n  \"version\": {}", quote(version)));
    write(
        &folder.join(".ryuzi-plugin").join("plugin.json"),
        &format!(
            "{{\n  \"name\": {}{}\n}}",
            quote(plugin),
            version.unwrap_or_default()
        ),
    );
}

/// The text of `value`, or none for `null`.
fn optional(value: &Json) -> Option<&str> {
    match value {
        Json::Null => None,
        value => Some(value.str()),
    }
}

/// plugin-install-entry-refusals-print.json: a name the marketplace does not have, a source that
/// is missing, has no `./`, is a bare name without and with `metadata.pluginRoot`, or leaves the
/// marketplace.
#[test]
fn every_case_of_the_entry_refusals_recording_matches() {
    let fixture = common::fixture("extensions/plugin-install-entry-refusals-print.json");
    let mut compared = Vec::new();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        compared.push(name);
        let dirs = trusted();
        market(&dirs, "market");
        let given = &case["contributions"];
        write_market(
            &dirs,
            "market",
            "c10-market",
            &given["entry"],
            given.get("metadata"),
        );
        for folder in ["market/plugins/bare", "outside-plugin"] {
            write_manifest(&dirs.workspace.join(folder), "c10-plugin", Some("1.0.0"));
        }
        seed_known(&dirs, true);
        let run = Run::seeded(dirs);
        let (stdout, stderr, code) = launch(&run.dirs, &case["argv"].strings());
        let expect = &case["expect"];
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        assert_eq!(stdout, referred(&expect["stdoutUtf8"]), "{name}");
        if let Some(whole) = expect.get("stderrUtf8") {
            assert_eq!(stderr, whole.str(), "{name}");
        }
        if let Some(line) = expect.get("stderr") {
            assert_abridged(&line_of(&stderr, name), line, name);
        }
        let left = &expect["files"];
        if code == 0 {
            assert_eq!(
                left["cache"].str(),
                "plugins/cache/c10-market/c10-plugin/1.0.0/.claude-plugin/plugin.json"
            );
            run.assert_installed(
                &Installed::at("user", "1.0.0", "c10-market/c10-plugin/1.0.0"),
                &left["enabledPlugins"],
                name,
            );
        } else {
            assert_eq!(left["installedPlugins"].str(), "absent", "{name}");
            run.assert_nothing_written(name);
        }
    }
    assert_eq!(
        compared,
        [
            "entry-bad-name",
            "entry-no-source",
            "entry-no-dotslash",
            "entry-bare-no-root",
            "entry-bare-with-root",
            "entry-outside",
        ]
    );
}

/// plugin-install-operands-print.json: a plugin no marketplace backs, one without its marketplace,
/// more than one '@', a scoped package's name, and a plugin that is not offered.
#[test]
fn every_case_of_the_operands_recording_matches() {
    let fixture = common::fixture("extensions/plugin-install-operands-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        compared += 1;
        let dirs = trusted();
        market(&dirs, "market");
        match case.get("userSettings") {
            Some(settings) => {
                fs::remove_dir_all(dirs.workspace.join("market/plugins")).unwrap();
                write(&path_of(&dirs, "profile/settings.json"), settings.str());
            }
            None => seed_known(&dirs, true),
        }
        if name == "operand-unqualified" {
            let entry = entry("c10-plugin", "./plugins/c10-plugin", None);
            write_market(&dirs, "market2", "c10-market-2", &entry, None);
            let folder = dirs.workspace.join("market2/plugins/c10-plugin");
            write_manifest(&folder, "c10-plugin", Some("2.0.0"));
            let known = path_of(&dirs, "profile/plugins/known_marketplaces.json");
            let first = &json_of(&known)["c10-market"];
            let second = first.to_text().replace("\\\\market", "\\\\market2");
            let both = Json::Object(vec![
                ("c10-market".to_owned(), first.clone()),
                ("c10-market-2".to_owned(), Json::parse(&second)),
            ]);
            write(&known, &both.to_text());
        }
        let run = Run::seeded(dirs);
        // Where the comparator asks the vendor's directory through its proxy, Ryuzi asks nobody.
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", proxy.local_addr().unwrap());
        // The recorded profile is a folder of the home, which one line shows as `~`.
        let home = run.dirs.harness().to_string_lossy().into_owned();
        let extra = [
            ("HTTPS_PROXY", address.clone()),
            ("HTTP_PROXY", address),
            ("HOME", home.clone()),
            ("USERPROFILE", home),
        ];
        let (stdout, stderr, code) = launch_with(&run.dirs, &case["argv"].strings(), &extra);
        proxy.set_nonblocking(true).unwrap();
        let asked = proxy.accept().map(|_| ()).map_err(|error| error.kind());
        assert_eq!(asked, Err(ErrorKind::WouldBlock), "{name}");

        let expect = &case["expect"];
        assert_eq!(stdout, expect["stdoutUtf8"].str(), "{name}");
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        if code == 0 {
            assert_eq!(stderr, expect["stderrUtf8"].str(), "{name}");
            let left = &expect["files"];
            run.assert_installed(
                &Installed::recorded(&left["installed"]),
                &left["enabledPlugins"],
                name,
            );
            continue;
        }
        let line = line_of(&stderr, name);
        // The recorded launches had the profile in a folder of that name.
        let line = line.replace("~\\config\\", "~\\profile\\");
        if name == "operand-scoped" {
            assert_eq!(line, expect["stderr"]["prefix"].str());
        } else {
            assert_abridged(&line, &expect["stderr"], name);
        }
        run.assert_nothing_written(name);
    }
    assert_eq!(compared, 9);
}

/// plugin-install-setting-values-print.json: what an install makes of an `enabledPlugins` that is
/// no object or has odd values, and a version outside the Basic Multilingual Plane.
#[test]
fn every_case_of_the_setting_values_recording_matches() {
    let fixture = common::fixture("extensions/plugin-install-setting-values-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        compared += 1;
        let dirs = trusted();
        market(&dirs, "market");
        seed_known(&dirs, true);
        let settings = path_of(&dirs, "profile/settings.json");
        if let Json::Object(given) = &case["userSettings"] {
            let Json::Object(mut members) = json_of(&settings) else {
                panic!("no settings")
            };
            members.extend(given.iter().cloned());
            write(&settings, &Json::Object(members).to_text());
        }
        if let Some(given) = case.get("contributions") {
            let folder = dirs.workspace.join("market/plugins/c10-plugin");
            write_manifest(&folder, "c10-plugin", Some(given["version"].str()));
        }
        let run = Run::seeded(dirs);
        let (stdout, stderr, code) = launch(&run.dirs, &case["argv"].strings());
        let expect = &case["expect"];
        assert_eq!(stderr, expect["stderrUtf8"].str(), "{name}");
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        assert_stdout(&stdout, expect);
        if let Some(warning) = expect.get("warning") {
            // The places count the recorded run's profile path.
            let prefix = ryuzis(warning["prefix"].str());
            let guidance = &warning["guidance"];
            let shift = count(&guidance["offset"][0]) - prefix.chars().count();
            let line = stdout.lines().nth(1).unwrap();
            assert_eq!(
                at(line, &warning["offset"], shift),
                warning["member"].str(),
                "{name}"
            );
            assert_eq!(
                count(&guidance["offset"][1]),
                count(&warning["length"]),
                "{name}"
            );
        }
        let left = &expect["files"];
        run.assert_installed(
            &Installed::recorded(&left["installed"]),
            &left["enabledPlugins"],
            name,
        );
    }
    assert_eq!(compared, 6);
}

/// plugin-cache-name-forms-print.json: the folder of a copy, for versions and names of odd forms,
/// and the names that cannot be a plugin's id.
#[test]
fn every_case_of_the_cache_names_recording_matches() {
    let fixture = common::fixture("extensions/plugin-cache-name-forms-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        compared += 1;
        let given = &case["contributions"];
        let (name_of_market, plugin) = (given["marketplace"].str(), given["plugin"].str());
        let dirs = trusted();
        market(&dirs, "market");
        seed_known(&dirs, true);
        let entry = entry(plugin, "./plugins/c10-plugin", None);
        write_market(&dirs, "market", name_of_market, &entry, None);
        let folder = dirs.workspace.join("market/plugins/c10-plugin");
        write_manifest(&folder, plugin, given.get("version").map(Json::str));
        for file in ["settings.json", "plugins/known_marketplaces.json"] {
            let file = dirs.dir("config").join(file);
            let text = fs::read_to_string(&file).unwrap();
            let named = format!("\"{name_of_market}\"");
            write(&file, &text.replace("\"c10-market\"", &named));
        }
        let run = Run::seeded(dirs);
        let (stdout, stderr, code) = launch(&run.dirs, &case["argv"].strings());
        let expect = &case["expect"];
        assert_eq!(stdout, referred(&expect["stdoutUtf8"]), "{name}");
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        match expect.get("installed") {
            Some(installed) => {
                assert_eq!(stderr, expect["stderrUtf8"].str(), "{name}");
                let installed = Installed::recorded(installed);
                run.assert_installed(&installed, &only(installed.key), name);
            }
            None => {
                assert_abridged(&line_of(&stderr, name), &expect["stderr"], name);
                run.assert_nothing_written(name);
            }
        }
    }
    assert_eq!(compared, 11);
}

/// Seeds the marketplace and the profile of the entry and version recordings; the marketplace is
/// known.
fn seeded_entry(source: &str, version: Option<&str>) -> FreshDirs {
    let dirs = trusted();
    let entry = entry("c10-plugin", source, version);
    write_market(&dirs, "market", "c10-market", &entry, None);
    seed_known(&dirs, false);
    write(&path_of(&dirs, "profile/settings.json"), SETTINGS);
    dirs
}

/// The words of `case`'s launch, with what `variant` adds to them.
fn argv(fixture: &Json, variant: &Json) -> Vec<String> {
    let mut argv = fixture["argv"].strings();
    argv.extend(
        variant
            .get("argvAdd")
            .map(Json::strings)
            .unwrap_or_default(),
    );
    argv
}

/// Compares an install that the entry and version recordings have as `installed`.
fn assert_first_install(run: &Run, outcome: &(String, String, i64), scope: &str, name: &str) {
    let fixture = common::fixture("extensions/plugin-marketplace-install-versions-print.json");
    let expected = match scope {
        "user" => &fixture["expected"]["userInstall"],
        _ => &fixture["expected"]["projectInstall"],
    };
    let (stdout, stderr, code) = outcome;
    assert_eq!(*stdout, referred(&expected["stdoutUtf8"]), "{name}");
    assert_eq!(*stderr, expected["stderrUtf8"].str(), "{name}");
    assert_eq!(*code, expected["exitCode"].integer(), "{name}");
    assert_eq!(
        stdout.trim_end().chars().count(),
        count(&expected["stdoutLine"]["len"]),
        "{name}"
    );
    if scope == "user" {
        let entries = common::fixture("extensions/plugin-marketplace-entry-paths-print.json");
        assert_eq!(
            fs::read_to_string(run.settings("user")).unwrap(),
            entries["expected"]["installed"]["userSettings"].str(),
            "{name}"
        );
    }
}

/// plugin-marketplace-entry-paths-print.json: which paths of an entry stay inside the marketplace,
/// what is said when nothing or a file is there, and an install after a plain add.
#[test]
fn every_case_of_the_entry_paths_recording_matches() {
    let fixture = common::fixture("extensions/plugin-marketplace-entry-paths-print.json");
    let expected = &fixture["expected"];
    let copy = "c10-market/c10-plugin/1.0.0";
    let (mut compared, mut wrong) = (0, Vec::new());
    for case in fixture["cases"].array() {
        let variants = case.get("variants").map_or(&[][..], Json::array);
        for variant in variants {
            let name = variant["name"].str();
            compared += 1;
            let source = variant["source"].str().replace("{drive}", "C");
            let dirs = seeded_entry(&source, None);
            // The marketplace's own plugin is there whatever the entry names.
            write_manifest(
                &dirs.workspace.join("market/plugins/c10-plugin"),
                "c10-plugin",
                Some("1.0.0"),
            );
            let folder = optional(&variant["pluginDirectory"]).map(|folder| {
                match folder.strip_prefix("{home}\\") {
                    Some(target) => dirs.harness().join(target),
                    None => dirs.workspace.join(folder),
                }
            });
            if let Some(folder) = &folder {
                write_manifest(folder, "c10-plugin", Some("1.0.0"));
            }
            let mut beside = None;
            if let Some(Json::Object(given)) = variant.get("contributions") {
                for (file, text) in given {
                    match file.strip_prefix("market/") {
                        Some(_) => write(&dirs.workspace.join(file), text.str()),
                        None => {
                            write(&folder.as_ref().unwrap().join(file), text.str());
                            beside = Some(file.as_str());
                        }
                    }
                }
            }
            if name == "dj-junction" {
                let link = dirs.workspace.join("market").join("plugins").join("linked");
                let made = Command::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .args([&link, folder.as_ref().unwrap()])
                    .output()
                    .unwrap();
                assert!(made.status.success(), "{made:?}");
            }
            let run = Run::seeded(dirs);
            let argv = argv(&fixture, variant);
            let scope = if argv.contains(&"project".to_owned()) {
                "project"
            } else {
                "user"
            };
            let outcome = launch(&run.dirs, &argv);
            let install = match &variant["expect"] {
                Json::String(_) => "installed",
                expect => expect["install"].str(),
            };
            if install == "installed" {
                if outcome.2 != 0 {
                    wrong.push(format!("{name}: {outcome:?}"));
                    continue;
                }
                assert_first_install(&run, &outcome, scope, name);
                let recorded = &expected["installed"]["installedPlugins"];
                assert_eq!(
                    recorded["installPath"].str(),
                    format!(
                        "{{profileDir}}\\plugins\\cache\\{}",
                        copy.replace('/', "\\")
                    )
                );
                let mut installed = Installed::at(scope, recorded["version"].str(), copy);
                installed.beside = beside;
                run.assert_installed(&installed, &only(KEY), name);
            } else {
                let refused = &expected[install];
                let (stdout, stderr, code) = &outcome;
                if *code == 0 || !stderr.contains(refused["stderr"]["marker"]["value"].str()) {
                    wrong.push(format!("{name}: {outcome:?}"));
                    continue;
                }
                assert_eq!(*stdout, expected["outside"]["stdoutUtf8"].str(), "{name}");
                assert_eq!(*code, refused["exitCode"].integer(), "{name}");
                if let Some(whole) = refused.get("stderrUtf8") {
                    assert_eq!(stderr, whole.str(), "{name}");
                }
                assert_measured(&line_of(stderr, name), &refused["stderr"], name);
                assert!(!stderr.contains("a:b"), "{name}: {stderr}");
                run.assert_nothing_written(name);
            }
            // sf-trailing-slash: the same install again.
            for again in variant.get("launches").map_or(&[][..], |l| &l.array()[1..]) {
                let before = files(&run.dirs);
                let (stdout, stderr, code) = launch(&run.dirs, &again["argv"].strings());
                let expect = &again["expect"];
                assert_measured(&line_of(&stdout, name), &expect["stdout"], name);
                assert_eq!(stderr, expect["stderrUtf8"].str(), "{name}");
                assert_eq!(code, expect["exitCode"].integer(), "{name}");
                assert_eq!(files(&run.dirs), before, "{name}");
            }
        }
        if let Some(prep) = case.get("prep") {
            compared += 1;
            let dirs = trusted();
            market(&dirs, "market");
            write(&path_of(&dirs, "profile/settings.json"), SETTINGS);
            for launched in prep.array() {
                let (stdout, stderr, code) = launch(&dirs, &launched["argv"].strings());
                assert_eq!(stdout, referred(&launched["stdoutUtf8"]));
                assert_eq!(stderr, launched["stderrUtf8"].str());
                assert_eq!(code, launched["exitCode"].integer());
            }
            let after = &common::fixture(INSTALL)["cases"][7]["afterPrep"];
            let settings = after["userSettings"].str();
            let settings = settings
                .replace("{ws}\\\\c10-market", "{ws}\\\\market")
                .replace(
                    "  \"enabledPlugins\"",
                    "  \"disableAutoMode\": \"disable\",\n  \"enabledPlugins\"",
                );
            let profile = |file: &str| {
                let path = path_of(&dirs, &format!("profile/{file}"));
                shown(&dirs, &fs::read_to_string(path).unwrap())
            };
            assert_eq!(profile("settings.json"), settings);
            assert_eq!(
                Json::parse(&profile("plugins/installed_plugins.json")),
                Installed::at("user", "1.0.0", copy).records()
            );
            let known = after["profile"][0].str();
            let known = known.strip_prefix("plugins/known_marketplaces.json: ");
            let known = known.unwrap().replace("\\\\c10-market", "\\\\market");
            assert_eq!(
                Json::parse(&profile("plugins/known_marketplaces.json")),
                Json::parse(&known)
            );
            let markets = path_of(&dirs, "profile/plugins/marketplaces");
            assert!(common::entries_of(&markets).is_empty());
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(compared, 24);
}

/// plugin-marketplace-install-versions-print.json: the version of a copy from the manifest, the
/// entry or the plugin's repository, and what a second install says when it changed.
#[test]
fn every_case_of_the_install_versions_recording_matches() {
    let fixture = common::fixture("extensions/plugin-marketplace-install-versions-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        for variant in case["variants"].array() {
            let name = variant["name"].str();
            compared += 1;
            let dirs = seeded_entry(variant["source"].str(), optional(&variant["entryVersion"]));
            let folder = dirs.workspace.join("market/plugins/c10-plugin");
            write_manifest(&folder, "c10-plugin", optional(&variant["manifestVersion"]));
            let expect = &variant["expect"];
            let recorded = expect
                .get("installedPlugins")
                .filter(|recorded| matches!(recorded, Json::Object(_)))
                .unwrap_or_else(|| &expect["installedBeforeL2"]);
            let mut leaf = expect["cacheLeaf"].str().to_owned();
            let mut version = recorded["version"].str().to_owned();
            let mut commit = None;
            if let Some(prep) = variant.get("prep") {
                let git = |argv: &[String]| {
                    let output = Command::new("git")
                        .args(argv)
                        .current_dir(&folder)
                        .env("GIT_CONFIG_NOSYSTEM", "1")
                        .env("GIT_CONFIG_GLOBAL", "NUL")
                        .envs(["AUTHOR", "COMMITTER"].into_iter().flat_map(|who| {
                            [
                                (format!("GIT_{who}_NAME"), "Probe"),
                                (format!("GIT_{who}_EMAIL"), "probe@example.test"),
                            ]
                        }))
                        .output()
                        .unwrap();
                    assert!(output.status.success(), "{argv:?}: {output:?}");
                    String::from_utf8(output.stdout).unwrap().trim().to_owned()
                };
                let mut head = String::new();
                for step in prep["steps"].array() {
                    let words = step["argv"].strings();
                    head = git(&words.iter().map(|word| ryuzis(word)).collect::<Vec<_>>());
                }
                // The recorded commit has the comparator's file names, so its id is another.
                let old = prep["head"].str();
                assert_eq!((old.len(), head.len()), (40, 40));
                assert_eq!(recorded["gitCommitSha"].str(), old);
                assert_eq!((version.as_str(), leaf.as_str()), (&old[..12], &old[..12]));
                version = head[..12].to_owned();
                leaf = version.clone();
                commit = Some(head);
            }
            if let Some(points) = expect.get("codePoints") {
                let points: Vec<i64> = points.array().iter().map(Json::integer).collect();
                let found: Vec<i64> = leaf.chars().map(|c| u32::from(c).into()).collect();
                assert_eq!(found, points, "{name}");
                assert_eq!(leaf.chars().count(), count(&expect["codePointLen"]));
            }
            let run = Run::seeded(dirs);
            let argv = argv(&fixture, variant);
            let scope = recorded["scope"].str();
            let outcome = launch(&run.dirs, &argv);
            assert_first_install(&run, &outcome, scope, name);
            let cache = format!("c10-market/c10-plugin/{leaf}");
            let installed = Installed {
                commit,
                ..Installed::at(scope, &version, &cache)
            };
            run.assert_installed(&installed, &only(KEY), name);

            let Some(change) = variant.get("beforeLaunch2") else {
                continue;
            };
            write_manifest(&folder, "c10-plugin", optional(&change["manifestVersion"]));
            let before = files(&run.dirs);
            let (stdout, stderr, code) = launch(&run.dirs, &argv);
            let expect = &expect["launch2"];
            assert_measured(&line_of(&stdout, name), &expect["stdout"], name);
            assert_eq!(stderr, expect["stderrUtf8"].str(), "{name}");
            assert_eq!(code, expect["exitCode"].integer(), "{name}");
            assert_eq!(files(&run.dirs), before, "{name}: a file changed");
        }
    }
    assert_eq!(compared, 13);
}
