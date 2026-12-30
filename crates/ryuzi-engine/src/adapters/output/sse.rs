//! Server-sent events, as the Provider adapters read a streamed reply's body.

use std::io::{self, BufRead};

use crate::domain::turn::TurnError;

/// Calls `apply` with the data of each server-sent event, in order, until the body ends or
/// `apply` reports that the reply is complete or failed. Lines are read as UTF-8, any invalid
/// sequence replaced. A connection cut by a reset or in the middle of a chunk ends the body like
/// an orderly close: the stream then says whether its message was complete. Any other read error
/// fails the Turn with its reason.
pub fn read_events(
    mut body: Box<dyn BufRead>,
    mut apply: impl FnMut(&str) -> Result<bool, TurnError>,
) -> Result<(), TurnError> {
    let mut data = String::new();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let read = match body.read_until(b'\n', &mut bytes) {
            Ok(read) => read,
            Err(error) if is_cut(&error) => 0,
            Err(error) => {
                return Err(TurnError::Failed(format!(
                    "the reply stream broke off: {error}"
                )))
            }
        };
        let line = String::from_utf8_lossy(&bytes);
        let text = line.trim_end_matches(['\r', '\n']);
        if read == 0 || text.is_empty() {
            if !data.is_empty() && apply(&data)? {
                return Ok(());
            }
            data.clear();
            if read == 0 {
                return Ok(());
            }
        } else if let Some(value) = text.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(value.strip_prefix(' ').unwrap_or(value));
        }
        // `event:` names repeat the data's `type`; comments and other fields are ignored.
    }
}

/// Whether a read error means the connection was cut: reset or aborted by the peer, or closed in
/// the middle of a chunk.
fn is_cut(error: &io::Error) -> bool {
    use io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    matches!(
        error.kind(),
        ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof
    )
}
