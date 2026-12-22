//! crates: rt-crypto, rt-std-net, rt-x509
//! The responses of a certificate authority (032 FR-008): any conversation ends in a result without a panic, and every
//! request goes over TLS. Each response is a byte with its status and its headers, a byte with a sixteenth of the length
//! of its body, and its body. After the last one the authority is out of reach.

use std::cell::Cell;
use std::future::ready;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use rt_crypto::ec::NamedCurve;
use rt_std_net::acme::challenges::{Kind, Proof};
use rt_std_net::acme::{AccountKey, Client, Host, Request, Response, Solver};
use rt_x509::PrivateKey;

const STATUSES: [u16; 4] = [200, 201, 400, 429];
/// Two waits of five minutes in steps of one second, and the requests of an order. More is a client that never stops.
const MOST_REQUESTS: usize = 5000;

struct Authority<'a> {
    rest: Cell<&'a [u8]>,
    count: Cell<usize>,
}

impl Authority<'_> {
    fn answer(&self) -> Result<Response, String> {
        self.count.set(self.count.get() + 1);
        assert!(self.count.get() < MOST_REQUESTS);
        let [first, length, rest @ ..] = self.rest.get() else { return Err("closed".into()) };
        let (body, rest) = rest.split_at(rest.len().min(usize::from(*length) * 16));
        self.rest.set(rest);
        let mut headers = Vec::new();
        for (bit, name, value) in [
            (4, "Replay-Nonce", "nonce"),
            (8, "Location", "https://ca.example/1"),
            (16, "Location", "http://ca.example/1"),
            (32, "Retry-After", "0"),
            (64, "Retry-After", "18446744073709551615"),
        ] {
            if first & bit != 0 {
                headers.push((name.to_owned(), value.to_owned()));
            }
        }
        Ok(Response { status: STATUSES[usize::from(first & 3)], headers, body: body.to_vec() })
    }
}

impl Host for &Authority<'_> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, String>> {
        assert!(request.url.starts_with("https://"));
        ready(self.answer())
    }

    fn sleep(&self, time: Duration) -> impl Future<Output = ()> {
        assert!((1..=30).contains(&time.as_secs()));
        ready(())
    }
}

struct Site;

impl Solver for Site {
    fn kinds(&self) -> &[Kind] {
        &[Kind::TlsAlpn01, Kind::Http01]
    }

    fn show(&self, proof: &Proof) -> impl Future<Output = Result<(), String>> {
        assert!(!proof.token.contains(['/', '.']) && proof.authorization.starts_with(&proof.token));
        ready(Ok(()))
    }

    fn hide(&self, _: &Proof) -> impl Future<Output = ()> {
        ready(())
    }
}

/// Reads the input as the responses to the requests of an account and of a certificate.
pub fn fuzz(data: &[u8]) {
    let authority = Authority { rest: Cell::new(data), count: Cell::new(0) };
    let key = || PrivateKey::generate_ec(NamedCurve::P256, &[7; 40]).expect("a key");
    let account = AccountKey::new(key()).expect("an account");
    let talk = async {
        let client = Client::open(&authority, "https://ca.example/", account, None, None).await?;
        client.obtain(&["a.example".to_owned()], &key(), &Site).await
    };
    match pin!(talk).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => assert!(result.is_err_and(|error| !error.to_string().is_empty())),
        Poll::Pending => panic!("nothing wakes it"),
    }
}
