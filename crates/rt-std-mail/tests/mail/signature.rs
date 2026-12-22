//! The signature of DKIM: the examples of RFC 8463, and a verifier that reads them.

use std::fmt::Write;

use rt_crypto::curve25519::ed25519_verify;
use rt_crypto::sha256;
use rt_std_mail::dkim::{Error, Signer};
use rt_std_mail::mime::Message;
use rt_x509::{PrivateKey, PublicKey, SignatureAlgorithm};

use crate::messages::{NOW, message};
use crate::reader::unbase64;

/// The message of RFC 8463, appendix A.3, with its two signatures.
const SIGNED: &str = include_str!("data/rfc8463_message.eml");
const RSA_KEY: &str = include_str!("data/rfc8463_rsa.pem");

fn ed25519() -> PrivateKey {
    PrivateKey::ed25519(&unbase64("nWGxne/9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A=").try_into().expect("32 bytes"))
}

fn rsa() -> PrivateKey {
    PrivateKey::from_pem(RSA_KEY, None).expect("a key")
}

/// The headers of a message as RFC 6376 signs them in its `relaxed` form.
fn headers(text: &str) -> Vec<(String, String)> {
    let head = text.split_once("\r\n\r\n").expect("an empty line").0.replace("\r\n ", " ");
    let relaxed = |line: &str| {
        let (name, value) = line.split_once(':').expect("a colon");
        (name.trim().to_lowercase(), value.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    head.split("\r\n").map(relaxed).collect()
}

/// Whether the signature number `at` of a message is that of `key`.
fn verifies(text: &str, at: usize, key: &PublicKey) -> bool {
    let all = headers(text);
    let signature = &all.iter().filter(|(name, _)| name == "dkim-signature").nth(at).expect("a signature").1;
    let tag = |wanted: &str| {
        let found = signature.split(';').filter_map(|tag| tag.split_once('=')).find(|(name, _)| name.trim() == wanted);
        found.expect("a tag").1.replace(' ', "")
    };
    let body = text.split_once("\r\n\r\n").expect("an empty line").1;
    let lines = body.split("\r\n").map(|line| line.split([' ', '\t']).collect::<Vec<_>>());
    let lines = lines.map(|words| {
        let start = if words.first() == Some(&"") && words.iter().any(|word| !word.is_empty()) { " " } else { "" };
        start.to_owned() + &words.into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
    });
    let body = lines.collect::<Vec<_>>().join("\r\n");
    let body = body.trim_end_matches("\r\n");
    let body = if body.is_empty() { String::new() } else { format!("{body}\r\n") };
    if tag("bh") != base64(&sha256(body.as_bytes())) {
        return false;
    }
    let mut left = all.clone();
    let mut signed = String::new();
    for name in tag("h").split(':') {
        if let Some(place) = left.iter().rposition(|(found, _)| found == name) {
            let (name, value) = left.remove(place);
            write!(signed, "{name}:{value}\r\n").expect("a text");
        }
    }
    let (rest, _) = signature.rsplit_once("b=").expect("the signature");
    write!(signed, "dkim-signature:{rest}b=").expect("a text");
    let bytes = unbase64(&tag("b"));
    match key {
        PublicKey::Ed25519(key) => ed25519_verify(key, &sha256(signed.as_bytes()), &bytes),
        key => key
            .verify(SignatureAlgorithm::RsaPkcs1(rt_crypto::HashAlgorithm::Sha256), signed.as_bytes(), &bytes)
            .is_ok(),
    }
}

fn base64(bytes: &[u8]) -> String {
    rt_std_encoding::base64::encode(bytes, false, true).into_iter().map(char::from).collect()
}

/// The message of RFC 8463 without its signatures.
fn unsigned() -> &'static str {
    &SIGNED[SIGNED.find("From:").expect("From")..]
}

#[test]
fn the_verifier_of_the_test_takes_the_examples() {
    assert!(verifies(SIGNED, 0, &ed25519().public_key()));
    assert!(verifies(SIGNED, 1, &rsa().public_key()));
    assert!(!verifies(&SIGNED.replace("hungry", "angry"), 0, &ed25519().public_key()));
    assert!(!verifies(&SIGNED.replace("dinner", "lunch"), 1, &rsa().public_key()));
}

#[test]
fn the_signatures_are_those_of_the_examples() {
    let examples = headers(SIGNED);
    for (at, selector, key) in [(0, "brisbane", ed25519()), (1, "test", rsa())] {
        let signer = Signer::new("football.example.com", selector, key).expect("a signer");
        let header = signer.sign(unsigned(), 1_528_637_909).expect("a signature");
        assert!(header.split("\r\n").all(|line| line.len() <= 78), "{header}");
        let found = &headers(&format!("{header}\r\n"))[0].1;
        assert_eq!(found.replace(' ', ""), examples[at].1.replace(' ', ""), "{selector}");
    }
}

#[test]
fn a_message_of_the_builder_verifies_and_nobody_changes_it() {
    let headers =
        vec![("List-Unsubscribe".to_owned(), "<https://shop.example/u>".to_owned()), ("X-A".into(), "b".into())];
    let texts = ["Hello.\n\n\n", "", "  two  spaces \t and\ttabs \n\n x\n", "\n\n", "ñ"];
    for key in [ed25519(), rsa()] {
        let public = key.public_key();
        let signer = Signer::new("shop.example", "s1", key).expect("a signer");
        for text in texts {
            let message = Message {
                text: Some(text.into()),
                html: Some("<p>ñ</p>".into()),
                headers: headers.clone(),
                ..message()
            };
            let text = message.build(NOW, "x1").expect("a message").text;
            let whole = signer.sign(&text, NOW).expect("a signature") + &text;
            assert!(verifies(&whole, 0, &public));
            for (from, to) in [
                ("Welcome", "Goodbye"),
                ("ana@", "eva@"),
                ("shop.example/u", "evil.example/u"),
                ("multipart/alternative", "multipart/mixed"),
                ("\r\nSubject:", "\r\nSubject: Another\r\nSubject:"),
                ("\r\nTo:", "\r\nFrom: a@evil.example\r\nTo:"),
                ("p>", "b>"),
            ] {
                assert!(!verifies(&whole.replacen(from, to, 1), 0, &public), "{from}");
            }
            assert!(verifies(&whole.replace("X-A: b", "X-A: c"), 0, &public), "what is not signed can change");
        }
    }
}

#[test]
fn a_header_that_is_there_twice_is_signed_from_the_last_one() {
    let text = "From: a@b\r\nTo: c@d\r\nTo: e@f\r\nSubject: x\r\n\r\nHi\r\n";
    let signer = Signer::new("b", "s", ed25519()).expect("a signer");
    let whole = signer.sign(text, NOW).expect("a signature") + text;
    assert!(verifies(&whole, 0, &ed25519().public_key()));
}

#[test]
fn a_signer_needs_names_a_key_and_a_message() {
    for (domain, selector) in [("", "s"), ("a b", "s"), ("a.example", ""), ("a.example", "s;d=x"), ("a.example;", "s")]
    {
        assert_eq!(Signer::new(domain, selector, ed25519()).unwrap_err(), Error::Name);
    }
    let ecdsa = PrivateKey::generate_ec(rt_crypto::ec::NamedCurve::P256, &[1; 40]).expect("a key");
    assert_eq!(Signer::new("a.example", "s", ecdsa).unwrap_err(), Error::Key);
    let signer = Signer::new("a.example", "s.2026", ed25519()).expect("a signer");
    for text in ["", "From: a@b\r\n", "To: a@b\r\n\r\nx", "From: a@b\r\nFrom: c@d\r\n\r\nx"] {
        assert_eq!(signer.sign(text, 0).unwrap_err(), Error::Message, "{text:?}");
    }
    assert!(signer.sign("FROM : a@b\r\n\r\n", 0).is_ok());
    let texts = [Error::Name, Error::Key, Error::Message].map(|error| error.to_string());
    assert_eq!(
        texts,
        [
            "the domain or the selector of DKIM is not a name",
            "the key of DKIM is not one of RSA or of Ed25519",
            "the message has no From header",
        ]
    );
}
