//! A verifier of the signatures of DKIM. The system tests of `e2e/` use it too, on what a server got.

use std::fmt::Write;

use rt_crypto::curve25519::ed25519_verify;
use rt_crypto::sha256;
use rt_std_encoding::{Base64, base64 as encoding};
use rt_x509::{PublicKey, SignatureAlgorithm};

pub fn unbase64(text: &str) -> Vec<u8> {
    encoding::decode(text.as_bytes(), Base64 { url: false, strict: true }).expect("base64")
}

fn base64(bytes: &[u8]) -> String {
    encoding::encode(bytes, false, true).into_iter().map(char::from).collect()
}

/// The headers of a message as RFC 6376 signs them in its `relaxed` form.
pub fn headers(text: &str) -> Vec<(String, String)> {
    let head = text.split_once("\r\n\r\n").expect("an empty line").0.replace("\r\n ", " ");
    let relaxed = |line: &str| {
        let (name, value) = line.split_once(':').expect("a colon");
        (name.trim().to_lowercase(), value.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    head.split("\r\n").map(relaxed).collect()
}

/// Whether the signature number `at` of a message is that of `key`.
pub fn verifies(text: &str, at: usize, key: &PublicKey) -> bool {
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
