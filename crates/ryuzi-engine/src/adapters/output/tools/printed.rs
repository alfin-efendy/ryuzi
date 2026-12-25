//! What a running foreground command has printed: a bounded part of it in memory, and all of a
//! longer output in its task's file, so that no output fills the memory. The comparator sends
//! every command's output to such a file and reads a part of it back (chunk-apeq4vjx.js, `bde`);
//! Ryuzi opens one only for an output that no longer fits.

use std::io::{self, Write};
use std::mem;
use std::path::PathBuf;

use crate::application::tools::{Long, Task};

/// The most that is held from the start of an output, in bytes. A result keeps up to 30,000
/// UTF-16 code units ([`bash::OUTPUT_LIMIT`]), at most 90,000 bytes of UTF-8, so what is held
/// always reaches past what a result, a record or a hook's input can show.
///
/// [`bash::OUTPUT_LIMIT`]: crate::application::tools::bash::OUTPUT_LIMIT
pub(super) const START: usize = 96 * 1024;
/// How much of an output's end is held, in bytes: what the comparator searches for the changes a
/// command made to a Git repository after the start of a long output (chunk-19h2agpx.js, `ies`),
/// and more than the 2,000 characters the result of a moved command shows.
pub(super) const END: usize = 8 * 1024;

/// Where a command's whole output goes.
pub(super) type Out = Box<dyn Write + Send>;

#[derive(Default)]
pub(super) struct Printed {
    start: Vec<u8>,
    end: Vec<u8>,
    bytes: usize,
    whole: Whole,
}

/// Where everything printed so far is.
#[derive(Default)]
enum Whole {
    /// In [`Printed::start`].
    #[default]
    Held,
    /// In the file of the task the command becomes if it is moved to the background.
    File(Task, Out),
    /// Nowhere: the file could not be made or written.
    Lost,
}

impl Printed {
    /// How many bytes were printed.
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }

    /// Adds `chunk`. The first that no longer fits takes the whole output to the file `open`
    /// makes. Gives that file when it cannot be written, for the caller to discard: the command
    /// goes on, and only the bounded part of its output is kept.
    pub(super) fn push(
        &mut self,
        chunk: &[u8],
        open: impl FnOnce() -> Option<(Task, Out)>,
    ) -> Option<PathBuf> {
        let mut before: &[u8] = &[];
        if matches!(self.whole, Whole::Held) && self.bytes + chunk.len() > START {
            before = &self.start;
            self.whole = open().map_or(Whole::Lost, |(task, out)| Whole::File(task, out));
        }
        let broken = match &mut self.whole {
            Whole::File(task, out) => write_both(out, before, chunk)
                .is_err()
                .then(|| task.file.clone()),
            _ => None,
        };
        if broken.is_some() {
            self.whole = Whole::Lost;
        }
        let room = START - self.start.len();
        self.start.extend(&chunk[..chunk.len().min(room)]);
        self.end.extend(chunk);
        self.end.drain(..self.end.len().saturating_sub(END));
        self.bytes += chunk.len();
        broken
    }

    /// The task of a command that moves to the background, its file, made by `open` for an output
    /// that still fits, holding everything printed so far. When there is no such file the output
    /// stays as it was, and a file that could not be written is given for the caller to discard.
    pub(super) fn move_out(
        &mut self,
        open: impl FnOnce() -> Option<(Task, Out)>,
    ) -> Result<(Task, Out), Option<PathBuf>> {
        match mem::replace(&mut self.whole, Whole::Lost) {
            Whole::File(task, out) => Ok((task, out)),
            Whole::Lost => Err(None),
            Whole::Held => {
                self.whole = Whole::Held;
                let (task, mut out) = open().ok_or(None)?;
                match out.write_all(&self.start) {
                    Ok(()) => Ok((task, out)),
                    Err(_) => Err(Some(task.file)),
                }
            }
        }
    }

    /// What a command that was moved to the background had printed: all of it, or the end of an
    /// output that did not fit.
    pub(super) fn until_now(&self) -> String {
        text(if self.bytes > START {
            &self.end
        } else {
            &self.start
        })
    }

    /// The output of a command that ended, as [`ShellRun`] has it: its text, or the start of it
    /// and what tells of the rest. The file is closed.
    ///
    /// [`ShellRun`]: crate::application::tools::ShellRun
    pub(super) fn finish(self) -> (String, Option<Box<Long>>) {
        let long = (self.bytes > START).then(|| {
            Box::new(Long {
                file: match self.whole {
                    Whole::File(task, _) => Some(task.file),
                    _ => None,
                },
                bytes: self.bytes,
                end: text(&self.end),
            })
        });
        (text(&self.start), long)
    }

    /// How many bytes are held.
    #[cfg(test)]
    fn held(&self) -> usize {
        self.start.capacity() + self.end.capacity()
    }
}

