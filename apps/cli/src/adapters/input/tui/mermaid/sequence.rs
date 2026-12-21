//! Mermaid sequence diagrams, drawn from a fence's statements (research/mermaid-fences.md,
//! section 5). Tickets 91 and 92 draw them; until then every sequence diagram declines and its
//! fence stays source.

/// The rows of the sequence diagram `statements` make within `cells` columns, or `None` when they
/// make none or it does not fit (`Ge` and `He`).
pub(super) fn diagram(_statements: &[String], _cells: usize) -> Option<Vec<String>> {
    None
}
