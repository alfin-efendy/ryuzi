//! Reply cells and their OSC 8 spans on the inbox Windows console host.
#![cfg(windows)]

mod common;

use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, keys, quick, row, text, wait_for, Probe, PRODUCT, VERSION,
};

#[test]
#[ignore = "needs the Windows pseudo console"]
fn reply_links() {
    let fixture = common::fixture("terminal/reply-links-120x40.json");
    let motion = regex::Regex::new(r"\x1b\[[0-9;]*[CHm]").unwrap();
    let osc = regex::Regex::new(r"\x1b\]8;[^;]*;([^\x1b]+)\x1b\\([^\x1b\r\n]*)").unwrap();
    for case in fixture["cases"].array() {
        let probe = Probe::new();
        let workspace = probe.dir("home/workspace");
        std::fs::write(probe.dir("home/workspace/docs").join("guide.md"), "Guide").unwrap();
        probe.seed_profile(&[&workspace]);
        let mock = MockProvider::start(&probe.dir("mock"), case["reply"].str());
        let mut steps = vec![
            wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", fixture["prompt"].str()),
            quick(keys("submit", &["Enter"])),
            wait_for("reply", "LINKS-DONE"),
            wait_for("done", " · done "),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(
            &[],
            &workspace,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
            ],
        );
        assert_eq!(capture.exit_code(), 0);
        mock.finish();
        let screen = capture.screen("done");
        let rows = case["rows"].array();
        let first = (0..40).find(|&i| row(screen, i) == rows[0].str()).unwrap();
        for (i, expected) in rows.iter().enumerate() {
            assert_eq!(row(screen, first + i), expected.str());
        }
        // conhost adds ids and may switch directly from one link to the
        // next across a cursor move, without an intervening OSC 8 close.
        let raw = String::from_utf8_lossy(capture.output_after("submit"));
        let raw = motion.replace_all(&raw, "");
        let links = osc
            .captures_iter(&raw)
            .map(|c| (c[1].to_owned(), c[2].to_owned()))
            .collect::<Vec<_>>();
        let expected_links = case["links"].array();
        for (url, label) in &links {
            assert!(
                expected_links
                    .iter()
                    .any(|link| link["target"].str() == url && link["label"].str() == label),
                "unexpected link {url:?} on {label:?}"
            );
        }
        for link in expected_links {
            let expected = (
                link["target"].str().to_owned(),
                link["label"].str().to_owned(),
            );
            assert!(
                links.contains(&expected),
                "missing {expected:?} in {links:?}"
            );
        }
    }
}
