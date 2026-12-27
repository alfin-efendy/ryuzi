//! The named pipes of the background service (ADR 0089): one request line and one answer line
//! per connection, each read before a deadline, on pipes no remote client may open.

use std::ffi::{c_void, OsStr};
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x0000_0008;
const PIPE_UNLIMITED_INSTANCES: u32 = 255;
const BUFFER: u32 = 64 * 1024;
pub(super) const ERROR_PIPE_BUSY: i32 = 231;
const ERROR_PIPE_CONNECTED: i32 = 535;
const ERROR_NO_DATA: i32 = 232;
const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
/// The longest line either end reads. The longest one sent holds the task list of a shell that
/// hands its Session over.
const LONGEST: usize = 8 << 20;

#[link(name = "kernel32")]
extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        instances: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        attributes: *const windows_sys::Win32::Security::SECURITY_ATTRIBUTES,
    ) -> *mut c_void;
    fn ConnectNamedPipe(pipe: *mut c_void, overlapped: *mut c_void) -> i32;
    fn PeekNamedPipe(
        pipe: *mut c_void,
        buffer: *mut c_void,
        size: u32,
        read: *mut u32,
        available: *mut u32,
        left: *mut u32,
    ) -> i32;
    fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
}

fn wide(name: &str) -> Vec<u16> {
    OsStr::new(name).encode_wide().chain(Some(0)).collect()
}

/// An existing local pipe may have every instance occupied. A directory lookup must
/// neither wait for a free instance nor consume one of the peer's connections.
pub(super) fn present(name: &str) -> bool {
    const ERROR_SEM_TIMEOUT: i32 = 121;
    // SAFETY: the local pipe name ends with NUL and stays live through the call.
    let free = unsafe { WaitNamedPipeW(wide(name).as_ptr(), 1) };
    free != 0 || io::Error::last_os_error().raw_os_error() == Some(ERROR_SEM_TIMEOUT)
}

/// The server end of a pipe name, with one instance always waiting for the next client.
pub struct Listener {
    name: Vec<u16>,
    waiting: OwnedHandle,
}

impl Listener {
    /// Creates the first instance of `name`, which fails when another process owns the name.
    pub fn bind(name: &str) -> io::Result<Listener> {
        let name = wide(name);
        let waiting = instance(&name, FILE_FLAG_FIRST_PIPE_INSTANCE)?;
        Ok(Listener { name, waiting })
    }

    /// The next client's connection. Another instance waits before this one is handed out, so a
    /// client finds the pipe busy at worst, never missing.
    pub fn accept(&mut self) -> io::Result<Connection> {
        self.next(false)
    }

    /// [`Listener::accept`], also for a client that wrote and closed its end before its
    /// instance was reached: what it wrote is still there to read.
    pub fn accept_written(&mut self) -> io::Result<Connection> {
        self.next(true)
    }

    fn next(&mut self, written: bool) -> io::Result<Connection> {
        loop {
            // SAFETY: the instance is open; without an OVERLAPPED the call waits for a client.
            let connected =
                unsafe { ConnectNamedPipe(self.waiting.as_raw_handle(), ptr::null_mut()) } != 0
                    || match io::Error::last_os_error().raw_os_error() {
                        Some(ERROR_PIPE_CONNECTED) => true,
                        Some(ERROR_NO_DATA) => written,
                        _ => false,
                    };
            let next = instance(&self.name, 0)?;
            let pipe = std::mem::replace(&mut self.waiting, next);
            // A client that left before it was connected leaves nothing to answer.
            if connected {
                return Ok(Connection(File::from(pipe)));
            }
        }
    }
}

fn instance(name: &[u16], flags: u32) -> io::Result<OwnedHandle> {
    create_instance(name, flags, PIPE_REJECT_REMOTE_CLIENTS)
}

fn create_instance(name: &[u16], flags: u32, mode: u32) -> io::Result<OwnedHandle> {
    // Windows does not expose the remote-client flag through GetNamedPipeHandleState.
    // Check the mode passed to Windows on every test instance, including replacements.
    #[cfg(test)]
    assert_ne!(mode & 0x0000_0008, 0, "the pipe must reject remote clients");
    super::private::pipe(|attributes| {
        // SAFETY: the name ends with NUL and the descriptor is valid through creation.
        let handle = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | flags,
                mode,
                PIPE_UNLIMITED_INSTANCES,
                BUFFER,
                BUFFER,
                0,
                attributes,
            )
        };
        if handle as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle is new and nothing else owns it.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    })
}

/// One end of a connected pipe.
pub struct Connection(File);

