//! A server that answers each operation of a client with what a function says.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// A server and the operations that came to it, each one with its content after a space.
pub struct Server {
    pub port: u16,
    came: Receiver<String>,
}

impl Server {
    /// The next operation that is not the login, a `PING` nor a `PONG`.
    pub fn next(&self) -> String {
        loop {
            let line = self.came.recv_timeout(Duration::from_secs(5)).expect("an operation");
            if !line.starts_with("CONNECT") && !line.starts_with("PING") && !line.starts_with("PONG") {
                return line;
            }
        }
    }
}

/// Reads an operation, with the content of a message.
fn operation(stream: &mut BufReader<TcpStream>) -> Option<String> {
    let mut line = String::new();
    if stream.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let line = line.trim_end().to_owned();
    if !line.starts_with("PUB") && !line.starts_with("HPUB") {
        return Some(line);
    }
    let length: usize = line.rsplit(' ').next()?.parse().ok()?;
    let mut content = vec![0; length + 2];
    stream.read_exact(&mut content).ok()?;
    Some(format!("{line} {}", String::from_utf8_lossy(&content[..length])))
}

/// Answers until the connection ends. An answer of `None` closes it.
fn talk(stream: TcpStream, answer: &impl Fn(&str) -> Option<String>, says: &Sender<String>) -> Option<()> {
    let mut stream = BufReader::new(stream);
    stream.get_mut().write_all(b"INFO {\"max_payload\":1024,\"headers\":true}\r\n").ok()?;
    while let Some(line) = operation(&mut stream) {
        let reply = if line == "PING" { Some("PONG\r\n".to_owned()) } else { answer(&line) };
        says.send(line).ok()?;
        stream.get_mut().write_all(reply?.as_bytes()).ok()?;
    }
    Some(())
}

/// Starts a server.
pub fn serve(answer: impl Fn(&str) -> Option<String> + Send + Clone + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, came) = channel();
    std::thread::spawn(move || {
        while let Ok((stream, _)) = listener.accept() {
            let (answer, says) = (answer.clone(), says.clone());
            std::thread::spawn(move || talk(stream, &answer, &says));
        }
    });
    Server { port, came }
}
