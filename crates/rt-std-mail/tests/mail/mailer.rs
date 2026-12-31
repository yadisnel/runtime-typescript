//! The mailer against a server of this program, without the engine: every operation waits for the system.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::pin::pin;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_std_mail::address::Address;
use rt_std_mail::dkim::Signer;
use rt_std_mail::mailer::{Error, Mailer, Options, Sent};
use rt_std_mail::mime::{self, Message};
use rt_std_mail::smtp::{self, Login, Reply, Security};
use rt_std_net::ClientOptions;
use rt_x509::PrivateKey;

/// Runs a future that never waits.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

/// Speaks SMTP on a connection until its end or until it carries `most` messages. Says each line that comes.
fn talk(stream: TcpStream, most: usize, says: &Sender<String>) -> Option<()> {
    let mut stream = BufReader::new(stream);
    let mut left = most;
    let mut is_content = false;
    stream.get_mut().write_all(b"220 mail\r\n").ok()?;
    while left > 0 {
        let mut line = String::new();
        if stream.read_line(&mut line).ok()? == 0 {
            says.send("end".to_owned()).ok()?;
            return None;
        }
        let line = line.trim_end();
        says.send(line.to_owned()).ok()?;
        let answer = match line {
            "." => {
                left -= 1;
                is_content = false;
                "250 queued"
            }
            _ if is_content => continue,
            "DATA" => {
                is_content = true;
                "354 go"
            }
            "AUTH PLAIN AG1lAHNlY3JldA==" => "235 welcome",
            _ if line.starts_with("AUTH") => "535 no",
            _ if line.starts_with("EHLO") => "250-mail\r\n250-PIPELINING\r\n250 AUTH PLAIN",
            _ if line.starts_with("RCPT TO:<nobody@") => "550 nobody",
            _ if line.starts_with("RCPT TO:<busy@") => "450 busy",
            _ if line.starts_with("MAIL FROM:<later@") => "451 later",
            _ => "250 ok",
        };
        stream.get_mut().write_all(format!("{answer}\r\n").as_bytes()).ok()?;
    }
    Some(())
}

/// A server whose connections carry `most` messages each one.
fn server(most: usize) -> (u16, Receiver<String>) {
    server_with(most, "")
}

/// The same, which writes `goodbye` before it closes one.
fn server_with(most: usize, goodbye: &'static str) -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, said) = channel();
    std::thread::spawn(move || {
        while let Ok((stream, _)) = listener.accept() {
            let Ok(mut other) = stream.try_clone() else { return };
            let closed = talk(stream, most, &says);
            if closed.is_some() {
                // The client may be gone already.
                let _ = other.write_all(goodbye.as_bytes());
                drop(other);
                if says.send("closed".to_owned()).is_err() {
                    return;
                }
            }
        }
    });
    (port, said)
}

fn mailer(port: u16, security: Security, signer: Option<Signer>) -> Rc<Mailer> {
    Rc::new(Mailer::new(Options {
        host: "127.0.0.1".to_owned(),
        port,
        security,
        pool: 1,
        timeout: Duration::from_secs(20),
        signer,
        tls: ClientOptions::default(),
    }))
}

fn message(from: &str, to: &[&str]) -> Message {
    let address = |text: &str| Address::parse(text).expect("an address");
    Message {
        from: address(from),
        to: to.iter().map(|to| address(to)).collect(),
        cc: Vec::new(),
        bcc: Vec::new(),
        recipients: None,
        reply_to: None,
        subject: "Hello".to_owned(),
        text: Some("Some text".to_owned()),
        html: None,
        attachments: Vec::new(),
        headers: Vec::new(),
    }
}

/// What the server gets until a line, with it.
fn until(said: &Receiver<String>, last: &str) -> Vec<String> {
    let mut lines = Vec::new();
    while lines.last().is_none_or(|line| line != last) {
        lines.push(said.recv_timeout(Duration::from_secs(20)).expect("another line"));
    }
    lines
}

fn count(lines: &[String], start: &str) -> usize {
    lines.iter().filter(|line| line.starts_with(start)).count()
}

