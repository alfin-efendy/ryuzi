//! The runner's compile-only entry (ADR 0088 as amended on 2026-12-21): a body compiled the two
//! ways a run compiles it, in a runtime and a context of its own, with none of it run. Compiling a
//! function expression makes a function object and calls nothing, so a body that throws, loops or
//! calls the host does none of it here.

use std::panic;
use std::thread;

use rquickjs::context::EvalOptions;
use rquickjs::{Context, Ctx, Runtime, Value};

use super::{thrown, Intrinsics, FILE};
use crate::application::workflow::{Bounds, Diagnostic, Outcome};

/// The two functions a run compiles a body in (`Run::prepare`): the text before and after the
/// body, and how many lines come before it.
const WRAPPERS: [(&str, &str, usize); 2] = [
    (
        "(function () { async function _check() {'use strict';\n",
        "\n} })",
        1,
    ),
    ("(async () => {'use strict';\n\n", "\n})", 2),
];

/// Compiles `body` on a thread whose stack is twice the stack bound, as a run does.
pub(super) fn compile_only(bounds: Bounds, body: &str) -> Result<(), Diagnostic> {
    thread::scope(|scope| {
        let checking = thread::Builder::new()
            .name("workflow check".into())
            .stack_size(2 * bounds.stack)
            .spawn_scoped(scope, || compile(bounds, body));
        match checking {
            Ok(checking) => checking
                .join()
                .unwrap_or_else(|panic| panic::resume_unwind(panic)),
            Err(error) => Err(Diagnostic {
                message: format!("the script could not be compiled: {error}"),
                at: None,
            }),
        }
    })
}

fn compile(bounds: Bounds, body: &str) -> Result<(), Diagnostic> {
    let unavailable = |error: rquickjs::Error| Diagnostic {
        message: format!("the script could not be compiled: {error}"),
        at: None,
    };
    let runtime = Runtime::new().map_err(unavailable)?;
    runtime.set_memory_limit(bounds.memory);
    runtime.set_max_stack_size(bounds.stack);
    let context = Context::custom::<Intrinsics>(&runtime).map_err(unavailable)?;
    let checked = context.with(|ctx| {
        for (before, after, lines) in WRAPPERS {
            let mut options = EvalOptions::default();
            options.filename = Some(FILE.into());
            if let Err(error) =
                ctx.eval_with_options::<Value, _>(format!("{before}{body}{after}"), options)
            {
                return Err(diagnostic(&ctx, error, body, lines));
            }
        }
        Ok(())
    });
    // The context goes before the runtime it belongs to.
    drop(context);
    drop(runtime);
    checked
}

/// The engine's error and the byte of the body its location points at.
fn diagnostic(ctx: &Ctx<'_>, error: rquickjs::Error, body: &str, lines: usize) -> Diagnostic {
    if !matches!(error, rquickjs::Error::Exception) {
        return Diagnostic {
            message: error.to_string(),
            at: None,
        };
    }
    let Outcome::Threw { error, stack } = thrown(ctx, ctx.catch()) else {
        unreachable!("a thrown value is an error outcome");
    };
    let at = stack
        .as_deref()
        .and_then(location)
        .map(|(line, column)| offset(body, line.saturating_sub(lines), column));
    Diagnostic { message: error, at }
}

/// The line and the column, from 1, that the stack names in the compiled file.
fn location(stack: &str) -> Option<(usize, usize)> {
    let named = format!("{FILE}:");
    let rest = &stack[stack.find(&named)? + named.len()..];
    let mut numbers = rest.split(|c: char| !c.is_ascii_digit());
    let line = numbers.next()?.parse().ok()?;
    let column = numbers.next()?.parse().ok()?;
    Some((line, column))
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// The byte offset of `line` (from 1; 0 is before the body) and of byte `column` (from 1) in
/// `body`, kept within that line; past the last line it is the body's end.
fn offset(body: &str, line: usize, column: usize) -> usize {
    if line == 0 {
        return 0;
    }
    let mut start = 0;
    let mut current = 1;
    let mut chars = body.char_indices().peekable();
    while current < line {
        let Some((i, c)) = chars.next() else {
            return body.len();
        };
        if is_line_end(c) {
            start = i + c.len_utf8();
            if c == '\r' && chars.next_if(|(_, next)| *next == '\n').is_some() {
                start += 1;
            }
            current += 1;
        }
    }
    let end = body[start..]
        .find(is_line_end)
        .map_or(body.len(), |end| start + end);
    let mut at = (start + column.saturating_sub(1)).min(end);
    while !body.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests;
