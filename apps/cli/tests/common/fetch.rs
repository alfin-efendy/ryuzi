//! Controlled HTTPS receiver and certificate for the WebFetch checks.

use std::net::TcpStream;
use std::time::Duration;

pub type FetchStream = rustls::StreamOwned<rustls::ServerConnection, TcpStream>;

pub struct FetchReceiver {
    listener: std::net::TcpListener,
    config: std::sync::Arc<rustls::ServerConfig>,
    pub cert: Vec<u8>,
}

impl FetchReceiver {
    pub fn new() -> Self {
        let rcgen::CertifiedKey { cert, signing_key } =
            rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(signing_key.serialize_der());
        #[expect(
            deprecated,
            reason = "rustls deprecates its ring provider for the lack of post-quantum key exchange, which this loopback receiver does not need"
        )]
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.der().clone()], key.into())
            .unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        Self {
            listener,
            config: config.into(),
            cert: cert.pem().into_bytes(),
        }
    }

    pub fn url(&self, scheme: &str, path: &str) -> String {
        format!("{scheme}://{}{path}", self.listener.local_addr().unwrap())
    }

    pub fn assert_idle(&self) {
        self.listener.set_nonblocking(true).unwrap();
        assert_eq!(
            self.listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    pub fn receive(
        self,
        respond: impl Fn(&str, &mut FetchStream) + Send + 'static,
        count: usize,
    ) -> std::thread::JoinHandle<Vec<String>> {
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, ErrorKind, Write};
            self.listener.set_nonblocking(true).unwrap();
            // The clock starts before the process under test does. With many replays of the file
            // running at once a wait of 15 seconds twice ended with no connection, in a test that
            // takes under 3 seconds alone; a late process is the suspected cause, not a shown one.
            let end = std::time::Instant::now() + Duration::from_secs(60);
            let mut requests = Vec::new();
            while requests.len() < count {
                let socket = match self.listener.accept() {
                    Ok((socket, _)) => socket,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        assert!(std::time::Instant::now() < end, "received {requests:?}");
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Err(error) => panic!("could not accept fixture connection: {error}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let tls = rustls::ServerConnection::new(self.config.clone()).unwrap();
                let mut stream = BufReader::new(rustls::StreamOwned::new(tls, socket));
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    assert_ne!(stream.read_line(&mut line).unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    request.push_str(&line);
                }
                respond(&request, stream.get_mut());
                let _ = stream.get_mut().flush();
                requests.push(request);
            }
            self.assert_idle();
            requests
        })
    }
}
