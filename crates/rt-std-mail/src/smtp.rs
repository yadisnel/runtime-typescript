//! The client of SMTP (RFC 5321) with STARTTLS, authentication and pipelining, without sockets.

use std::collections::VecDeque;
use std::fmt;

use rt_std_encoding::base64;

use crate::address::is_domain;

/// The longest line and the longest reply of a server. RFC 5321 has lines of 512 bytes, and servers write longer ones.
const LONGEST_LINE: usize = 4096;
const LONGEST_REPLY: usize = 64 * 1024;

/// How the connection is protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    /// With TLS from its first byte.
    Tls,
    /// With TLS after the first words, which the server has to offer.
    StartTls,
    /// Without TLS.
    None,
}

/// Who the client is for the server.
#[derive(Clone, PartialEq, Eq)]
pub enum Login {
    /// A user and a password, with `PLAIN` or `LOGIN`.
    Password(String, String),
    /// A user and a token of OAuth 2, with `XOAUTH2`.
    Token(String, String),
}

/// The answer of a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// Its three digits.
    pub code: u16,
    /// Its lines, joined with spaces.
    pub text: String,
}

impl Reply {
    /// Whether the same message can go later.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        self.code / 100 == 4
    }

    fn is_good(&self) -> bool {
        self.code / 100 == 2
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code, self.text)
    }
}

/// Why the connection is of no use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server does not offer TLS, and the client needs it (`ERR_SMTP_TLS_REQUIRED`).
    TlsRequired,
    /// The server has no way to log in that the client knows.
    NoLogin,
    /// The server refused the client, with its answer.
    Refused(Reply),
    /// Bytes that are not of SMTP, or that came before their time.
    Malformed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::TlsRequired => f.write_str("the mail server does not offer TLS, and `secure` is not \"none\""),
            Error::NoLogin => f.write_str("the mail server has no PLAIN, LOGIN or XOAUTH2 that fits the options"),
            Error::Refused(reply) => write!(f, "the mail server refused the connection: {reply}"),
            Error::Malformed => f.write_str("the mail server sent bytes that are not of SMTP"),
        }
    }
}

impl std::error::Error for Error {}

/// What happened to a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The addresses that get it.
    pub accepted: Vec<String>,
    /// Those that the server refused, with its answers.
    pub rejected: Vec<(String, Reply)>,
    /// The answer that refused the whole message.
    pub refused: Option<Reply>,
}

/// What the core does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Write the output, start TLS and call [`Session::secured`].
    StartTls,
    /// The connection takes a message.
    Ready,
    /// The message ended, and the connection takes another one.
    Done(Outcome),
}

/// The step whose answer comes next.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Greeting,
    Hello,
    OldHello,
    StartTls,
    /// The content of `LOGIN`: what is sent after each question.
    Login(VecDeque<String>),
    From,
    To(usize),
    Data,
    Content,
    Reset,
}

/// What the server can do.
#[derive(Clone, Debug, Default)]
struct Abilities {
    has_tls: bool,
    has_pipelining: bool,
    has_size: bool,
    logins: Vec<String>,
}

/// A message on its way.
#[derive(Debug)]
struct Sending {
    recipients: Vec<String>,
    content: String,
    /// The commands that wait for the answer of the one before, without pipelining.
    commands: VecDeque<(String, Step)>,
    outcome: Outcome,
}

/// A connection to a server.
pub struct Session {
    security: Security,
    name: String,
    login: Option<Login>,
    is_secure: bool,
    is_ready: bool,
    abilities: Abilities,
    output: Vec<u8>,
    buffer: Vec<u8>,
    /// The lines of the answer that has not ended.
    lines: Vec<String>,
    steps: VecDeque<Step>,
    sending: Option<Sending>,
}

fn encode(text: &str) -> String {
    base64::encode(text.as_bytes(), false, true).into_iter().map(char::from).collect()
}

impl Abilities {
    fn read(lines: &[String]) -> Self {
        let mut found = Self::default();
        for line in lines.iter().skip(1) {
            let line = line.to_ascii_uppercase();
            // Old servers write `AUTH=LOGIN`.
            let mut words = line.split([' ', '=']);
            match words.next().unwrap_or_default() {
                "STARTTLS" => found.has_tls = true,
                "PIPELINING" => found.has_pipelining = true,
                "SIZE" => found.has_size = true,
                "AUTH" => found.logins.extend(words.map(str::to_owned)),
                _ => {}
            }
        }
        found
    }

    fn has(&self, login: &str) -> bool {
        self.logins.iter().any(|known| known == login)
    }
}

