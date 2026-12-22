//! Which definition a name runs, at the catalog's public functions, with stub built-in, plugin
//! and custom definitions and a stub validity check (a script is valid unless it holds
//! `BROKEN`). The order and the winners are those of fixtures/background/
//! workflow-names-print.json; the plugin and built-in rules are the comparator's source
//! (chunk-00wsp1ym.js `TBt`), as no plugin can be recorded before F10.

use super::*;

fn definition(source: Source, name: &str, marker: &str) -> Definition {
    Definition {
        source,
        name: name.to_owned(),
        description: format!("Marker {name}"),
        script: format!(
            "export const meta = {{ name: '{name}', description: 'x' }};\nreturn '{marker}';\n"
        ),
        file: None,
    }
}

fn valid(script: &str) -> bool {
    !script.contains("BROKEN")
}

fn marker<'a>(catalog: &'a Catalog, name: &str) -> &'a str {
    let script = &catalog.find(name).expect(name).script;
    script
        .split("return '")
        .nth(1)
        .unwrap()
        .split('\'')
        .next()
        .unwrap()
}

/// n-repo-trusted: the user's marker, the repository root's and the workspace's; the nearest
/// wins, then any project over the user; a nearer copy that does not pass validation leaves the
/// farther one; the custom names are listed by name after the built-in ones.
#[test]
fn the_nearest_valid_definition_wins_and_names_are_listed_by_name() {
    let found = Found {
        user: vec![
            definition(Source::User, "marker", "user-marker"),
            definition(Source::User, "user-only", "user-only-marker"),
            definition(Source::User, "ws-only", "user-ws-only-marker"),
        ],
        projects: vec![
            vec![
                definition(Source::Project, "marker", "ws-marker"),
                definition(Source::Project, "ws-only", "ws-only-marker"),
                definition(Source::Project, "shadow", "BROKEN"),
                definition(Source::Project, "broken", "BROKEN"),
            ],
            vec![
                definition(Source::Project, "marker", "root-marker"),
                definition(Source::Project, "root-only", "root-only-marker"),
                definition(Source::Project, "shadow", "root-shadow-marker"),
            ],
        ],
    };
    let builtin = vec![definition(Source::BuiltIn, "deep-research", "built-in")];
    let catalog = Catalog::new(builtin, Vec::new(), found, valid);
    assert_eq!(
        catalog.available(),
        "deep-research, broken, marker, root-only, shadow, user-only, ws-only"
    );
    assert_eq!(marker(&catalog, "marker"), "ws-marker");
    assert_eq!(marker(&catalog, "shadow"), "root-shadow-marker");
    assert_eq!(marker(&catalog, "ws-only"), "ws-only-marker");
    assert_eq!(marker(&catalog, "broken"), "BROKEN");
    assert_eq!(catalog.find("marker").unwrap().source, Source::Project);
    assert!(catalog.find("nope").is_none());
}

/// A valid custom definition replaces a plugin's and a built-in one of its name, and a plugin's
/// replaces a built-in one; one that does not pass validation leaves the earlier one. The
/// listing keeps the built-in ones first, then the plugins', then the custom ones.
#[test]
fn custom_definitions_come_before_plugins_and_built_in_ones() {
    let builtins = vec![
        definition(Source::BuiltIn, "zeta", "built-in-zeta"),
        definition(Source::BuiltIn, "shared", "built-in-shared"),
        definition(Source::BuiltIn, "plugged", "built-in-plugged"),
        definition(Source::BuiltIn, "kept", "built-in-kept"),
    ];
    let plugins = vec![
        definition(Source::Plugin, "plugged", "plugin-plugged"),
        definition(Source::Plugin, "shared", "plugin-shared"),
        definition(Source::Plugin, "alpha", "plugin-alpha"),
    ];
    let found = Found {
        user: vec![definition(Source::User, "kept", "BROKEN")],
        projects: vec![vec![definition(Source::Project, "shared", "custom-shared")]],
    };
    let catalog = Catalog::new(builtins, plugins, found, valid);
    assert_eq!(marker(&catalog, "shared"), "custom-shared");
    assert_eq!(marker(&catalog, "plugged"), "plugin-plugged");
    assert_eq!(marker(&catalog, "kept"), "built-in-kept");
    assert_eq!(
        catalog.names(),
        ["zeta", "kept", "plugged", "alpha", "shared"]
    );
}

/// Nothing found lists `(none)`.
#[test]
fn an_empty_catalog_lists_none() {
    let catalog = Catalog::new(Vec::new(), Vec::new(), Found::default(), valid);
    assert_eq!(catalog.available(), "(none)");
}

/// The comparator's localeCompare: case does not decide before the letters do, a hyphen sorts
/// before a letter (c-child: child-a, deep, deep-throw), and an underscore before a hyphen (the
/// root collation).
#[test]
fn names_sort_without_regard_to_case() {
    let found = Found {
        user: Vec::new(),
        projects: vec![vec![
            definition(Source::Project, "deep-throw", "a"),
            definition(Source::Project, "Beta", "b"),
            definition(Source::Project, "deep", "c"),
            definition(Source::Project, "child-a", "d"),
            definition(Source::Project, "alpha", "e"),
            definition(Source::Project, "deep_scan", "f"),
        ]],
    };
    let catalog = Catalog::new(Vec::new(), Vec::new(), found, valid);
    assert_eq!(
        catalog.names(),
        [
            "alpha",
            "Beta",
            "child-a",
            "deep",
            "deep_scan",
            "deep-throw"
        ]
    );
}
