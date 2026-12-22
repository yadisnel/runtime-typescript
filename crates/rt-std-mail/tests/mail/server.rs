//! The client and what a server answers.

use rt_std_mail::smtp::{Error, Event, Login, Outcome, Reply, Security, Session};

fn next(session: &mut Session) -> Option<Event> {
    session.next_event().expect("an event")
}

fn output(session: &mut Session) -> String {
    String::from_utf8(session.take_output()).expect("text")
}

/// Answers and gives what the client writes then.
fn answer(session: &mut Session, text: &str) -> String {
    session.feed(text.as_bytes());
    assert_eq!(next(session), None, "{text}");
    output(session)
}

fn fails(session: &mut Session, text: &str) -> Error {
    session.feed(text.as_bytes());
    session.next_event().unwrap_err()
}

fn reply(code: u16, text: &str) -> Reply {
    Reply { code, text: text.into() }
}

fn password() -> Login {
    Login::Password("me".into(), "secret".into())
}

/// A connection without TLS that is ready, with these abilities.
fn ready(abilities: &str) -> Session {
    let mut session = Session::new(Security::None, "app.example", None);
    assert_eq!(answer(&mut session, "220 mail.example ESMTP\r\n"), "EHLO app.example\r\n");
    session.feed(format!("250-mail.example\r\n{abilities}250 HELP\r\n").as_bytes());
    assert_eq!(next(&mut session), Some(Event::Ready));
    session
}

fn send(session: &mut Session, to: &[&str]) -> String {
    let to = to.iter().map(|to| (*to).to_owned()).collect();
    assert_eq!(session.send("ops@a.example", to, "A: b\r\n\r\n.dot\r\n..\r\nend\r\n".into()), Ok(()));
    output(session)
}

const CONTENT: &str = "A: b\r\n\r\n..dot\r\n...\r\nend\r\n.\r\n";

fn outcome(accepted: &[&str], rejected: &[(&str, Reply)], refused: Option<Reply>) -> Event {
    Event::Done(Outcome {
        accepted: accepted.iter().map(|to| (*to).to_owned()).collect(),
        rejected: rejected.iter().map(|(to, reply)| ((*to).to_owned(), reply.clone())).collect(),
        refused,
    })
}

#[test]
fn tls_starts_before_the_password() {
    let mut session = Session::new(Security::StartTls, "app.example", Some(password()));
    assert_eq!(answer(&mut session, "220-mail\r\n220 ready\r\n"), "EHLO app.example\r\n");
    assert_eq!(answer(&mut session, "250-mail\r\n250-AUTH LOGIN\r\n250 STARTTLS\r\n"), "STARTTLS\r\n");
    session.feed(b"220 go\r\n");
    assert_eq!(next(&mut session), Some(Event::StartTls));
    session.secured();
    assert_eq!(output(&mut session), "EHLO app.example\r\n");
    // What the server said before TLS does not count.
    assert_eq!(answer(&mut session, "250-mail\r\n250 AUTH PLAIN\r\n"), "AUTH PLAIN AG1lAHNlY3JldA==\r\n");
    session.feed(b"235 welcome\r\n");
    assert_eq!(next(&mut session), Some(Event::Ready));
    session.quit();
    session.quit();
    assert_eq!(output(&mut session), "QUIT\r\n");
}

