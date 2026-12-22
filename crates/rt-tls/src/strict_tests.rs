//! Limits on what a peer can make a connection do or keep, and the rules of RFC 8446 that need the
//! inside of a connection to be tested.

use rt_x509::Certificate;
use rt_x509::ext::GeneralName;
use rt_x509::generate::{self, CertificateParams};
use rt_x509::{Name, PrivateKey, PublicKey, oid};

use crate::config::{ClientConfig, MAX_TICKET_LEN, Version};
use crate::conn::{Connection, MAX_IDLE_RECORDS, MAX_TICKETS, State};
use crate::kx;
use crate::msgs::{self, Extensions, NewSessionTicket, ServerHello, ext, hs};
use crate::negative_tests::{
    HOST, NOW_MS, client, configs, connected, hrr_ext, local, server_hello, to_client,
};
use crate::record::ContentType;
use crate::suites::{NamedGroup, SignatureScheme};
use crate::{Alert, Error};

fn new_ticket(ticket: Vec<u8>) -> Vec<u8> {
    let t = NewSessionTicket {
        lifetime: 60,
        age_add: 0,
        nonce: vec![],
        ticket,
        extensions: Extensions::default(),
    };
    msgs::unframe(&t.encode()).expect("a message").1.to_vec()
}

#[test]
fn a_client_keeps_only_the_last_tickets() {
    let (mut c, _) = connected();
    c.take_tickets();
    for i in 0..=MAX_TICKETS {
        let id = u8::try_from(i).expect("a byte");
        let r = c.handle_post_handshake(hs::NEW_SESSION_TICKET, &new_ticket(vec![id]));
        assert_eq!(r, Ok(()));
    }
    let kept = c.take_tickets();
    assert_eq!(kept.len(), MAX_TICKETS);
    assert_eq!(kept[0].ticket, [1]);
}

#[test]
fn a_ticket_too_long_for_a_hello_is_not_kept() {
    let (mut c, _) = connected();
    c.take_tickets();
    for (len, kept) in [(MAX_TICKET_LEN, 1), (MAX_TICKET_LEN + 1, 0), (0xffff, 0)] {
        let body = new_ticket(vec![7; len]);
        assert_eq!(c.handle_post_handshake(hs::NEW_SESSION_TICKET, &body), Ok(()));
        let mut tickets = c.take_tickets();
        assert_eq!(tickets.len(), kept, "{len}");
        // One given by the caller does not go either.
        if let Some(mut t) = tickets.pop() {
            t.ticket = vec![7; 0xffff];
            let (cc, _) = configs();
            let next = Connection::client(cc, Some(HOST), NOW_MS, &[4; 48], Some(t));
            assert!(next.expect("a client").offered_ticket.is_none());
        }
    }
}

#[test]
fn a_retry_with_only_a_cookie_is_answered_with_the_same_share() {
    let (cc, _) = configs();
    let only_cookie = |cookie: &[u8]| {
        let mut e = hrr_ext(NamedGroup::X25519.code(), Some(cookie));
        e.0.retain(|(t, _)| *t != ext::KEY_SHARE);
        e
    };
    let mut c = client(&cc);
    let share = c.ephemerals[0].public();
    c.take_output();
    let body = server_hello(&c, msgs::HRR_RANDOM, only_cookie(b"ck"));
    assert_eq!(to_client(&mut c, hs::SERVER_HELLO, &body), Ok(()));
    let out = c.take_output();
    assert!(out.windows(share.len()).any(|w| w == share));
    assert!(out.windows(4).any(|w| w == [0, 2, b'c', b'k']));
    // Neither a group nor a cookie: the hello would not change (RFC 8446, 4.1.4).
    let mut e = Extensions::default();
    e.push(ext::SUPPORTED_VERSIONS, vec![3, 4]);
    let mut c = client(&cc);
    let body = server_hello(&c, msgs::HRR_RANDOM, e);
    assert_eq!(to_client(&mut c, hs::SERVER_HELLO, &body), local(Alert::IllegalParameter));
    // An empty cookie, and one that does not fit in the answer.
    for (cookie, alert) in
        [(vec![], Alert::DecodeError), (vec![1; 0xfff0], Alert::IllegalParameter)]
    {
        let mut c = client(&cc);
        let body = server_hello(&c, msgs::HRR_RANDOM, only_cookie(&cookie));
        assert_eq!(to_client(&mut c, hs::SERVER_HELLO, &body), local(alert));
    }
}

