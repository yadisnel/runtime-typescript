//! The operations that `std/mail/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Ended, Module, Table};
use rt_std_net::ClientOptions;
use rt_x509::PrivateKey;

use crate::address::Address;
use crate::dkim::Signer;
use crate::mailer::{Error, Mailer, Options, Sent, build};
use crate::mime::{Attachment, Message};
use crate::smtp::{self, Login, Security};

/// The module that `rt_mail_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end: AtEnd::stops };

/// An operation; its number is its place. The comments say what each one takes and what it gives. A text that the program
/// did not give is empty, and its presence is a flag where an empty one says something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes a mailer, the login, as [`login`] reads it, and a message, as [`message`] does. Gives how many addresses get
    /// it and how many the server refused; and the `Message-ID`, those addresses, and which of the last ones may get it
    /// later.
    Send,
    /// Takes a mailer and the login.
    Verify,
    /// Takes the port, how the connections are protected (0 with TLS, 1 with STARTTLS, 2 without it), the most of them,
    /// the nanoseconds of a message and whether it is signed; the host, `ca` and the domain, the selector and the key of
    /// the signature. Gives the number of the mailer. This operation and the next ones never wait.
    New,
    /// Takes a mailer, and closes the connections that carry no message.
    Close,
    /// Takes a message and gives its `Message-ID` and all its addresses.
    Check,
}

impl Operation {
    const ALL: [Self; 5] = [Self::Send, Self::Verify, Self::New, Self::Close, Self::Check];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

thread_local! {
    static OPEN: RefCell<Table<Rc<Mailer>>> = RefCell::default();
}

/// The message, the code and the status of an error, which is 0 when the server said none.
struct Failure {
    message: String,
    code: &'static str,
    status: u16,
}

type Given = Result<Answer, Failure>;

fn failure(code: &'static str, message: impl std::fmt::Display) -> Failure {
    Failure { message: message.to_string(), code, status: 0 }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let (code, status) = match &error {
            Error::Message(_) => ("ERR_MAIL_MESSAGE", 0),
            Error::Signature(_) => ("ERR_MAIL_CONFIG", 0),
            Error::Net(error) => (error.code, 0),
            Error::Smtp(smtp::Error::TlsRequired) => ("ERR_SMTP_TLS_REQUIRED", 0),
            Error::Smtp(smtp::Error::NoLogin) => ("ERR_SMTP_LOGIN", 0),
            Error::Smtp(smtp::Error::Malformed) => ("ERR_SMTP_PROTOCOL", 0),
            Error::Smtp(smtp::Error::Refused(reply)) | Error::Refused(reply) => ("ERR_SMTP_REFUSED", reply.code),
        };
        Self { message: error.to_string(), code, status }
    }
}

fn failed(failure: Failure) -> Answer {
    let answer = Answer::of_texts(vec![failure.message, failure.code.to_owned()]);
    Answer { numbers: vec![failure.status.into()], ..answer }
}

fn start(asked: Asked) {
    rt_std_net::link::answer(asked.id, serve(asked));
}

fn stop() {
    drop(OPEN.take());
}

/// Runs the operation that a call asks for.
///
/// # Errors
///
/// The message, the code and the status of the error.
pub async fn serve(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::Send) => send(&mut given).await,
        Some(Operation::Verify) => verify(&mut given).await,
        _ => Err(gone()),
    };
    answer.map_err(failed)
}

/// Runs an operation that never waits.
///
/// # Errors
///
/// The message, the code and the status of the error.
pub fn now(asked: Asked) -> Ended {
    let operation = Operation::of(&asked);
    let mut given = asked.arguments();
    let answer = match operation {
        Some(Operation::New) => options(&mut given).map(|options| {
            Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.add(Rc::new(Mailer::new(options))))])
        }),
        Some(Operation::Close) => mailer(&mut given).map(|mailer| {
            mailer.close();
            Answer::default()
        }),
        Some(Operation::Check) => check(&mut given),
        _ => Err(gone()),
    };
    answer.map_err(failed)
}

fn gone() -> Failure {
    failure("EBADF", "the mailer is of another core")
}