impl Session {
    /// A new connection. `name` is that of this machine; one that is not a domain goes as `localhost`.
    #[must_use]
    pub fn new(security: Security, name: &str, login: Option<Login>) -> Self {
        Self {
            security,
            name: if is_domain(name) { name.to_owned() } else { "localhost".to_owned() },
            login,
            is_secure: security == Security::Tls,
            is_ready: false,
            abilities: Abilities::default(),
            output: Vec::new(),
            buffer: Vec::new(),
            lines: Vec::new(),
            steps: VecDeque::from([Step::Greeting]),
            sending: None,
        }
    }

    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// The bytes to write.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// Goes on after TLS started.
    pub fn secured(&mut self) {
        self.is_secure = true;
        self.hello();
    }

    fn command(&mut self, line: &str, step: Step) {
        self.output.extend_from_slice(line.as_bytes());
        self.output.extend_from_slice(b"\r\n");
        self.steps.push_back(step);
    }

    fn hello(&mut self) {
        self.command(&format!("EHLO {}", self.name), Step::Hello);
    }

    /// Sends a message, whose lines end with `\r\n`. The addresses are those of [`crate::mime::Built`].
    ///
    /// # Errors
    ///
    /// The message, when the connection does not take one now.
    pub fn send(&mut self, from: &str, recipients: Vec<String>, content: String) -> Result<(), String> {
        let is_line =
            |address: &str| !address.contains(|c: char| c.is_control() || c.is_whitespace() || "<>".contains(c));
        if !self.is_ready
            || recipients.is_empty()
            || !is_line(from)
            || !recipients.iter().all(|address| is_line(address))
        {
            return Err(content);
        }
        self.is_ready = false;
        let size = if self.abilities.has_size { format!(" SIZE={}", content.len()) } else { String::new() };
        let mut commands = VecDeque::from([(format!("MAIL FROM:<{from}>{size}"), Step::From)]);
        commands.extend(recipients.iter().enumerate().map(|(at, to)| (format!("RCPT TO:<{to}>"), Step::To(at))));
        commands.push_back(("DATA".to_owned(), Step::Data));
        let outcome = Outcome { accepted: Vec::new(), rejected: Vec::new(), refused: None };
        self.sending = Some(Sending { recipients, content, commands, outcome });
        self.go_on();
        Ok(())
    }

    /// Writes the next command, or all of them with pipelining (RFC 2920).
    fn go_on(&mut self) {
        while let Some((line, step)) = self.sending.as_mut().and_then(|sending| sending.commands.pop_front()) {
            self.command(&line, step);
            if !self.abilities.has_pipelining {
                return;
            }
        }
    }

    /// What to do next, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// Any of [`Error`]. The connection is closed then.
    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        while let Some(reply) = self.reply()? {
            // The server says that it closes the connection.
            let step = self.steps.pop_front().ok_or(Error::Malformed)?;
            if reply.code == 421 {
                return Err(Error::Refused(reply));
            }
            if let Some(event) = self.take(step, reply)? {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    /// Reads an answer: lines with the same code, all but the last one with a hyphen after it.
    fn reply(&mut self) -> Result<Option<Reply>, Error> {
        while let Some(end) = self.buffer.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line).trim_end().to_owned();
            let is_long =
                line.len() > LONGEST_LINE || self.lines.iter().map(String::len).sum::<usize>() > LONGEST_REPLY;
            let code =
                line.get(..3).filter(|code| code.bytes().all(|byte| byte.is_ascii_digit())).ok_or(Error::Malformed)?;
            let number: u16 = code.parse().map_err(|_| Error::Malformed)?;
            let is_same = self.lines.first().is_none_or(|first| first.starts_with(code));
            let mark = line.as_bytes().get(3).copied().unwrap_or(b' ');
            if is_long || !is_same || !(200..600).contains(&number) || !matches!(mark, b' ' | b'-') {
                return Err(Error::Malformed);
            }
            self.lines.push(line);
            if mark == b' ' {
                let lines: Vec<String> = std::mem::take(&mut self.lines);
                let lines: Vec<String> =
                    lines.iter().map(|line| line.get(4..).unwrap_or_default().to_owned()).collect();
                if self.steps.front() == Some(&Step::Hello) {
                    self.abilities = Abilities::read(&lines);
                }
                return Ok(Some(Reply { code: number, text: lines.join(" ") }));
            }
        }
        if self.buffer.len() > LONGEST_LINE { Err(Error::Malformed) } else { Ok(None) }
    }