impl Connection {
    /// Open the launching Client before sending the acknowledgement, while the connection
    /// still identifies that process. A closed pipe alone does not imply the Client has exited.
    pub(super) fn client(&self) -> io::Result<OwnedHandle> {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        let pid = self.client_id()?;
        // SAFETY: request only permission to wait. The new handle is owned once on success.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    /// The id of the process at the client's end of this connection.
    pub(super) fn client_id(&self) -> io::Result<u32> {
        use windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId;
        let mut pid = 0;
        // SAFETY: the server end is connected and pid is writable.
        if unsafe { GetNamedPipeClientProcessId(self.0.as_raw_handle(), &mut pid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pid)
    }

    /// The id of the process that serves this connection.
    pub(super) fn server(&self) -> io::Result<u32> {
        use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
        let mut pid = 0;
        // SAFETY: the pipe is open and pid is writable.
        if unsafe { GetNamedPipeServerProcessId(self.0.as_raw_handle(), &mut pid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pid)
    }

    /// Check the Windows peer before sending the control key on this connection.
    pub(super) fn verify(&self, holder: &super::Holder) -> io::Result<()> {
        let pid = self.server()?;
        if pid != holder.pid || !holder.alive() {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "the service does not match daemon.lock",
            ));
        }
        Ok(())
    }

    /// Connects to the pipe `name`, waiting while all its instances are busy until `deadline`.
    /// A pipe nobody serves fails at once with the not-found error.
    pub fn connect(name: &str, deadline: Instant) -> io::Result<Connection> {
        Self::connect_while(name, || Instant::now() < deadline)
    }

    pub(super) fn connect_while(name: &str, waiting: impl Fn() -> bool) -> io::Result<Connection> {
        loop {
            let opened = OpenOptions::new()
                .read(true)
                .write(true)
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(name);
            match opened {
                Ok(file) => return Ok(Connection(file)),
                Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY) && waiting() => {
                    // SAFETY: the name ends with NUL.
                    unsafe { WaitNamedPipeW(wide(name).as_ptr(), 100) };
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// A peer can stop reading without closing. A nonblocking write larger than
    /// the pipe buffer can succeed with zero bytes even on an empty pipe. Offer
    /// at most one reader chunk at a time.
    pub(super) fn write_while(
        &mut self,
        mut bytes: &[u8],
        waiting: impl Fn() -> bool,
    ) -> io::Result<()> {
        use windows_sys::Win32::System::Pipes::{SetNamedPipeHandleState, PIPE_NOWAIT};
        // SAFETY: this is a connected client handle, owned exclusively for this send.
        let ok = unsafe {
            SetNamedPipeHandleState(
                self.0.as_raw_handle(),
                &PIPE_NOWAIT,
                ptr::null(),
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        while !bytes.is_empty() {
            if !waiting() {
                return Err(ErrorKind::TimedOut.into());
            }
            match self.0.write(&bytes[..bytes.len().min(4096)])? {
                0 => thread::sleep(Duration::from_millis(10)),
                n => bytes = &bytes[n..],
            }
        }
        Ok(())
    }

    /// Sends `message` as one line. One the other end would not read is refused as `FileTooLarge`,
    /// with nothing of it sent.
    pub fn send(&mut self, message: &Value) -> io::Result<()> {
        let line = format!("{message}\n");
        if line.len() > LONGEST + 1 {
            return Err(ErrorKind::FileTooLarge.into());
        }
        self.0.write_all(line.as_bytes())
    }

    /// The next line, read before `deadline`.
    pub fn receive(&mut self, deadline: Instant) -> io::Result<String> {
        read_line(&mut self.0, deadline)
    }

    /// Waits until the other end has read everything sent, which fails once it has closed.
    pub fn delivered(&mut self) -> io::Result<()> {
        self.0.sync_all()
    }

    /// The connection as a stream of bytes.
    pub fn into_file(self) -> File {
        self.0
    }
}

/// One line from the pipe `reader`, named or anonymous, before `deadline`: `TimedOut` when it
/// does not come in time, `UnexpectedEof` when the other end closes first. Bytes after the
/// line's end are dropped: each end sends one line.
pub fn read_line<R: Read + AsRawHandle>(reader: &mut R, deadline: Instant) -> io::Result<String> {
    let mut line = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let read = read_before(reader, &mut buffer, deadline)?;
        let end = buffer[..read].iter().position(|&byte| byte == b'\n');
        line.extend_from_slice(&buffer[..end.unwrap_or(read)]);
        if line.len() > LONGEST {
            return Err(ErrorKind::InvalidData.into());
        }
        if end.is_some() {
            return String::from_utf8(line).map_err(|_| ErrorKind::InvalidData.into());
        }
    }
}

/// A pipe with a single reader. Only issue synchronous reads for bytes already available.
pub(super) fn read_before<R: Read + AsRawHandle>(
    reader: &mut R,
    buffer: &mut [u8],
    deadline: Instant,
) -> io::Result<usize> {
    loop {
        let mut available = 0u32;
        // SAFETY: the handle is open, and only the count of bytes available is written.
        let peeked = unsafe {
            PeekNamedPipe(
                reader.as_raw_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                &mut available,
                ptr::null_mut(),
            )
        };
        if peeked == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        if available > 0 {
            let count = buffer.len().min(available as usize);
            let read = reader.read(&mut buffer[..count])?;
            if read == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            return Ok(read);
        }
        if Instant::now() >= deadline {
            return Err(ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::{history, process};

    fn name() -> String {
        format!(r"\\.\pipe\ryuzi-test-{}", history::new_session_id())
    }

    #[test]
    fn the_control_pipe_is_private_and_first_instance_only() {
        let name = name();
        let listener = Listener::bind(&name).unwrap();
        assert!(Listener::bind(&name).is_err());
        super::super::private::check_private(&listener.waiting);
    }

    #[test]
    fn both_inbox_instances_allow_only_the_current_local_user() {
        let name = name();
        let mut listener = Listener::bind(&name).unwrap();
        let _client = Connection::connect(&name, Instant::now() + Duration::from_secs(5)).unwrap();
        let first = listener.accept_written().unwrap();
        super::super::private::check_private(&first.0);
        super::super::private::check_private(&listener.waiting);
    }

    /// A sender writes and closes at once, on a busy computer before its connection is reached;
    /// its process is known all the same.
    #[test]
    fn a_client_that_has_left_is_still_known() {
        let name = name();
        let mut listener = Listener::bind(&name).unwrap();
        let client = Connection::connect(&name, Instant::now() + Duration::from_secs(5)).unwrap();
        client.into_file().write_all(b"x\n").unwrap();
        let left = listener.accept_written().unwrap();
        assert_eq!(left.client_id().unwrap(), std::process::id());
    }

    #[test]
    fn the_connected_server_must_be_the_live_lock_holder() {
        use super::super::Holder;
        let name = name();
        let mut listener = Listener::bind(&name).unwrap();
        let client = Connection::connect(&name, Instant::now() + Duration::from_secs(5)).unwrap();
        let _server = listener.accept().unwrap();
        let pid = std::process::id();
        let started = process::started(pid).unwrap();
        client.verify(&Holder { pid, started }).unwrap();
        assert!(client.verify(&Holder { pid: 0, started }).is_err());
        assert!(client
            .verify(&Holder {
                pid,
                started: started - 1
            })
            .is_err());
    }

    /// A line the other end would not read is not begun, so the connection still takes another.
    #[test]
    fn a_message_past_the_longest_line_is_not_sent() {
        let name = name();
        let mut listener = Listener::bind(&name).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut client = Connection::connect(&name, deadline).unwrap();
        let mut server = listener.accept().unwrap();
        // Its two quotes make it one byte too long.
        let long = Value::from("a".repeat(LONGEST - 1));
        let refused = client.send(&long).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::FileTooLarge);
        client.send(&Value::from("b")).unwrap();
        assert_eq!(server.receive(deadline).unwrap(), "\"b\"");
    }

    /// A line of exactly the longest length is read; one byte more is refused, wherever its end
    /// falls among the reads.
    #[test]
    fn a_line_one_byte_past_the_longest_is_refused() {
        for (length, accepted) in [(LONGEST, true), (LONGEST + 1, false)] {
            let name = name();
            let mut listener = Listener::bind(&name).unwrap();
            let client = Connection::connect(&name, Instant::now() + Duration::from_secs(5));
            let mut client = client.unwrap();
            let mut server = listener.accept().unwrap();
            let writer = thread::spawn(move || {
                let mut line = vec![b'a'; length];
                line.push(b'\n');
                // The write fails once the reader has refused the line and closed.
                let _ = client.0.write_all(&line);
            });
            let read =
                (server.receive(Instant::now() + Duration::from_secs(30))).map(|line| line.len());
            if accepted {
                assert_eq!(read.unwrap(), LONGEST);
            } else {
                assert_eq!(read.unwrap_err().kind(), ErrorKind::InvalidData);
            }
            drop(server);
            writer.join().unwrap();
        }
    }
}