fn mailer(given: &mut Arguments) -> Result<Rc<Mailer>, Failure> {
    let id = given.number();
    OPEN.with_borrow(|open| open.get(id).cloned()).ok_or_else(gone)
}

fn options(given: &mut Arguments) -> Result<Options, Failure> {
    let port = given.given().ok_or_else(|| failure("ERR_MAIL_CONFIG", "the port is not between 0 and 65535"))?;
    let security = match given.number() {
        0 => Security::Tls,
        2 => Security::None,
        _ => Security::StartTls,
    };
    let pool = given.given().unwrap_or(1);
    let timeout = Duration::from_nanos(given.given().unwrap_or_default());
    let is_signed = given.flag();
    let host = given.text();
    let tls = ClientOptions { ca: given.text(), ..ClientOptions::default() };
    let (domain, selector, key) = (given.text(), given.text(), given.text());
    let wrong = |why: &dyn std::fmt::Display| failure("ERR_MAIL_CONFIG", why);
    let signer = if is_signed {
        let key =
            PrivateKey::from_pem(&key, None).map_err(|e| wrong(&format!("the key of DKIM cannot be read: {e}")))?;
        Some(Signer::new(&domain, &selector, key).map_err(|e| wrong(&e))?)
    } else {
        None
    };
    Ok(Options { host, port, security, pool, timeout, signer, tls })
}

/// Reads the login: 0 for none, 1 with a password and 2 with a token; the user and the secret.
fn login(given: &mut Arguments) -> Option<Login> {
    let kind = given.number();
    let (user, secret) = (given.text(), given.text());
    match kind {
        1 => Some(Login::Password(user, secret)),
        2 => Some(Login::Token(user, secret)),
        _ => None,
    }
}

fn address(text: &str) -> Result<Address, Failure> {
    Address::parse(text).ok_or_else(|| failure("ERR_MAIL_ADDRESS", format!("{text:?} is not an address of mail")))
}

fn addresses(given: &mut Arguments) -> Result<Vec<Address>, Failure> {
    (0..given.number()).map(|_| address(&given.text())).collect()
}

/// Reads a text after whether there is one.
fn optional(given: &mut Arguments) -> Option<String> {
    given.flag().then(|| given.text())
}

/// Reads a message: how many recipients there are, copies and hidden copies, each number before its addresses; whether
/// only some of them get it, and how many; whether there is an address for the replies, a text and an HTML; how many files, each one with whether it has a type and an
/// identifier; and how many headers. The texts go in that order after the sender and the subject.
fn message(given: &mut Arguments) -> Result<Message, Failure> {
    let from = address(&given.text())?;
    let subject = given.text();
    let (to, cc, bcc) = (addresses(given)?, addresses(given)?, addresses(given)?);
    let recipients = given.flag().then(|| addresses(given)).transpose()?;
    let reply_to = optional(given).map(|text| address(&text)).transpose()?;
    let (text, html) = (optional(given), optional(given));
    let file = |given: &mut Arguments| Attachment {
        filename: given.text(),
        content: given.data(),
        content_type: optional(given),
        cid: optional(given),
    };
    let attachments = (0..given.number()).map(|_| file(given)).collect();
    let headers = (0..given.number()).map(|_| (given.text(), given.text())).collect();
    Ok(Message { from, to, cc, bcc, recipients, reply_to, subject, text, html, attachments, headers })
}

async fn send(given: &mut Arguments) -> Given {
    let mailer = mailer(given)?;
    let login = login(given);
    let Sent { id, accepted, rejected, deferred } = mailer.send(&message(given)?, login).await?;
    let numbers = [&accepted, &rejected].map(|list| i64::try_from(list.len()).unwrap_or(i64::MAX)).to_vec();
    let texts = [vec![id], accepted, rejected, deferred].concat();
    Ok(Answer { numbers, ..Answer::of_texts(texts) })
}

async fn verify(given: &mut Arguments) -> Given {
    let mailer = mailer(given)?;
    mailer.verify(login(given)).await?;
    Ok(Answer::default())
}

fn check(given: &mut Arguments) -> Given {
    let built = build(&message(given)?)?;
    Ok(Answer::of_texts([vec![built.id], built.recipients].concat()))
}