#[test]
fn without_tls_there_is_no_password() {
    let start = |text: &str| {
        let mut session = Session::new(Security::StartTls, "a", Some(password()));
        answer(&mut session, "220 mail\r\n");
        (fails(&mut session, text), output(&mut session))
    };
    assert_eq!(start("250-mail\r\n250 AUTH PLAIN\r\n"), (Error::TlsRequired, String::new()));
    let mut session = Session::new(Security::StartTls, "a", Some(password()));
    answer(&mut session, "220 mail\r\n");
    answer(&mut session, "250-mail\r\n250 STARTTLS\r\n");
    assert_eq!(fails(&mut session, "220 go\r\n250 AUTH PLAIN\r\n"), Error::Malformed, "bytes before TLS");
    let mut session = Session::new(Security::StartTls, "a", Some(password()));
    answer(&mut session, "220 mail\r\n");
    answer(&mut session, "250-mail\r\n250 STARTTLS\r\n");
    assert_eq!(fails(&mut session, "454 no\r\n"), Error::Refused(reply(454, "no")));
    let mut session = Session::new(Security::StartTls, "a", None);
    answer(&mut session, "220 mail\r\n");
    assert_eq!(answer(&mut session, "502 what\r\n"), "HELO a\r\n");
    assert_eq!(fails(&mut session, "250 mail\r\n"), Error::TlsRequired);
}

#[test]
fn each_login_has_its_questions() {
    let login = |login: Option<Login>, abilities: &str| {
        let mut session = Session::new(Security::Tls, "a", login);
        answer(&mut session, "220 mail\r\n");
        session.feed(format!("250-mail\r\n250 {abilities}\r\n").as_bytes());
        (session.next_event(), session)
    };
    let (_, mut session) = login(Some(password()), "auth=login");
    assert_eq!(output(&mut session), "AUTH LOGIN\r\n");
    assert_eq!(answer(&mut session, "334 VXNlcm5hbWU6\r\n"), "bWU=\r\n");
    assert_eq!(answer(&mut session, "334 UGFzc3dvcmQ6\r\n"), "c2VjcmV0\r\n");
    session.feed(b"235 ok\r\n");
    assert_eq!(next(&mut session), Some(Event::Ready));
    let (_, mut session) = login(Some(Login::Token("me".into(), "t".into())), "AUTH PLAIN XOAUTH2");
    assert_eq!(output(&mut session), "AUTH XOAUTH2 dXNlcj1tZQFhdXRoPUJlYXJlciB0AQE=\r\n");
    assert_eq!(answer(&mut session, "334 eyJzdGF0dXMiOiI0MDAifQ==\r\n"), "\r\n", "the reason of a failure");
    assert_eq!(fails(&mut session, "535 5.7.8 no\r\n"), Error::Refused(reply(535, "5.7.8 no")));
    let nul = Some(Login::Password("a\0b".into(), "c".into()));
    for (wrong, abilities) in [
        (Some(password()), "AUTH XOAUTH2"),
        (Some(password()), "HELP"),
        (nul, "AUTH PLAIN"),
        (Some(Login::Token("a".into(), "b".into())), "AUTH PLAIN"),
    ] {
        assert_eq!(login(wrong, abilities).0, Err(Error::NoLogin), "{abilities}");
    }
}

#[test]
fn with_pipelining_the_commands_go_together() {
    let mut session = ready("250-PIPELINING\r\n250-SIZE 1000\r\n");
    let commands = "MAIL FROM:<ops@a.example> SIZE=23\r\nRCPT TO:<a@b>\r\nRCPT TO:<c@d>\r\nDATA\r\n";
    assert_eq!(send(&mut session, &["a@b", "c@d"]), commands);
    assert_eq!(answer(&mut session, "250 ok\r\n250 ok\r\n550 5.1.1 nobody\r\n"), "");
    assert_eq!(answer(&mut session, "354 go\r\n"), CONTENT);
    session.feed(b"250 queued\r\n");
    assert_eq!(next(&mut session), Some(outcome(&["a@b"], &[("c@d", reply(550, "5.1.1 nobody"))], None)));
    assert!(!send(&mut session, &["a@b"]).is_empty(), "the next one");
}

