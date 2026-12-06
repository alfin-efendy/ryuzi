//! The loopback recording stand-in for the Anthropic Messages API, `tools/mock-provider`, as the
//! print fixtures were measured against it (seam S3).

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;

use super::json::Json;

/// A running mock that logs every request it receives.
pub struct MockProvider {
    child: Child,
    port: u16,
    log: PathBuf,
}

impl MockProvider {
    /// Starts the mock on a free loopback port. It answers every Messages request with `reply`,
    /// streamed when the request asks for a stream, and logs to `mock.jsonl` in `dir`.
    pub fn start(dir: &Path, reply: &str) -> MockProvider {
        let log = dir.join("mock.jsonl");
        let mut child = Command::new(binary())
            .arg("--log")
            .arg(&log)
            .args(["--reply", reply])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start the mock provider");
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .expect("read the mock's address");
        let port = line
            .trim_end()
            .strip_prefix("listening http://127.0.0.1:")
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("unexpected mock banner: {line:?}"));
        MockProvider { child, port, log }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The base URL a client points at the mock.
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Stops the mock and returns the requests it logged, in the order they arrived.
    pub fn finish(mut self) -> Vec<Json> {
        if let Ok(mut control) = TcpStream::connect(("127.0.0.1", self.port)) {
            let _ = control.write_all(
                b"POST /__mock/shutdown HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\r\n",
            );
            let _ = control.read_to_end(&mut Vec::new());
        }
        let _ = self.child.wait();
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(Json::parse)
            .filter(|record| record["type"].str() == "request")
            .collect()
    }
}

impl Drop for MockProvider {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Builds `tools/mock-provider` into its own target directory once per test run.
fn binary() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/mock-provider");
        let target = package.join("target");
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args([
                "build",
                "--release",
                "--locked",
                "--quiet",
                "--manifest-path",
            ])
            .arg(package.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .expect("run cargo to build the mock provider");
        assert!(
            status.success(),
            "building the mock provider failed: {status}"
        );
        target
            .join("release")
            .join(format!("mock-provider{}", env::consts::EXE_SUFFIX))
    })
}
