//! A client of HTTP/1.1 that sends the bytes it is given.

use std::io::{BufRead as _, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);

/// The answer that leaves HTTP for another protocol: nothing comes after it.
const SWITCHING: u16 = 101;

/// Whether another answer comes after one with this status.
fn is_informational(status: u16) -> bool {
    (100..200).contains(&status) && status != SWITCHING
}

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

    /// Reads the next answer, whose body has a `content-length` or comes in chunks. The informational ones before it, such
    /// as the 103 that a page may have, are left out, as any client does with those that it does not ask for.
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
        let mut answer = self.head();
        while is_informational(answer.status) {
            answer = self.head();
        }
        let body = if answer.header("transfer-encoding") == Some("chunked") {
            self.chunks()
        } else {
            self.bytes(answer.header("content-length").map_or(0, |length| length.parse().expect("a length")))
        };
        (answer, body)
    }

    /// Sends a `GET` of `path` and reads what comes first, which may be an informational answer: it has no body.
    ///
    /// # Panics
    ///
    /// When the bytes are not such an answer.
    pub fn first_head(&mut self, path: &str) -> Answer {
        self.ask(path);
        self.head()
    }

    fn head(&mut self) -> Answer {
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
        Answer { status, headers, body: String::new() }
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

    fn ask(&mut self, path: &str) {
        self.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes());
    }

    /// Sends a `GET` of `path` and reads its answer.
    pub fn get(&mut self, path: &str) -> Answer {
        self.ask(path);
        self.answer()
    }

    /// Does the same as [`Self::get`] for a body that is no text.
    pub fn get_bytes(&mut self, path: &str) -> (Answer, Vec<u8>) {
        self.ask(path);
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

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Read, Write};

    use super::Client;

    const PAGE: &str = "HTTP/1.1 200 OK\r\ncontent-length: 4\r\n\r\npage";
    const EARLY: &str = "HTTP/1.1 103 Early Hints\r\nlink: </a.css>; rel=preload\r\n\r\n";

    /// A server that has answered already.
    struct Answered(Cursor<Vec<u8>>);

    impl Read for Answered {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            self.0.read(into)
        }
    }

    impl Write for Answered {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn client(answers: &[&str]) -> Client<Answered> {
        Client::over(Answered(Cursor::new(answers.concat().into_bytes())))
    }

    #[test]
    fn the_answer_comes_after_the_informational_ones() {
        let mut client = client(&["HTTP/1.1 100 Continue\r\n\r\n", EARLY, PAGE, PAGE]);
        for _ in 0..2 {
            let page = client.get("/");
            assert_eq!((page.status, page.body.as_str(), page.header("link")), (200, "page", None));
        }
    }

    #[test]
    fn the_first_head_may_be_an_informational_one() {
        let mut client = client(&[EARLY, PAGE]);
        let early = client.first_head("/");
        assert_eq!((early.status, early.header("link")), (103, Some("</a.css>; rel=preload")));
        assert_eq!(client.answer().body, "page");
    }

    #[test]
    fn nothing_comes_after_the_answer_that_leaves_http() {
        assert_eq!(client(&["HTTP/1.1 101 Switching Protocols\r\n\r\n"]).get("/").status, 101);
    }
}