#[test]
fn without_pipelining_each_command_waits() {
    let mut session = ready("");
    assert_eq!(send(&mut session, &["a@b", "c@d"]), "MAIL FROM:<ops@a.example>\r\n");
    assert_eq!(session.send("a@b", vec!["c@d".into()], "x".into()), Err("x".into()), "one at a time");
    assert_eq!(answer(&mut session, "250 ok\r\n"), "RCPT TO:<a@b>\r\n");
    assert_eq!(answer(&mut session, "450 later\r\n"), "RCPT TO:<c@d>\r\n");
    assert_eq!(answer(&mut session, "250 ok\r\n"), "DATA\r\n");
    assert_eq!(answer(&mut session, "354 go\r\n"), CONTENT);
    session.feed(b"250 queued\r\n");
    assert_eq!(next(&mut session), Some(outcome(&["c@d"], &[("a@b", reply(450, "later"))], None)));
    // Nobody is accepted, so `DATA` does not go.
    send(&mut session, &["a@b"]);
    answer(&mut session, "250 ok\r\n");
    assert_eq!(answer(&mut session, "550 no\r\n"), "RSET\r\n");
    session.feed(b"250 ok\r\n");
    assert_eq!(next(&mut session), Some(outcome(&[], &[("a@b", reply(550, "no"))], None)));
    send(&mut session, &["a@b"]);
    assert_eq!(answer(&mut session, "552 too big\r\n"), "RSET\r\n");
    session.feed(b"250 ok\r\n");
    assert_eq!(next(&mut session), Some(outcome(&[], &[], Some(reply(552, "too big")))));
}

#[test]
fn a_message_that_is_refused_leaves_the_connection_ready() {
    let no = || reply(451, "4.3.0 later");
    for (answers, written, last, expected) in [
        ("451 4.3.0 later\r\n503 x\r\n503 x\r\n", "RSET\r\n", "250 ok\r\n", outcome(&[], &[], Some(no()))),
        ("451 4.3.0 later\r\n503 x\r\n354 go\r\n", ".\r\n", "554 x\r\n", outcome(&[], &[], Some(no()))),
        ("250 ok\r\n451 4.3.0 later\r\n503 x\r\n", "RSET\r\n", "250 ok\r\n", outcome(&[], &[("a@b", no())], None)),
        ("250 ok\r\n451 4.3.0 later\r\n354 go\r\n", ".\r\n", "554 x\r\n", outcome(&[], &[("a@b", no())], None)),
        ("250 ok\r\n250 ok\r\n451 4.3.0 later\r\n", "RSET\r\n", "250 ok\r\n", outcome(&[], &[], Some(no()))),
        ("250 ok\r\n250 ok\r\n354 go\r\n", CONTENT, "451 4.3.0 later\r\n", outcome(&[], &[], Some(no()))),
    ] {
        let mut session = ready("250-PIPELINING\r\n");
        send(&mut session, &["a@b"]);
        assert_eq!(answer(&mut session, answers), written, "{answers}");
        session.feed(last.as_bytes());
        let mut event = next(&mut session);
        if event.is_none() {
            assert_eq!(output(&mut session), "RSET\r\n", "{answers}");
            session.feed(b"250 ok\r\n");
            event = next(&mut session);
        }
        assert_eq!(event, Some(expected), "{answers}");
        assert!(send(&mut session, &["a@b"]).starts_with("MAIL"));
    }
}

#[test]
fn what_a_server_can_do_is_forgotten_after_tls() {
    let mut session = Session::new(Security::StartTls, "a", None);
    answer(&mut session, "220 mail\r\n");
    answer(&mut session, "250-mail\r\n250-PIPELINING\r\n250-SIZE 10\r\n250 STARTTLS\r\n");
    session.feed(b"220 go\r\n");
    assert_eq!(next(&mut session), Some(Event::StartTls));
    session.secured();
    output(&mut session);
    assert_eq!(answer(&mut session, "500-what\r\n500 PIPELINING\r\n"), "HELO a\r\n");
    session.feed(b"250 mail\r\n");
    assert_eq!(next(&mut session), Some(Event::Ready));
    assert_eq!(send(&mut session, &["a@b"]), "MAIL FROM:<ops@a.example>\r\n");
}

