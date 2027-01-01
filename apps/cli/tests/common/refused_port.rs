use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

/// A loopback port that refuses every connection while the returned pair lives: the server end of
/// a connection the test holds, with its listener closed. The system hands a port in use to no
/// other socket that binds port 0, as the mocks of the same run do. A port taken and closed again
/// is free for them: one was handed out again within some 13,000 binds. The client end is no
/// substitute: on Linux, a connection to its port can take that same port as its source, and then
/// connects to itself.
pub fn held() -> (u16, TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    drop(listener);
    let port = server.local_addr().unwrap().port();
    wait(port);
    (port, client, server)
}

/// Waits until `port` refuses connections, once its listener is closed. A program that another
/// test starts at this moment holds the listener too, until it runs.
///
/// A listener that stays open queues each of these connections, and Windows refuses them once 128
/// are waiting. So this looks at most a hundred times.
pub fn wait(port: u16) {
    let end = Instant::now() + Duration::from_secs(10);
    while !refused(port) {
        assert!(Instant::now() < end, "port {port} refuses no connection");
        thread::sleep(Duration::from_millis(100));
    }
}

/// Whether a connection to `port` on loopback is refused.
pub fn refused(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port))
        .is_err_and(|error| error.kind() == ErrorKind::ConnectionRefused)
}
