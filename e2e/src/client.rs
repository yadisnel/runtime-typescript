//! A client of HTTP/1.1 that sends the bytes it is given.

use std::io::{BufRead as _, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);

/// A connection.
#[derive(Debug)]
pub struct Client<S = TcpStream> {
    stream: BufReader<S>,
}

/// An answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The status.
    pub status: u16,
    /// The headers, with their names in lower case.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: String,
}

impl Answer {
    /// The value of the header `name`, written in lower case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(own, _)| own == name).map(|(_, value)| value.as_str())
    }
}

impl Client {
    /// Connects.
    ///
    /// # Panics
    ///
    /// When the server does not take the connection.
    #[must_use]
    pub fn connect(address: SocketAddr) -> Self {
        let stream = TcpStream::connect(address).expect("the server takes the connection");
        stream.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
        Self::over(stream)
    }
}

impl<S: Read + Write> Client<S> {
    /// The client over a connection that is open.
    #[must_use]
    pub fn over(stream: S) -> Self {
        Self { stream: BufReader::new(stream) }
    }

    /// Sends `bytes`.
    ///
    /// # Panics
    ///
    /// When the connection is closed.
    pub fn send(&mut self, bytes: &[u8]) {
        self.stream.get_mut().write_all(bytes).expect("the server reads");
    }

    /// Reads the next answer, whose body has a `content-length` or comes in chunks.
    ///
    /// # Panics
    ///
    /// When the bytes are not such an answer.
    pub fn answer(&mut self) -> Answer {
        let (answer, body) = self.answer_of_bytes();
        Answer { body: String::from_utf8(body).expect("a text"), ..answer }
    }

    /// Reads the next answer as [`Self::answer`] does, whose body is no text: it comes apart.
    ///
    /// # Panics
    ///
    /// When the bytes are not such an answer.
    pub fn answer_of_bytes(&mut self) -> (Answer, Vec<u8>) {
        let line = self.line();
        let after = ["HTTP/1.1 ", "HTTP/1.0 "].iter().find_map(|version| line.strip_prefix(version));
        let status = after.and_then(|rest| rest.get(..3)).and_then(|code| code.parse().ok());
        let status = status.unwrap_or_else(|| panic!("no status in {line:?}"));
        let mut headers = Vec::new();
        loop {
            let line = self.line();
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':').unwrap_or_else(|| panic!("no header in {line:?}"));
            headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
        }
        let answer = Answer { status, headers, body: String::new() };
        let body = if answer.header("transfer-encoding") == Some("chunked") {
            self.chunks()
        } else {
            self.bytes(answer.header("content-length").map_or(0, |length| length.parse().expect("a length")))
        };
        (answer, body)
    }

    fn bytes(&mut self, length: usize) -> Vec<u8> {
        let mut body = vec![0; length];
        self.stream.read_exact(&mut body).expect("the whole body");
        body
    }

    /// The chunks of a body up to the last one, which is empty.
    fn chunks(&mut self) -> Vec<u8> {
        let mut body = Vec::new();
        loop {
            let line = self.line();
            let length = usize::from_str_radix(&line, 16).unwrap_or_else(|_| panic!("no length in {line:?}"));
            body.extend(self.bytes(length));
            assert_eq!(self.line(), "", "a chunk ends with its line");
            if length == 0 {
                return body;
            }
        }
    }

    /// Sends a `GET` of `path` and reads its answer.
    pub fn get(&mut self, path: &str) -> Answer {
        self.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes());
        self.answer()
    }

    /// Does the same as [`Self::get`] for a body that is no text.
    pub fn get_bytes(&mut self, path: &str) -> (Answer, Vec<u8>) {
        self.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes());
        self.answer_of_bytes()
    }

    /// Whether the server closed the connection.
    pub fn is_closed(&mut self) -> bool {
        matches!(self.stream.read(&mut [0]), Ok(0))
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.stream.read_line(&mut line).expect("a line of the answer");
        line.trim_end().to_owned()
    }
}
