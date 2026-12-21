//! Mermaid flowcharts (`graph` and `flowchart`), drawn from a fence's statements
//! (research/mermaid-fences.md, section 4). Tickets 93 to 95 draw them; until then every
//! flowchart declines and its fence stays source.

/// The rows of the flowchart `statements` make within `cells` columns, or `None` when they make
/// none or it does not fit (`Ie` and `_e`).
pub(super) fn diagram(_statements: &[String], _cells: usize) -> Option<Vec<String>> {
    None
}
