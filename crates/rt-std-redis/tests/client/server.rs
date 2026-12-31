//! A server that answers each command with what a function says.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// What a connection that the client closed leaves among the commands.
const END: &str = "(the end)";

/// A server and the commands that came to it. An answer of only a space is not sent.
pub struct Server {
    pub port: u16,
    came: Receiver<String>,
}

impl Server {
    /// The next commands, without the ends of the connections.
    pub fn lines(&self, count: usize) -> Vec<String> {
        std::iter::repeat_with(|| self.next()).filter(|line| line != END).take(count).collect()
    }

    /// Waits for the end of a connection, which has to come before any other command.
    pub fn ends(&self) {
        assert_eq!(self.next(), END);
    }

    fn next(&self) -> String {
        self.came.recv_timeout(Duration::from_secs(5)).expect("a command")
    }
}

fn number(stream: &mut BufReader<TcpStream>) -> Option<usize> {
    let mut line = String::new();
    stream.read_line(&mut line).ok()?;
    line.trim_end().get(1..)?.parse().ok()
}

/// Reads a command as its words.
fn command(stream: &mut BufReader<TcpStream>) -> Option<String> {
    let count = number(stream)?;
    let mut words = Vec::with_capacity(count);
    for _ in 0..count {
        let length = number(stream)?;
        let mut word = vec![0; length + 2];
        stream.read_exact(&mut word).ok()?;
        words.push(String::from_utf8(word[..length].to_vec()).ok()?);
    }
    Some(words.join(" "))
}

/// Answers until the connection ends. An empty answer closes it.
fn talk(stream: TcpStream, port: u16, answer: &impl Fn(&str) -> String, says: &Sender<String>) {
    let mut stream = BufReader::new(stream);
    while let Some(line) = command(&mut stream) {
        let reply = answer(&line).replace("PORT", &port.to_string());
        let reply = if reply == " " {
            ""
        } else if reply.is_empty() {
            return drop(says.send(line));
        } else {
            &reply
        };
        if says.send(line).is_err() || stream.get_mut().write_all(reply.as_bytes()).is_err() {
            return;
        }
    }
    // Nobody may hear it any more.
    drop(says.send(END.to_owned()));
}

/// Starts a server. `PORT` in an answer is its own port.
pub fn serve(answer: impl Fn(&str) -> String + Send + Clone + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, came) = channel();
    std::thread::spawn(move || {
        while let Ok((stream, _)) = listener.accept() {
            let (answer, says) = (answer.clone(), says.clone());
            std::thread::spawn(move || talk(stream, port, &answer, &says));
        }
    });
    Server { port, came }
}