#[test]
fn messages_share_a_connection_that_says_goodbye() {
    let (port, said) = server(9);
    let key = PrivateKey::ed25519(&[7; 32]);
    let mailer = mailer(port, Security::None, Some(Signer::new("a.example", "s1", key).expect("a signer")));
    let login = Some(Login::Password("me".to_owned(), "secret".to_owned()));
    for _ in 0..2 {
        let sent = run(mailer.send(&message("ops@a.example", &["x@b.example", "nobody@b.example"]), login.clone()));
        let Sent { id, accepted, rejected, deferred } = sent.expect("a message that goes");
        assert_eq!(deferred, Vec::<String>::new());
        assert!(id.starts_with('<') && id.ends_with("@a.example>"), "{id}");
        assert_eq!((accepted, rejected), (vec!["x@b.example".to_owned()], vec!["nobody@b.example".to_owned()]));
    }
    mailer.close();
    let lines = until(&said, "QUIT");
    let counts = ["EHLO", "AUTH", "DKIM-Signature:", "Subject: Hello", "Some text"].map(|start| count(&lines, start));
    assert_eq!(counts, [1, 1, 2, 2, 2], "{lines:?}");
}

#[test]
fn a_message_goes_again_when_its_old_connection_had_ended() {
    let (port, said) = server(1);
    let mailer = mailer(port, Security::None, None);
    for _ in 0..3 {
        run(mailer.send(&message("ops@a.example", &["x@b.example"]), None)).expect("a message that goes");
        until(&said, "closed");
    }
}

#[test]
fn a_message_goes_again_when_the_server_had_said_goodbye() {
    for goodbye in ["421 4.4.2 too long\r\n", "451 4.4.2 timeout\r\n"] {
        let (port, said) = server_with(1, goodbye);
        let mailer = mailer(port, Security::None, None);
        for _ in 0..3 {
            let sent = run(mailer.send(&message("ops@a.example", &["x@b.example"]), None));
            assert_eq!(sent.map(|sent| sent.accepted), Ok(vec!["x@b.example".to_owned()]), "{goodbye}");
            until(&said, "closed");
        }
    }
}

#[test]
fn an_address_that_has_to_wait_is_known() {
    let (port, _said) = server(9);
    let mailer = mailer(port, Security::None, None);
    let try_with = |to: &[&str]| run(mailer.send(&message("ops@a.example", to), None));
    let sent = try_with(&["x@b.example", "nobody@b.example", "busy@b.example"]).expect("a message that goes to one");
    assert_eq!((sent.rejected.len(), sent.deferred), (2, vec!["busy@b.example".to_owned()]));
    let busy = Err(Error::Refused(Reply { code: 450, text: "busy".to_owned() }));
    assert_eq!(try_with(&["nobody@b.example", "busy@b.example"]), busy, "nobody gets it, and one may later");
}

#[test]
fn what_the_server_refuses_is_an_error_and_leaves_the_connection() {
    let (port, _said) = server(9);
    let mailer = mailer(port, Security::None, None);
    let later = Error::Refused(Reply { code: 451, text: "later".to_owned() });
    assert_eq!(run(mailer.send(&message("later@a.example", &["x@b.example"]), None)), Err(later));
    let nobody = Error::Refused(Reply { code: 550, text: "nobody".to_owned() });
    assert_eq!(run(mailer.send(&message("ops@a.example", &["nobody@b.example"]), None)), Err(nobody));
    let none = run(mailer.send(&message("ops@a.example", &[]), None));
    assert_eq!(none, Err(Error::Message(mime::Error::NoRecipient)));
}

#[test]
fn a_mailer_knows_whether_it_may_enter() {
    let (port, _said) = server(9);
    let open = mailer(port, Security::None, None);
    let login = |pass: &str| Some(Login::Password("me".to_owned(), pass.to_owned()));
    assert_eq!(run(open.verify(login("secret"))), Ok(()));
    let refused = Error::Smtp(smtp::Error::Refused(Reply { code: 535, text: "no".to_owned() }));
    assert_eq!(run(open.verify(login("wrong"))), Err(refused));
    let secure = mailer(port, Security::StartTls, None);
    assert_eq!(run(secure.verify(login("secret"))), Err(Error::Smtp(smtp::Error::TlsRequired)));
    let error = run(mailer(1, Security::None, None).verify(None)).expect_err("nobody listens");
    assert!(matches!(&error, Error::Net(error) if error.code == "ECONNREFUSED"), "{error}");
}