#[test]
fn both_downgrade_sentinels_are_refused() {
    let (cc, _) = configs();
    let cc = std::sync::Arc::new(ClientConfig { min_version: Version::Tls12, ..(*cc).clone() });
    for last in [0, 1] {
        let mut random = [0x44, 0x4f, 0x57, 0x4e, 0x47, 0x52, 0x44, last].repeat(4);
        random[..24].fill(9);
        let sh = ServerHello {
            random: random.try_into().expect("32 bytes"),
            session_id: Vec::new(),
            suite: cc.tls12_suites[0].code(),
            extensions: {
                let mut e = Extensions::default();
                e.push(crate::tls12::ext::RENEGOTIATION_INFO, vec![0]);
                e
            },
        };
        let body = msgs::unframe(&sh.encode()).expect("a message").1.to_vec();
        let r = to_client(&mut client(&cc), hs::SERVER_HELLO, &body);
        assert_eq!(r, local(Alert::IllegalParameter), "{last}");
    }
}

#[test]
fn a_change_cipher_spec_before_the_first_hello_is_refused() {
    let (_, sc) = configs();
    let mut s = Connection::server(sc, NOW_MS, &[5; 48]);
    assert_eq!(s.feed(&[20, 3, 3, 0, 1, 1]), local(Alert::UnexpectedMessage));
}

#[test]
fn what_follows_close_notify_is_ignored() {
    let (mut c, mut s) = connected();
    s.write(b"last").expect("a write");
    s.close().expect("a close");
    let mut bytes = s.take_output();
    s.records.write(ContentType::ApplicationData, b"late", &mut bytes).expect("a record");
    assert_eq!(c.feed(&bytes), Ok(()));
    assert_eq!(c.feed(&[0xff; 100]), Ok(()));
    assert_eq!(c.read(), b"last");
    assert!(c.peer_closed() && !c.is_failed());
    // This side can still write what it has left.
    assert_eq!(c.write(b"answer"), Ok(()));
}

/// Records of the server that move nothing forward, `count` of each kind.
fn idle(s: &mut Connection, kind: u8, count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..count {
        match kind {
            0 => {
                s.key_update(false).expect("an update");
                out.extend(s.take_output());
            }
            1 => s.records.write(ContentType::Alert, &[1, 90], &mut out).expect("a record"),
            _ => {
                let w = s.records.write.as_mut().expect("keys");
                w.seal(ContentType::ApplicationData, &[], &mut out).expect("a record");
            }
        }
    }
    out
}

#[test]
fn a_peer_cannot_send_records_that_carry_nothing_for_ever() {
    for kind in 0..3 {
        let (mut c, mut s) = connected();
        let half = MAX_IDLE_RECORDS / 2;
        // Data in between starts the count again.
        for _ in 0..4 {
            assert_eq!(c.feed(&idle(&mut s, kind, half)), Ok(()), "{kind}");
            s.write(b"x").expect("a write");
            assert_eq!(c.feed(&s.take_output()), Ok(()), "{kind}");
        }
        let r = c.feed(&idle(&mut s, kind, MAX_IDLE_RECORDS + 1));
        assert_eq!(r, local(Alert::UnexpectedMessage), "{kind}");
    }
}

#[test]
fn one_answer_waits_for_all_the_key_updates_asked_for() {
    let (mut c, mut s) = connected();
    s.take_output();
    for _ in 0..5 {
        s.key_update(true).expect("an update");
    }
    assert_eq!(c.feed(&s.take_output()), Ok(()));
    let answer = c.take_output();
    assert_eq!(answer.len(), 5 + 5 + 1 + 16);
    c.write(b"next").expect("a write");
    let mut bytes = answer;
    bytes.extend(c.take_output());
    assert_eq!(s.feed(&bytes), Ok(()));
    assert_eq!(s.read(), b"next");
}