#[test]
fn an_address_never_starts_another_command() {
    let mut session = ready("");
    for (from, to) in [("a@b>\r\nDATA", "c@d"), ("a@b", "c@d>\r\nX"), ("a@b", "c d@e"), ("a@b", "<c@d")] {
        assert_eq!(session.send(from, vec![to.into()], "x".into()), Err("x".into()));
    }
    assert_eq!(session.send("a@b", vec![], "x".into()), Err("x".into()));
    assert_eq!(output(&mut session), "");
    let mut named = Session::new(Security::None, "a\r\nb", None);
    assert_eq!(answer(&mut named, "220 hi\r\n"), "EHLO localhost\r\n");
    session.send("a@b", vec!["c@d".into()], "no end".into()).expect("ready");
    for text in ["250 ok\r\n", "250 ok\r\n"] {
        answer(&mut session, text);
    }
    assert_eq!(answer(&mut session, "354 go\r\n"), "no end\r\n.\r\n");
}

#[test]
fn a_server_that_refuses_or_speaks_another_way_ends_the_connection() {
    let first = |text: &str| fails(&mut Session::new(Security::None, "a", None), text);
    assert_eq!(first("554 go away\r\n"), Error::Refused(reply(554, "go away")));
    assert_eq!(first("421 busy\r\n"), Error::Refused(reply(421, "busy")));
    let long = "a".repeat(4097);
    let many = "220-aaaaaaaaaaaaaaaa\r\n".repeat(4000);
    for text in [
        "hello\r\n",
        "\r\n",
        "22\r\n",
        "220x\r\n",
        "220-a\r\n221 b\r\n",
        "199 a\r\n",
        "600 a\r\n",
        &long,
        &(long.clone() + "\r\n"),
        &many,
        "ñññ\r\n",
    ] {
        assert_eq!(first(text), Error::Malformed);
    }
    assert_eq!(answer(&mut Session::new(Security::None, "a", None), "220\r\n"), "EHLO a\r\n");
    let mut session = ready("");
    assert_eq!(fails(&mut session, "250 what\r\n"), Error::Malformed, "nobody asked");
    let mut session = ready("");
    send(&mut session, &["a@b"]);
    assert_eq!(fails(&mut session, "421 bye\r\n"), Error::Refused(reply(421, "bye")));
    let mut session = Session::new(Security::None, "a", None);
    answer(&mut session, "220 a\r\n");
    assert_eq!(fails(&mut session, "550 no\r\n"), Error::Refused(reply(550, "no")));
    let mut session = Session::new(Security::None, "a", None);
    answer(&mut session, "220 a\r\n");
    answer(&mut session, "500 what\r\n");
    session.feed(b"250 ok\r\n");
    assert_eq!(next(&mut session), Some(Event::Ready), "an old server");
}

#[test]
fn an_answer_comes_in_pieces_of_any_length() {
    let mut session = Session::new(Security::None, "a", None);
    let mut events = Vec::new();
    for byte in b"220 a\r\n250-a\r\n250 PIPELINING\r\n" {
        session.feed(&[*byte]);
        events.extend(next(&mut session));
    }
    assert_eq!(events, [Event::Ready]);
}

#[test]
fn every_error_has_its_text() {
    assert!(reply(451, "x").is_transient() && !reply(551, "x").is_transient());
    for (error, text) in [
        (Error::TlsRequired, "the mail server does not offer TLS, and `secure` is not \"none\""),
        (Error::NoLogin, "the mail server has no PLAIN, LOGIN or XOAUTH2 that fits the options"),
        (Error::Refused(reply(535, "no")), "the mail server refused the connection: 535 no"),
        (Error::Malformed, "the mail server sent bytes that are not of SMTP"),
    ] {
        assert_eq!(error.to_string(), text);
    }
}
