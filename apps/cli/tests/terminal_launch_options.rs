#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, raw, wait_exit, wait_for, wait_for_within, Probe, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const MAIN: &str = "claude-opus-5-5";
const BACKUP: &str = "claude-sonnet-4-6";
const KEY: &str = "sk-test-openai-NOT-REAL-0123456789";

fn models(requests: &[Json]) -> Vec<String> {
    requests
        .iter()
        .map(|request| {
            Json::parse(request["bodyUtf8"].str())["model"]
                .str()
                .to_owned()
        })
        .collect()
}

fn beta_headers(requests: &[Json]) -> Vec<Option<String>> {
    requests
        .iter()
        .map(|request| {
            request["headers"]
                .array()
                .iter()
                .find(|pair| pair[0].str().eq_ignore_ascii_case("anthropic-beta"))
                .map(|pair| pair[1].str().to_owned())
        })
        .collect()
}

fn beta_launch(model: &str, options: &[&str]) -> Vec<Json> {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "R18-FIRST-DONE");
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("OPENAI_BASE_URL", mock.openai_base_url()),
    ];
    if model.starts_with("openai::") {
        probe.save_key(&workspace, "openai", "OpenAI", KEY, &env);
    }
    let mut args = vec!["--model", model, "--permission-mode", "default"];
    args.extend(options);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        raw("prompt", "Reply with one line.\r"),
        wait_for("reply", "R18-FIRST-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&args, &workspace, SIZE, &steps, &env);
    assert_eq!(capture.exit_code(), 0);
    for message in ["--betas", "not allowed", "requires an Anthropic model"] {
        assert!(capture.output_time_of(message, 0).is_none(), "{message}");
    }
    for value in options.iter().skip(1) {
        assert!(capture.output_time_of(value, 0).is_none(), "{value}");
    }
    probe.assert_no_provider_request();
    mock.finish()
}

/// Replay the fixture's supported value: compare this build's main request headers with its
/// own baseline, as the recording does for the comparator's main and auxiliary requests.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_ignores_anthropic_betas() {
    let fixture = common::fixture("context/betas-shell.json");
    let baseline = beta_launch(MAIN, &[]);
    let case = &fixture["cases"][0];
    assert_eq!(
        case["firstMainRequest"]["anthropic-beta"],
        fixture["baseline"]["firstMainRequest"]["anthropic-beta"]
    );
    let args = case["argv"].strings();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let actual = beta_launch(MAIN, &args);
    assert_eq!(models(&baseline), [MAIN]);
    assert_eq!(models(&actual), [MAIN]);
    assert_eq!(beta_headers(&actual), beta_headers(&baseline));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_ignores_betas_on_another_provider() {
    let model = "openai::gpt-mock";
    let baseline = beta_launch(model, &[]);
    let actual = beta_launch(model, &["--betas", "context-1m-2025-08-07"]);
    assert_eq!(models(&baseline), ["gpt-mock"; 2]);
    assert_eq!(models(&actual), ["gpt-mock"; 2]);
    assert_eq!(beta_headers(&actual), beta_headers(&baseline));
    assert_eq!(actual[0]["path"], baseline[0]["path"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_fallback_answers_once_and_next_turn_starts_on_main() {
    let fixture = common::fixture("context/fallback-model-shell.json");
    let case = &fixture["cases"][0];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "reply:ok",
            "--respond",
            "reply:R18-SECOND-DONE",
        ],
    );
    let args = case["argv"].strings();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        raw("first", "Reply with one line.\r"),
        wait_for_within("fallback", "● ok", 30_000),
        raw("second", "Reply again with one line.\r"),
        wait_for("second reply", "R18-SECOND-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &args,
        &workspace,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(models(&mock.finish()), [MAIN, MAIN, MAIN, BACKUP, MAIN]);
    assert!(capture.output_time_of("Switched to", 0).is_none());
    let projects = probe.profile.join("projects");
    for file in common::shell::tree(&projects) {
        if file.ends_with(".jsonl") {
            let journal = std::fs::read_to_string(projects.join(file)).unwrap();
            assert!(!journal.contains("model_fallback"));
        }
    }
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_fallback_refuses_other_provider_unknown_selector_and_public_routes() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "unexpected request");
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("OPENAI_BASE_URL", mock.openai_base_url()),
    ];
    probe.save_key(&workspace, "openai", "OpenAI", KEY, &env);
    probe.write_settings(r#"{"combos":{"team":{"strategy":"priority","targets":[{"provider":"opencode-free","model":"example"}]}}}"#);
    for (model, fallback, expected) in [
        (MAIN, "openai::backup", "needs your confirmation"),
        (
            MAIN,
            "missing-provider::unknown",
            "Not logged in to provider: missing-provider",
        ),
        (
            "combo::team",
            BACKUP,
            "Cannot apply --fallback-model or --effort to this route.",
        ),
        (
            "opencode-free::example",
            BACKUP,
            "Cannot apply --fallback-model or --effort to this route.",
        ),
    ] {
        let args = ["--model", model, "--fallback-model", fallback];
        let mut print_args = vec!["-p", "Hello"];
        print_args.extend(args);
        let mut print_env = env.to_vec();
        print_env.push(("OPENAI_API_KEY", KEY.to_owned()));
        let print = probe.run_piped_with(&print_args, &workspace, &print_env);
        assert_eq!(print.status.code(), Some(1));
        let diagnostic = String::from_utf8(print.stderr).unwrap();
        assert!(diagnostic.contains(expected), "{diagnostic}");
        let capture = probe.launch_with(&args, &workspace, SIZE, &[wait_exit("exit")], &env);
        assert_eq!(capture.exit_code(), 1, "{model} -> {fallback}");
        assert_eq!(capture.transcript().concat().trim(), diagnostic.trim());
        assert!(capture.output_time_of("Switch model?", 0).is_none());
    }
    assert!(mock.finish().is_empty());
    probe.assert_no_provider_request();
}

/// A launch that configures no Model opens as it does without the option (ADR 0020), and the
/// fallback applies once a Model of its Provider is chosen.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_fallback_without_a_launch_model_applies_after_model() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "reply:ok",
        ],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        raw("switch", "/model anthropic::claude-opus-5-5\r"),
        wait_for("selected", "Set model to claude-opus-5-5"),
        raw("prompt", "Reply with one line.\r"),
        wait_for_within("fallback", "● ok", 30_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--fallback-model", BACKUP],
        &workspace,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(models(&mock.finish()), [MAIN, MAIN, MAIN, BACKUP]);
    probe.assert_no_provider_request();
}

/// An OpenAI fallback is resolved at launch; a later Anthropic Model must not use that ID.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_fallback_stays_on_its_launch_provider() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
        ],
    );
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("OPENAI_BASE_URL", mock.openai_base_url()),
    ];
    probe.save_key(&workspace, "openai", "OpenAI", KEY, &env);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        raw("switch", "/model anthropic::claude-opus-5-5\r"),
        wait_for("selected", "Set model to claude-opus-5-5"),
        raw("prompt", "Reply with one line.\r"),
        wait_for_within("overload", "Repeated 529", 30_000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[
            "--model",
            "openai::gpt-mock",
            "--fallback-model",
            "openai::backup",
        ],
        &workspace,
        SIZE,
        &steps,
        &env,
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(models(&mock.finish()), [MAIN, MAIN, MAIN]);
    probe.assert_no_provider_request();
}