#[test]
fn the_write_key_changes_before_its_limit() {
    let (mut c, mut s) = connected();
    let limit = crate::record::MAX_RECORDS_PER_KEY;
    c.records.write.as_mut().expect("keys").seq = limit - 1;
    s.records.read.as_mut().expect("keys").seq = limit - 1;
    let data = vec![5; 3 * crate::record::MAX_PLAINTEXT];
    c.write(&data).expect("a write");
    assert_eq!(c.records.write.as_ref().expect("keys").seq, 2);
    assert_eq!(s.feed(&c.take_output()), Ok(()));
    assert_eq!(s.read(), data);
}

#[test]
fn a_connection_keeps_nothing_of_its_handshake() {
    let (c, s) = connected();
    for side in [&c, &s] {
        assert_eq!(side.state, State::Connected);
        assert_eq!(side.transcript.capacity(), 0);
        assert!(side.sent_hello.is_none() && side.schedule.is_none());
        assert!(side.hs_secrets.is_none() && side.ephemerals.is_empty());
        assert!(side.offered_ticket.is_none() && side.cert_request.is_none());
    }
}

/// A certificate for `key`, as RSASSA-PSS or as plain RSA.
fn rsa_leaf(key: &PrivateKey, pss: bool) -> Certificate {
    let public = match key.public_key() {
        PublicKey::Rsa(k) if pss => PublicKey::RsaPss { key: k, limits: None },
        k => k,
    };
    let ca_key = PrivateKey::ed25519(&[1; 32]);
    let name = |cn| Name::build(&[(oid::COMMON_NAME, cn)]);
    let mut p = CertificateParams::node([1; 16], name("CA"), 0, 1 << 32);
    p.ca = Some(None);
    let ca = generate::self_signed(&p, &ca_key).expect("a CA");
    let mut p = CertificateParams::node([2; 16], name("x"), 0, 1 << 32);
    p.alt_names = vec![GeneralName::Dns("x".into())];
    generate::issue(&p, &public, &ca, &ca_key).expect("a certificate")
}

#[test]
fn a_pss_scheme_goes_with_its_kind_of_key() {
    let pem = include_str!("../../rt-x509/tests/data/openssl/rsa-pkcs8.pem");
    let key = PrivateKey::from_pem(pem, None).expect("a key");
    let sig = kx::sign(&key, SignatureScheme::RsaPssRsaeSha256, b"m", &[3; 64]).expect("signed");
    let (rsae, pss) = (0x0804, 0x0809);
    for (restricted, fits, other) in [(false, rsae, pss), (true, pss, rsae)] {
        let leaf = rsa_leaf(&key, restricted);
        let tls13 = |s| kx::verify(&leaf, s, &SignatureScheme::HANDSHAKE, b"m", &sig);
        let tls12 = |s| crate::tls12::verify(&leaf, s, &crate::tls12::SCHEMES, b"m", &sig);
        assert_eq!((tls13(fits), tls12(fits)), (Ok(()), Ok(())), "{restricted}");
        let refused = Err(Error::Local(Alert::IllegalParameter));
        assert_eq!((tls13(other), tls12(other)), (refused, refused), "{restricted}");
    }
}

#[test]
fn a_name_or_a_protocol_that_cannot_be_sent_is_an_error() {
    let (cc, _) = configs();
    let open = |cc: ClientConfig, name| {
        Connection::client(std::sync::Arc::new(cc), Some(name), NOW_MS, &[4; 48], None).err()
    };
    let internal = Some(Error::Local(Alert::InternalError));
    for name in ["", ".", "caf\u{e9}.test"] {
        assert_eq!(open((*cc).clone(), name), internal, "{name}");
    }
    for alpn in [vec![vec![]], vec![vec![b'a'; 256]], vec![vec![b'a'; 255]; 300]] {
        assert_eq!(open(ClientConfig { alpn, ..(*cc).clone() }, HOST), internal);
    }
}
