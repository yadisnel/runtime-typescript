//! The table against the certificates it describes.

use std::collections::BTreeSet;

use rt_roots::{ROOTS, anchors, limits};

#[test]
fn every_root_is_a_distinct_ca_with_its_fingerprint() {
    let certs = anchors().expect("every root is read");
    assert_eq!(certs.len(), ROOTS.len());
    assert!(certs.len() > 100, "{}", certs.len());
    for (root, cert) in ROOTS.iter().zip(&certs) {
        assert_eq!(cert.der(), root.der(), "{}", root.name);
        assert_eq!(cert.fingerprint_sha256(), root.sha256, "{}", root.name);
        assert!(cert.version != 3 || cert.is_ca(), "{}", root.name);
        assert!(cert.is_self_issued(), "{}", root.name);
    }
    assert_eq!(ROOTS.iter().map(|r| r.sha256).collect::<BTreeSet<_>>().len(), ROOTS.len());
}

#[test]
fn a_known_root_is_there() {
    // ISRG Root X1, https://letsencrypt.org/certificates/
    let x1 = ROOTS.iter().find(|r| r.name == "ISRG Root X1").expect("the root of Let's Encrypt");
    assert_eq!(x1.sha256[..4], [0x96, 0xbc, 0xec, 0x06]);
    assert_eq!((x1.issued_until, x1.permitted_dns), (None, [].as_slice()));
}

#[test]
fn the_limits_name_roots_of_the_table() {
    let limits = limits();
    assert!(!limits.is_empty());
    for limit in &limits {
        let root = ROOTS.iter().find(|r| r.sha256 == limit.anchor).expect("a root of the table");
        assert_eq!(limit.issued_until, root.issued_until);
        assert_eq!(limit.permitted_dns, root.permitted_dns);
        assert!(limit.issued_until.is_some() || !limit.permitted_dns.is_empty());
    }
    // Kamu SM is trusted for the names of Turkey only.
    let kamu = ROOTS.iter().find(|r| r.name.starts_with("TUBITAK")).expect("the root of Kamu SM");
    assert_eq!(kamu.permitted_dns, ["tr"]);
}
