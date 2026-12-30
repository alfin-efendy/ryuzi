use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::common::tools;

/// The loopback MCP server `tools/mcp-peer`, built once per test process.
pub fn peer() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| tools::build("mcp-peer", "mcp-peer"))
}