fn write_both(out: &mut Out, before: &[u8], chunk: &[u8]) -> io::Result<()> {
    out.write_all(before)?;
    out.write_all(chunk)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use std::fs;
    use std::path::Path;

    /// The task `b1` and its new file in `folder`.
    fn open(folder: &Path) -> Option<(Task, Out)> {
        let file = folder.join("b1.output");
        let out = fs::File::create_new(&file).unwrap();
        let id = "b1".to_owned();
        Some((Task { id, file }, Box::new(out)))
    }

    /// 64 MB, a chunk at a time as a pipe gives them: no more than twice the two parts is ever
    /// held, a vector's room to grow included, and the file has all of it.
    #[test]
    fn far_more_than_the_bound_is_held_up_to_the_bound() {
        let folder = Scratch::new("printed-long");
        let mut printed = Printed::default();
        let mut most = 0;
        for n in 0..8192 {
            let chunk = [b'a' + (n % 26) as u8; 8192];
            assert_eq!(printed.push(&chunk, || open(&folder.0)), None);
            most = most.max(printed.held());
        }
        assert!(most <= 2 * (START + END), "{most} bytes held");
        assert_eq!(printed.bytes(), 64 * 1024 * 1024);
        let (start, long) = printed.finish();
        let long = long.unwrap();
        assert_eq!((start.len(), long.end.len()), (START, END));
        assert_eq!(long.bytes, 64 * 1024 * 1024);
        let whole = fs::read(long.file.unwrap()).unwrap();
        assert_eq!(whole.len(), long.bytes);
        let right = |(n, chunk): (usize, &[u8])| chunk.iter().all(|b| *b == b'a' + (n % 26) as u8);
        assert!(whole.chunks(8192).enumerate().all(right));
        assert!(whole.starts_with(start.as_bytes()) && whole.ends_with(long.end.as_bytes()));
    }

    /// An output of exactly the bound needs no file; one byte more takes all of it to one.
    #[test]
    fn an_output_goes_to_a_file_only_past_the_bound() {
        let folder = Scratch::new("printed-bound");
        let mut printed = Printed::default();
        let fits = "x".repeat(START);
        assert_eq!(printed.push(fits.as_bytes(), || panic!("a file")), None);
        assert_eq!(printed.until_now(), fits);
        assert_eq!(printed.push(b"y", || open(&folder.0)), None);
        assert_eq!(printed.until_now(), "x".repeat(END - 1) + "y");
        let (start, long) = printed.finish();
        assert_eq!(start, fits);
        let long = long.unwrap();
        assert_eq!(long.bytes, START + 1);
        assert_eq!(fs::read_to_string(long.file.unwrap()).unwrap(), fits + "y");

        let mut printed = Printed::default();
        printed.push(b"short", || panic!("a file"));
        assert_eq!(printed.finish(), ("short".to_owned(), None));
    }

    /// Without a file the command's output is still bounded, and it can no longer be moved: no
    /// file would hold what it printed.
    #[test]
    fn an_output_no_file_takes_keeps_its_bounded_part() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("disk full"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let full = || {
            let id = "b1".to_owned();
            let file = PathBuf::from("b1.output");
            Some((Task { id, file }, Box::new(Full) as Out))
        };
        let chunk = [b'x'; START];
        for made in [true, false] {
            let mut printed = Printed::default();
            printed.push(&chunk, || panic!("a file"));
            let broken = printed.push(&chunk, || if made { full() } else { None });
            assert_eq!(broken, made.then(|| PathBuf::from("b1.output")));
            assert_eq!(printed.push(&chunk, || panic!("a second file")), None);
            assert!(matches!(
                printed.move_out(|| panic!("a second file")),
                Err(None)
            ));
            let (start, long) = printed.finish();
            let long = long.unwrap();
            assert_eq!(
                (start.len(), long.file, long.bytes),
                (START, None, 3 * START)
            );
        }
        // A move that fails while the output still fits leaves it for the next one.
        let folder = Scratch::new("printed-moved");
        let mut printed = Printed::default();
        printed.push(b"short", || panic!("a file"));
        let broken = printed.move_out(full).err().unwrap();
        assert_eq!(broken, Some(PathBuf::from("b1.output")));
        let (task, out) = printed.move_out(|| open(&folder.0)).ok().unwrap();
        drop(out);
        assert_eq!(fs::read(task.file).unwrap(), b"short");
    }
}
