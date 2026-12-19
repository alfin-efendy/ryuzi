//! The frame timing log (`RYUZI_FRAME_TIMING_LOG`, R66): one JSON line for each frame the shell
//! draws, appended to the file the variable names, with the members the comparator writes
//! (fixtures/terminal/screen-diagnostics-120x40.json). Every N-th line, N being
//! `RYUZI_FRAME_TIMING_SAMPLE_EVERY` (every line when it is unset), also carries the process's
//! memory and CPU time. A log that cannot be opened or written is dropped silently.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use super::process::{self, Usage};

/// How long one frame took, in total and in its phases.
#[derive(Default)]
pub struct Phases {
    pub total: Duration,
    /// Building the frame and rendering it into cells.
    pub renderer: Duration,
    /// Writing the changed cells to the console.
    pub write: Duration,
}

struct Log {
    file: File,
    every: u64,
    written: u64,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Starts logging frames to `path`, opened for appending. `every` is the sample variable's
/// value: a whole number above zero samples every `every`-th line, anything else every line.
pub fn start(path: &Path, every: Option<&str>) {
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(path) {
        *lock() = Some(Log {
            file,
            every: sampling(every),
            written: 0,
        });
    }
}

fn sampling(every: Option<&str>) -> u64 {
    every
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|every| *every > 0)
        .unwrap_or(1)
}

/// Appends the line of one drawn frame, when the log was started.
pub fn record(phases: &Phases) {
    let mut log = lock();
    let Some(open) = log.as_mut() else {
        return;
    };
    let sampled = (open.written % open.every == 0).then(process::usage);
    open.written += 1;
    let text = line(phases, process::now_ms(), sampled);
    if open.file.write_all(text.as_bytes()).is_err() {
        *log = None;
    }
}

fn lock() -> std::sync::MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// One line: the comparator's members in its order. The phases its renderer has and the shell's
/// has not (the diff, the optimizer and the layout engine's) and its counters are 0.
fn line(phases: &Phases, at: u64, sampled: Option<Usage>) -> String {
    let ms = |phase: Duration| phase.as_secs_f64() * 1000.0;
    let mut text = format!(
        r#"{{"total":{},"at":{at},"renderer":{},"diff":0,"optimize":0,"patches":0,"write":{},"yoga":0,"commit":0,"yogaVisited":0,"yogaMeasured":0,"yogaCacheHits":0,"yogaLive":0"#,
        ms(phases.total),
        ms(phases.renderer),
        ms(phases.write),
    );
    if let Some(usage) = sampled {
        text.push_str(&format!(
            r#","rss":{},"cpu":{{"user":{},"system":{}}}"#,
            usage.rss, usage.user_us, usage.system_us
        ));
    }
    text.push_str("}\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMBERS: &str = r#""diff":0,"optimize":0,"patches":0"#;

    fn phases() -> Phases {
        Phases {
            total: Duration::from_micros(2500),
            renderer: Duration::from_micros(1250),
            write: Duration::from_micros(500),
        }
    }

    #[test]
    fn a_line_holds_the_members_in_the_comparators_order() {
        assert_eq!(
            line(&phases(), 1_797_714_992_565, None),
            format!(
                r#"{{"total":2.5,"at":1797714992565,"renderer":1.25,{MEMBERS},"write":0.5,"yoga":0,"commit":0,"yogaVisited":0,"yogaMeasured":0,"yogaCacheHits":0,"yogaLive":0}}"#
            ) + "\n"
        );
    }

    #[test]
    fn a_sampled_line_ends_with_memory_and_cpu_time() {
        let usage = Usage {
            rss: 255_115_264,
            user_us: 562_000,
            system_us: 31_000,
        };
        let text = line(&phases(), 1, Some(usage));
        assert!(
            text.ends_with(
                r#""yogaLive":0,"rss":255115264,"cpu":{"user":562000,"system":31000}}
"#
            ),
            "{text}"
        );
    }

    #[test]
    fn a_whole_number_above_zero_sets_the_sampling() {
        for (every, expected) in [
            (None, 1),
            (Some("1"), 1),
            (Some("3"), 3),
            (Some("0"), 1),
            (Some("x"), 1),
        ] {
            assert_eq!(sampling(every), expected, "{every:?}");
        }
    }
}