    fn take(&mut self, step: Step, reply: Reply) -> Result<Option<Event>, Error> {
        match step {
            Step::Greeting if reply.is_good() => self.hello(),
            Step::Hello if reply.is_good() => return self.greeted(),
            // A server without extensions. It has no TLS after the first words and no login.
            Step::Hello if reply.code / 10 == 50 => self.command(&format!("HELO {}", self.name), Step::OldHello),
            Step::OldHello if reply.is_good() => {
                self.abilities = Abilities::default();
                return self.greeted();
            }
            Step::StartTls if reply.is_good() => {
                // What comes before TLS can be of anyone on the way, and the client would take it as of the server.
                return if self.buffer.is_empty() { Ok(Some(Event::StartTls)) } else { Err(Error::Malformed) };
            }
            Step::Login(_) if reply.is_good() => return Ok(Some(self.ready())),
            Step::Login(mut answers) if reply.code == 334 => {
                // After the last answer a question has the reason of a failure, and an empty line gets the end.
                let answer = answers.pop_front().unwrap_or_default();
                self.command(&answer, Step::Login(answers));
            }
            Step::Greeting | Step::Hello | Step::OldHello | Step::StartTls | Step::Login(_) => {
                return Err(Error::Refused(reply));
            }
            _ => return self.delivery(&step, reply),
        }
        Ok(None)
    }

    fn ready(&mut self) -> Event {
        self.is_ready = true;
        Event::Ready
    }

    /// Goes on after the first words: to TLS, to the login, or to the messages.
    fn greeted(&mut self) -> Result<Option<Event>, Error> {
        if self.security == Security::StartTls && !self.is_secure {
            if !self.abilities.has_tls {
                return Err(Error::TlsRequired);
            }
            self.command("STARTTLS", Step::StartTls);
            return Ok(None);
        }
        let (line, answers) = match &self.login {
            None => return Ok(Some(self.ready())),
            Some(Login::Password(user, password))
                if self.abilities.has("PLAIN") && !(user.clone() + password).contains('\0') =>
            {
                (format!("AUTH PLAIN {}", encode(&format!("\0{user}\0{password}"))), VecDeque::new())
            }
            Some(Login::Password(user, password)) if self.abilities.has("LOGIN") => {
                ("AUTH LOGIN".to_owned(), VecDeque::from([encode(user), encode(password)]))
            }
            Some(Login::Token(user, token)) if self.abilities.has("XOAUTH2") => (
                format!("AUTH XOAUTH2 {}", encode(&format!("user={user}\u{1}auth=Bearer {token}\u{1}\u{1}"))),
                VecDeque::new(),
            ),
            Some(_) => return Err(Error::NoLogin),
        };
        self.command(&line, Step::Login(answers));
        Ok(None)
    }

    /// The answers to the commands of a message.
    fn delivery(&mut self, step: &Step, reply: Reply) -> Result<Option<Event>, Error> {
        let Sending { recipients, content, commands, outcome } = self.sending.as_mut().ok_or(Error::Malformed)?;
        // After a refusal the answers to the commands that were on their way say nothing new.
        let is_lost = outcome.refused.is_some();
        match step {
            Step::Data if reply.code == 354 => {
                // Without recipients the server asks for a message that nobody gets, and an empty one ends the question.
                let is_wanted = !is_lost && !outcome.accepted.is_empty();
                let content = if is_wanted { std::mem::take(content) } else { String::new() };
                self.content(&content);
                return Ok(None);
            }
            Step::To(_) if is_lost => {}
            Step::To(at) if reply.is_good() => outcome.accepted.push(std::mem::take(&mut recipients[*at])),
            Step::To(at) => outcome.rejected.push((std::mem::take(&mut recipients[*at]), reply)),
            Step::Content if reply.is_good() && !is_lost => return Ok(self.done()),
            Step::Reset => return Ok(self.done()),
            Step::From if reply.is_good() => {}
            // The refusal of a message without recipients is that of each one of them.
            _ if is_lost || (*step != Step::From && outcome.accepted.is_empty()) => {}
            _ => outcome.refused = Some(reply),
        }
        if outcome.refused.is_some() {
            outcome.accepted.clear();
            commands.clear();
        }
        // Without pipelining `DATA` is not sent when no recipient was accepted.
        if commands.len() == 1 && outcome.accepted.is_empty() {
            commands.clear();
        }
        if self.steps.is_empty() {
            self.go_on();
        }
        if self.steps.is_empty() {
            self.command("RSET", Step::Reset);
        }
        Ok(None)
    }

    fn done(&mut self) -> Option<Event> {
        self.is_ready = true;
        self.sending.take().map(|sending| Event::Done(sending.outcome))
    }

    /// Writes the content of a message. A line that starts with a dot gets another one.
    fn content(&mut self, content: &str) {
        for line in content.split_inclusive("\r\n") {
            if line.starts_with('.') {
                self.output.push(b'.');
            }
            self.output.extend_from_slice(line.as_bytes());
        }
        if !content.is_empty() && !content.ends_with("\r\n") {
            self.output.extend_from_slice(b"\r\n");
        }
        self.command(".", Step::Content);
    }

    /// Says goodbye, when no message is on its way.
    pub fn quit(&mut self) {
        if self.is_ready {
            self.is_ready = false;
            self.output.extend_from_slice(b"QUIT\r\n");
        }
    }
}
