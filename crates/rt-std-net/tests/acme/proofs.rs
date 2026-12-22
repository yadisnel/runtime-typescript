//! The key of an account and what the server of a domain shows.

use rt_random::Source;
use rt_std_crypto::random::Pool;
use rt_std_net::acme::challenges::{Kind, Proof, answer};
use rt_std_net::acme::{AccountKey, Error};
use rt_x509::ext::GeneralName;
use rt_x509::{Certificate, PrivateKey, der};

use crate::authority::pool;

fn proof(kind: Kind, token: &str) -> Proof {
    Proof { kind, domain: "shop.example".into(), token: token.into(), authorization: format!("{token}.thumbprint") }
}

/// The key of RFC 7515, appendix A.3.
fn known_key() -> AccountKey {
    let d = crate::authority::bytes("jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI");
    let key = rt_crypto::ec::EcPrivateKey::from_bytes(rt_crypto::ec::NamedCurve::P256, &d).expect("a key");
    AccountKey::new(PrivateKey::Ec(key)).expect("a key of P-256")
}

#[test]
fn the_authorization_has_the_thumbprint_of_the_key() {
    // The SHA-256 of `{"crv":"P-256","kty":"EC","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU",
    // "y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0"}`, from Python.
    assert_eq!(known_key().authorization("token"), "token.oKIywvGUpTVTyxMQ3bwIIeQUudfr_CkLMjCE19ECD-U");
}

#[test]
fn a_key_comes_back_from_pem_and_only_p_256_is_taken() {
    let key = known_key();
    let pem = key.to_pem();
    let read = AccountKey::from_pem(std::str::from_utf8(&pem).expect("PEM")).expect("the same key");
    assert_eq!(read.authorization("token"), key.authorization("token"));
    assert_eq!(AccountKey::from_pem("no key").unwrap_err(), Error::Key);
    assert_eq!(AccountKey::new(PrivateKey::ed25519(&[1; 32])).unwrap_err(), Error::Key);
    let long = PrivateKey::generate_ec(rt_crypto::ec::NamedCurve::P384, &[1; 56]).expect("a key");
    assert_eq!(AccountKey::new(long).unwrap_err(), Error::Key);
}

#[test]
fn only_the_token_of_a_proof_has_an_answer() {
    let proofs = [proof(Kind::TlsAlpn01, "one"), proof(Kind::Http01, "two")];
    assert_eq!(answer("/.well-known/acme-challenge/two", &proofs), Some("two.thumbprint"));
    for path in ["/.well-known/acme-challenge/one", "/.well-known/acme-challenge/", "/two", "two", ""] {
        assert_eq!(answer(path, &proofs), None, "{path}");
    }
}

#[test]
fn the_certificate_of_a_proof_has_the_domain_and_the_digest() {
    let proof = proof(Kind::TlsAlpn01, "one");
    let (certificate, key) = proof.certificate(1_800_000_000, &mut pool()).expect("a certificate");
    let certificate = Certificate::from_der(certificate.der()).expect("the same certificate");
    assert_eq!(certificate.public_key, key.public_key());
    assert_eq!(certificate.verify_signed_by(&key.public_key()), Ok(()));
    assert_eq!(certificate.subject_alt_names, [GeneralName::Dns("shop.example".into())]);
    assert!(certificate.not_before < 1_800_000_000 && certificate.not_after > 1_800_000_000);
    // 1.3.6.1.5.5.7.1.31, critical, with an OCTET STRING inside (RFC 8737, section 3).
    let extension = certificate.extension(&[43, 6, 1, 5, 5, 7, 1, 31]).expect("the extension of the proof");
    assert!(extension.critical);
    assert_eq!(extension.value, der::octets(&rt_crypto::sha256(b"one.thumbprint")));
}

#[test]
fn without_random_bytes_there_are_no_keys() {
    let mut empty = Pool::over(Source::from_call(|_| Err(std::io::ErrorKind::PermissionDenied.into())));
    assert_eq!(AccountKey::generate(&mut empty).unwrap_err(), Error::Key);
    assert_eq!(proof(Kind::TlsAlpn01, "one").certificate(0, &mut empty).unwrap_err(), Error::Key);
}

#[test]
fn every_error_has_its_text() {
    let texts = [Error::Response("is not JSON"), Error::ExternalAccount, Error::TimedOut, Error::Key]
        .map(|error| error.to_string());
    assert_eq!(texts[0], "a response of the certificate authority is not JSON");
    assert_eq!(texts[1], "the certificate authority needs the account of a customer");
    assert_eq!(texts[2], "the certificate authority did not finish in time");
    assert_eq!(texts[3], "the key is not one of ECDSA with P-256");
    let error = Error::Domain { domain: "a.example".into(), detail: "no".into() };
    assert_eq!(error.to_string(), "a.example was not validated: no");
}
