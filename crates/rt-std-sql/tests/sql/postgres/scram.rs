//! The example of RFC 7677, and servers that are not what they say.

use rt_std_sql::postgres::scram::{Binding, Error, Scram};

const NONCE: &str = "rOprNGfwEbeRWgbNEkqO";
const FIRST: &str = "r=rOprNGfwEbeRWgbNEkqO%hvYDpWUa2RaTCAfuxFIlj)hNlF$k0,s=W22ZaJ0SNY7soEsUEjb6gQ==,i=4096";
const FINAL: &str = "v=6rriTRBi23WpRR/wtup+mMhUZUn/dB5nLTJRsjl95G4=";

fn example() -> Scram {
    Scram::new("user", "pencil", NONCE, Binding::None)
}

#[test]
fn the_messages_are_those_of_the_example() {
    let mut scram = example();
    assert_eq!(scram.first(), "n,,n=user,r=rOprNGfwEbeRWgbNEkqO");
    let last =
        "c=biws,r=rOprNGfwEbeRWgbNEkqO%hvYDpWUa2RaTCAfuxFIlj)hNlF$k0,p=dHzbZapWIk4jUhN+Ute9ytag9zjfMHgsqmmiz7AndVQ=";
    assert_eq!(scram.respond(FIRST).as_deref(), Ok(last));
    assert_eq!(scram.finish(FINAL), Ok(()));
    assert_eq!(scram.finish(FINAL), Err(Error::Malformed), "only once");
}

#[test]
fn the_exchange_is_tied_to_the_certificate() {
    let scram = Scram::new("a=b,c", "x", "n", Binding::Certificate(&[1, 2, 3]));
    assert_eq!(scram.first(), "p=tls-server-end-point,,n=a=3Db=2Cc,r=n");
    for (binding, start) in [
        (Binding::Certificate(&[1, 2, 3][..]), "c=cD10bHMtc2VydmVyLWVuZC1wb2ludCwsAQID,r=nx,p="),
        (Binding::NotOffered, "c=eSws,r=nx,p="),
        (Binding::None, "c=biws,r=nx,p="),
    ] {
        let last = Scram::new("", "x", "n", binding).respond("r=nx,s=AA==,i=1").expect("a message");
        assert!(last.starts_with(start), "{last}");
    }
}

#[test]
fn a_server_that_does_not_know_the_password_is_another_one() {
    let mut scram = example();
    scram.respond(FIRST).expect("a message");
    assert_eq!(
        scram.finish("v=6rriTRBi23WpRR/wtup+mMhUZUn/dB5nLTJRsjl95G5="),
        Err(Error::Malformed),
        "bits of no byte"
    );
    for wrong in ["v=AAAA".to_owned(), format!("v={}=", "A".repeat(43))] {
        let mut scram = example();
        scram.respond(FIRST).expect("a message");
        assert_eq!(scram.finish(&wrong), Err(Error::Impostor));
    }
    let mut scram = example();
    scram.respond(FIRST).expect("a message");
    assert_eq!(scram.finish("e=invalid-proof"), Err(Error::Refused("invalid-proof".into())));
    for wrong in ["", "x", "v"] {
        let mut scram = example();
        scram.respond(FIRST).expect("a message");
        assert_eq!(scram.finish(wrong), Err(Error::Malformed));
    }
    assert_eq!(example().finish(FINAL), Err(Error::Malformed), "before its time");
}

#[test]
fn a_damaged_first_message_ends_the_exchange() {
    for wrong in [
        "",
        "r=rOprNGfwEbeRWgbNEkqO,s=AA==,i=1",
        "r=other,s=AA==,i=1",
        "r=rOprNGfwEbeRWgbNEkqOx,s=,i=1",
        "r=rOprNGfwEbeRWgbNEkqOx,s=A,i=1",
        "r=rOprNGfwEbeRWgbNEkqOx,s=AA==,i=0",
        "r=rOprNGfwEbeRWgbNEkqOx,s=AA==,i=1000001",
        "r=rOprNGfwEbeRWgbNEkqOx,s=AA==,i=x",
        "r=rOprNGfwEbeRWgbNEkqOx,s=AA==",
        "s=AA==,r=rOprNGfwEbeRWgbNEkqOx,i=1",
        "m=a,r=rOprNGfwEbeRWgbNEkqOx,s=AA==,i=1",
    ] {
        assert_eq!(example().respond(wrong), Err(Error::Malformed), "{wrong}");
    }
}

#[test]
fn a_password_is_the_same_in_its_other_forms() {
    // The examples of RFC 4013, section 3, and a password in each form of Unicode.
    let proof =
        |password: &str| Scram::new("", password, "n", Binding::None).respond("r=nx,s=AA==,i=1").expect("a message");
    for (one, other) in [
        ("I\u{ad}X", "IX"),
        ("\u{aa}", "a"),
        ("\u{2168}", "IX"),
        ("e\u{301}", "\u{e9}"),
        ("a\u{a0}b", "a b"),
        ("a\u{3000}b", "a b"),
    ] {
        assert_eq!(proof(one), proof(other), "{one:?}");
    }
    assert_ne!(proof("USER"), proof("user"));
    // One with a forbidden character goes as it is, as the server keeps it.
    for forbidden in ["\u{7}", "\u{e000}", "\u{fffe}", "\u{200e}", "\u{f0000}", "\u{2028}"] {
        assert_ne!(proof(&format!("\u{2168}{forbidden}")), proof(&format!("IX{forbidden}")), "{forbidden:?}");
    }
    assert_ne!(proof("\u{ad}"), proof(""), "one that is only of characters that count for nothing");
}

#[test]
fn every_error_has_its_text() {
    assert_eq!(Error::Malformed.to_string(), "the server sent a message that is not of SCRAM-SHA-256");
    assert_eq!(Error::Impostor.to_string(), "the server did not prove that it knows the password");
    assert_eq!(Error::Refused("x".into()).to_string(), "the server refused the password: x");
}
