//! crates: rt-std-mail
//! The answers of a mail server (050 FR-002): any bytes give events or an error without a panic, a password never goes
//! without TLS when it is asked for, and each message ends once. The first byte chooses the login, and the second one is
//! the length of the pieces.

use rt_std_mail::smtp::{Event, Login, Security, Session};

/// Reads the input as the answers to a login and to messages.
pub fn fuzz(data: &[u8]) {
    let [kind, piece, data @ ..] = data else { return };
    let login = match kind % 3 {
        0 => None,
        1 => Some(Login::Password("me".into(), "secret".into())),
        _ => Some(Login::Token("me".into(), "secret".into())),
    };
    let mut session = Session::new(Security::StartTls, "a.example", login);
    let (mut is_secure, mut is_sending) = (false, false);
    for bytes in data.chunks(usize::from(*piece).max(1)) {
        session.feed(bytes);
        loop {
            match session.next_event() {
                Err(error) => {
                    assert!(!error.to_string().is_empty());
                    return;
                }
                Ok(None) => break,
                Ok(Some(Event::StartTls)) => {
                    assert!(!is_secure);
                    is_secure = true;
                    session.secured();
                }
                Ok(Some(event)) => {
                    assert!(is_secure);
                    if let Event::Done(outcome) = event {
                        assert!(is_sending && outcome.accepted.len() + outcome.rejected.len() <= 2);
                    }
                    let to = vec!["a@b".to_owned(), "c@d".to_owned()];
                    session.send("e@f", to, "A: b\r\n\r\n.\r\n".into()).expect("a ready connection");
                    is_sending = true;
                }
            }
        }
        let output = session.take_output();
        assert!(is_secure || !output.windows(4).any(|word| word == b"AUTH"));
    }
}
