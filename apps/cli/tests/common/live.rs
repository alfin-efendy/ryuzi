//! Keyless live proof through Ryuzi's OpenCode Free Provider (ADR 0080).

use ryuzi_engine::adapters::output::catalog;

const ENDPOINT: &str = "https://opencode.ai/zen/v1/models";

pub struct FreeModels(Vec<(String, String)>);

impl FreeModels {
    pub fn fetch() -> Self {
        // The Windows test runner sends all other external traffic to a refusing proxy.
        #[cfg(windows)]
        std::env::set_var("NO_PROXY", "127.0.0.1,localhost,opencode.ai");
        let models = catalog::free_models().unwrap_or_else(|why| {
            panic!("cannot fetch OpenCode Free catalog at {ENDPOINT}: {why}")
        });
        assert!(!models.is_empty(), "no usable free Models at {ENDPOINT}");
        eprintln!("{ENDPOINT}: {} free Models: {models:?}", models.len());
        Self(models)
    }

    /// In catalog order, take the first Model of the requested format, falling
    /// back to the first available Model. Exclude the current Model for a switch.
    pub fn pick(&self, format: &str, current: Option<&str>) -> &str {
        let mut available = self.0.iter().filter(|(id, _)| Some(id.as_str()) != current);
        let (id, actual) = available
            .clone()
            .find(|(_, wire)| wire == format)
            .or_else(|| available.next())
            .unwrap_or_else(|| panic!("need two distinct free Models at {ENDPOINT}"));
        eprintln!("OpenCode Free: {id} ({actual}, requested {format})");
        id
    }
}

/// The CLI reports public access once before printing the reply.
pub fn stdout(output: std::process::Output) -> String {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        output.stderr, b"OpenCode Free uses public access. The service may refuse requests.\n",
        "{output:?}"
    );
    String::from_utf8(output.stdout).expect("UTF-8 stdout")
}
