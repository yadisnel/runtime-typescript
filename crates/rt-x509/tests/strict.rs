//! What path validation, revocation and the parsers must refuse although an attacker writes the certificates: work
//! that grows with the number of paths, names a constraint cannot compare, and responses signed by an expired
//! responder.

use rt_crypto::HashAlgorithm;
use rt_x509::der::{self, tag};
use rt_x509::ext::{self, Extension, GeneralName};
use rt_x509::generate::{self, CertificateParams, SERIAL_LEN};
use rt_x509::ocsp::{self, CertId, Status};
use rt_x509::{
    AnchorLimits, Certificate, Crl, Error, Name, PolicySettings, PrivateKey, PublicKey, Purpose,
    SignatureAlgorithm, VerifyOptions, oid, time, verify_chain,
};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;
const ANY_POLICY_FREE: [&[u8]; 2] = [&[0x2a, 0x03, 0x01], &[0x2a, 0x03, 0x02]];

fn key(seed: u8) -> PrivateKey {
    PrivateKey::ed25519(&[seed; 32])
}

fn name(cn: &str) -> Name {
    Name::build(&[(oid::COMMON_NAME, cn)])
}

fn params(serial: u8, cn: &str, ca: bool) -> CertificateParams {
    CertificateParams {
        ca: ca.then_some(None),
        ext_key_usage: Vec::new(),
        ..CertificateParams::node([serial; SERIAL_LEN], name(cn), NOW - DAY, NOW + DAY)
    }
}

fn root() -> (Certificate, PrivateKey) {
    let k = key(1);
    (generate::self_signed(&params(1, "root", true), &k).expect("a valid root"), k)
}

/// A CA under the root with these extensions, and its key.
fn ca_with(extra: Vec<Extension>) -> (Certificate, Certificate, PrivateKey) {
    let (root, root_key) = root();
    let k = key(2);
    let p = CertificateParams { extra, ..params(2, "ca", true) };
    let ca = generate::issue(&p, &k.public_key(), &root, &root_key).expect("a valid CA");
    (root, ca, k)
}

fn leaf(ca: &Certificate, k: &PrivateKey, alt_names: Vec<GeneralName>) -> Certificate {
    let p = CertificateParams { alt_names, ..params(3, "leaf", false) };
    generate::issue(&p, &key(3).public_key(), ca, k).expect("a valid leaf")
}

fn verify(leaf: &Certificate, mid: &[Certificate], root: &Certificate) -> Result<(), Error> {
    let opts = VerifyOptions::new(NOW);
    verify_chain(leaf, mid, std::slice::from_ref(root), &opts).map(|_| ())
}

fn subtrees(n: u8, names: &[GeneralName]) -> Vec<u8> {
    let all: Vec<Vec<u8>> = names.iter().map(|g| der::sequence(&[&g.to_der()])).collect();
    let parts: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    der::constructed(tag::context(n), &parts)
}

fn constraint(encoded: &[u8]) -> Vec<Extension> {
    vec![Extension {
        oid: oid::NAME_CONSTRAINTS.to_vec(),
        critical: true,
        value: der::sequence(&[encoded]),
    }]
}

/// The result for a leaf with `san` under a CA that excludes `excluded`.
fn excluding(excluded: GeneralName, san: GeneralName) -> Result<(), Error> {
    let (root, ca, k) = ca_with(constraint(&subtrees(1, &[excluded])));
    let leaf = leaf(&ca, &k, vec![san]);
    verify(&leaf, &[ca], &root)
}

fn features(ids: &[u64]) -> Vec<Extension> {
    let all: Vec<Vec<u8>> = ids.iter().map(|&i| der::small_integer(i)).collect();
    let parts: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    vec![Extension {
        oid: oid::TLS_FEATURE.to_vec(),
        critical: false,
        value: der::sequence(&parts),
    }]
}

#[test]
fn a_certificate_has_the_tls_features_that_its_ca_asks_for() {
    let (root, ca, k) = ca_with(features(&[5, 17]));
    for (own, expected) in [
        (vec![5, 17], Ok(())),
        (vec![17, 23, 5], Ok(())),
        (vec![5], Err(Error::TlsFeature)),
        (vec![], Err(Error::TlsFeature)),
    ] {
        let p = CertificateParams { extra: features(&own), ..params(3, "leaf", false) };
        let leaf = generate::issue(&p, &key(3).public_key(), &ca, &k).expect("a valid leaf");
        assert_eq!(leaf.tls_features, own);
        assert_eq!(leaf.must_staple(), own.contains(&5));
        assert_eq!(verify(&leaf, std::slice::from_ref(&ca), &root), expected, "{own:?}");
    }
}

#[test]
fn a_malformed_tls_feature_extension_is_refused() {
    let negative = der::sequence(&[&der::tlv(tag::INTEGER, &[0xff])]);
    let cut = [0x30, 0x03, 0x02, 0x02, 0x05];
    for bad in [&[][..], &[0x02, 0x01, 0x05], &negative, &cut, &[0x30, 0x02, 0x05, 0x00]] {
        assert_eq!(ext::parse_tls_features(bad), Err(Error::Der), "{bad:x?}");
    }
    assert_eq!(ext::parse_tls_features(&[0x30, 0x00]), Ok(vec![]));
}

/// The result for a leaf with `san` under a CA that permits only `permitted`.
fn permitting(permitted: GeneralName, san: GeneralName) -> Result<(), Error> {
    let (root, ca, k) = ca_with(constraint(&subtrees(0, &[permitted])));
    let leaf = leaf(&ca, &k, vec![san]);
    verify(&leaf, &[ca], &root)
}

fn dns(s: &str) -> GeneralName {
    GeneralName::Dns(s.into())
}

fn uri(s: &str) -> GeneralName {
    GeneralName::Uri(s.into())
}

fn email(s: &str) -> GeneralName {
    GeneralName::Email(s.into())
}

#[test]
fn cross_signed_intermediates_do_not_multiply_the_work() {
    // Thirty CAs with one name and one key: each may have issued every other, which makes 30! orders to try.
    let (root, _) = root();
    let k = key(9);
    let first = generate::self_signed(&params(10, "same", true), &k).expect("a valid CA");
    let mid: Vec<Certificate> = (0..30)
        .map(|i| {
            generate::issue(&params(20 + i, "same", true), &k.public_key(), &first, &k)
                .expect("a valid CA")
        })
        .collect();
    let leaf = leaf(&first, &k, Vec::new());
    assert_eq!(verify(&leaf, &mid, &root), Err(Error::TooMuchWork));
}

#[test]
fn a_chain_out_of_order_with_spare_certificates_is_found() {
    let (root, ca, k) = ca_with(Vec::new());
    let sub_key = key(4);
    let sub =
        generate::issue(&params(4, "sub", true), &sub_key.public_key(), &ca, &k).expect("a CA");
    let leaf = leaf(&sub, &sub_key, Vec::new());
    let other = generate::self_signed(&params(5, "other", true), &key(5)).expect("a CA");
    assert_eq!(verify(&leaf, &[other, ca, sub], &root), Ok(()));
}

#[test]
fn an_intermediate_that_did_not_sign_is_not_followed() {
    let (root, ca, k) = ca_with(Vec::new());
    let leaf = leaf(&ca, &k, Vec::new());
    // The same name as the CA and another key, without a key identifier that gives it away.
    let fake_key = key(7);
    let fake = generate::self_signed(&params(7, "ca", true), &fake_key).expect("a CA");
    assert_eq!(verify(&leaf, &[fake.clone(), ca], &root), Ok(()));
    assert!(verify(&leaf, &[fake], &root).is_err());
}

#[test]
fn a_wildcard_does_not_escape_an_excluded_host() {
    assert_eq!(
        excluding(dns("secret.example.com"), dns("*.example.com")),
        Err(Error::NameConstraints)
    );
    assert_eq!(
        excluding(dns(".secret.example.com"), dns("*.secret.example.com")),
        Err(Error::NameConstraints)
    );
    assert_eq!(excluding(dns("a.b.example.com"), dns("*.example.com")), Ok(()));
    assert_eq!(excluding(dns("secret.example.org"), dns("*.example.com")), Ok(()));
    // The wildcard is not inside a permitted host it only partly covers.
    assert_eq!(
        permitting(dns("one.example.com"), dns("*.example.com")),
        Err(Error::NameConstraints)
    );
    assert_eq!(permitting(dns("example.com"), dns("*.example.com")), Ok(()));
}

#[test]
fn a_name_that_cannot_be_compared_fails_a_constraint_on_its_form() {
    let registered = |b: u8| GeneralName::Other(0x88, vec![0x2a, b]);
    assert_eq!(excluding(registered(3), registered(3)), Err(Error::NameConstraints));
    assert_eq!(permitting(registered(3), registered(3)), Err(Error::NameConstraints));
    assert_eq!(excluding(registered(3), dns("example.com")), Ok(()));
    // A URI without a host, or whose host is an address (RFC 5280, 4.2.1.10).
    for san in ["urn:isbn:0451450523", "https://192.0.2.1/x", "https://[2001:db8::1]/x"] {
        assert_eq!(excluding(uri("example.com"), uri(san)), Err(Error::NameConstraints), "{san}");
        assert_eq!(permitting(uri("example.com"), uri(san)), Err(Error::NameConstraints), "{san}");
    }
    assert_eq!(excluding(uri("example.com"), uri("https://other.com/x")), Ok(()));
    assert_eq!(permitting(uri("example.com"), uri("https://example.com:8/x")), Ok(()));
}

/// A name with one attribute, whose value may break the rules of its type.
fn odd_name(attribute: &[u8], tag: u8, value: &[u8]) -> Name {
    let pair = der::sequence(&[&der::object_id(attribute), &der::tlv(tag, value)]);
    let set = der::constructed(tag::SET, &[&pair]);
    Name::from_der(&der::sequence(&[&set])).expect("a name")
}

/// Verifies a certificate of `subject` whose CA has `subtree`, excluded or permitted.
fn verify_subject(is_excluded: bool, subtree: GeneralName, subject: Name) -> Result<(), Error> {
    let (root, ca, k) = ca_with(constraint(&subtrees(u8::from(is_excluded), &[subtree])));
    let p = CertificateParams { subject, ..params(3, "leaf", false) };
    let leaf = generate::issue(&p, &key(3).public_key(), &ca, &k).expect("a valid leaf");
    verify(&leaf, &[ca], &root)
}

#[test]
fn a_subject_with_an_unreadable_text_does_not_escape_a_constraint() {
    // A PrintableString has no `&`, and other readers show the name that the CA excludes.
    let company = |value: &str| Name::build(&[(oid::ORGANIZATION, value)]);
    let odd = odd_name(oid::ORGANIZATION, tag::PRINTABLE_STRING, b"AT&T");
    for is_excluded in [true, false] {
        let subtree = GeneralName::Directory(company("AT&T"));
        assert_eq!(verify_subject(is_excluded, subtree, odd.clone()), Err(Error::NameConstraints));
    }
    let excluded = || GeneralName::Directory(company("AT&T"));
    assert_eq!(verify_subject(true, excluded(), company("Other")), Ok(()));
    // Another attribute is not the one of the constraint, whatever its value is.
    let place = odd_name(oid::LOCALITY, tag::PRINTABLE_STRING, b"A&B");
    assert_eq!(verify_subject(true, excluded(), place), Ok(()));
    // An address in the subject that is not ASCII.
    let address = odd_name(oid::EMAIL_ADDRESS, tag::IA5_STRING, b"\xe9@example.com");
    for is_excluded in [true, false] {
        let result = verify_subject(is_excluded, email("example.com"), address.clone());
        assert_eq!(result, Err(Error::NameConstraints));
    }
    assert_eq!(verify_subject(true, dns("example.com"), address), Ok(()));
}

#[test]
fn an_empty_constraint_covers_every_name_of_its_form() {
    assert_eq!(excluding(email(""), email("a@example.com")), Err(Error::NameConstraints));
    assert_eq!(excluding(uri(""), uri("https://example.com")), Err(Error::NameConstraints));
    assert_eq!(excluding(dns(""), dns("example.com")), Err(Error::NameConstraints));
    assert_eq!(permitting(email(""), email("a@example.com")), Ok(()));
}

#[test]
fn addresses_of_a_wrong_length_are_malformed() {
    let (root, root_key) = root();
    let issue = |p: &CertificateParams| {
        generate::issue(p, &key(3).public_key(), &root, &root_key).map(|_| ())
    };
    for n in [0usize, 3, 5, 8, 15, 17, 32] {
        let alt_names = vec![GeneralName::Ip(vec![1; n])];
        let p = CertificateParams { alt_names, ..params(3, "leaf", false) };
        assert_eq!(issue(&p), Err(Error::Der), "{n}");
    }
    for bytes in [vec![1; 4], vec![1; 7], vec![1; 16], vec![10, 0, 0, 0, 255, 0, 255, 0]] {
        let extra = constraint(&subtrees(1, &[GeneralName::Ip(bytes.clone())]));
        let p = CertificateParams { extra, ..params(3, "ca", true) };
        assert_eq!(issue(&p), Err(Error::Der), "{bytes:?}");
    }
    for bytes in [vec![10, 0, 0, 0, 255, 0, 0, 0], vec![0; 32]] {
        let extra = constraint(&subtrees(1, &[GeneralName::Ip(bytes)]));
        assert_eq!(issue(&CertificateParams { extra, ..params(3, "ca", true) }), Ok(()));
    }
}

fn policies() -> Extension {
    let all: Vec<Vec<u8>> =
        ANY_POLICY_FREE.iter().map(|p| der::sequence(&[&der::object_id(p)])).collect();
    let parts: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    Extension {
        oid: oid::CERTIFICATE_POLICIES.to_vec(),
        critical: false,
        value: der::sequence(&parts),
    }
}

fn mappings() -> Extension {
    let mut all = Vec::new();
    for a in ANY_POLICY_FREE {
        for b in ANY_POLICY_FREE {
            all.push(der::sequence(&[&der::object_id(a), &der::object_id(b)]));
        }
    }
    let parts: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    Extension { oid: oid::POLICY_MAPPINGS.to_vec(), critical: false, value: der::sequence(&parts) }
}

#[test]
fn policy_mappings_do_not_multiply_the_tree() {
    // Each CA maps both policies to both, which doubles the nodes at every step (CVE-2023-0464).
    let (root, root_key) = root();
    let (mut issuer, mut issuer_key) = (root.clone(), root_key);
    let mut mid = Vec::new();
    for i in 0..28u8 {
        let k = key(40 + i);
        let p = CertificateParams {
            extra: vec![policies(), mappings()],
            ..params(40 + i, &format!("ca {i}"), true)
        };
        let ca = generate::issue(&p, &k.public_key(), &issuer, &issuer_key).expect("a CA");
        mid.push(ca.clone());
        (issuer, issuer_key) = (ca, k);
    }
    let p = CertificateParams { extra: vec![policies()], ..params(3, "leaf", false) };
    let leaf = generate::issue(&p, &key(3).public_key(), &issuer, &issuer_key).expect("a leaf");
    let opts = VerifyOptions {
        policy: PolicySettings { explicit: true, ..PolicySettings::default() },
        ..VerifyOptions::new(NOW)
    };
    let r = verify_chain(&leaf, &mid, std::slice::from_ref(&root), &opts);
    assert_eq!(r.map(|_| ()), Err(Error::TooMuchWork));
}

#[test]
fn the_entries_of_an_indirect_crl_share_their_issuer() {
    let (ca, k) = root();
    let big: Vec<GeneralName> =
        (0..200).map(|i| dns(&format!("{i}.{}", "a".repeat(200)))).collect();
    let names: Vec<Vec<u8>> = big.iter().map(GeneralName::to_der).collect();
    let parts: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let issuer = Extension {
        oid: oid::CERTIFICATE_ISSUER.to_vec(),
        critical: true,
        value: der::sequence(&parts),
    };
    let date = time::encode(NOW);
    let first =
        der::sequence(&[&der::small_integer(1), &date, &der::sequence(&[&issuer.to_der()])]);
    let mut entries = first;
    for i in 2..2_000 {
        entries.extend(der::sequence(&[&der::small_integer(i), &date]));
    }
    let alg = k.default_algorithm().to_der();
    let tbs = der::sequence(&[
        &der::small_integer(1),
        &alg,
        ca.subject.der(),
        &date,
        &der::tlv(tag::SEQUENCE, &entries),
    ]);
    let sig = k.sign(&tbs).expect("a signature");
    let crl = Crl::from_der(&der::sequence(&[&tbs, &alg, &der::bits(&sig)])).expect("a CRL");
    let shared: Vec<_> = crl.entries.iter().filter_map(|e| e.certificate_issuer.as_ref()).collect();
    assert_eq!(shared.len(), crl.entries.len());
    assert!(shared.windows(2).all(|w| std::sync::Arc::ptr_eq(w[0], w[1])));
}

#[test]
fn a_repeated_attribute_does_not_stand_for_another() {
    let rdn = |values: [&str; 2]| {
        let atv = |v: &str| {
            der::sequence(&[
                &der::object_id(oid::COMMON_NAME),
                &der::tlv(tag::UTF8_STRING, v.as_bytes()),
            ])
        };
        let set = der::constructed(tag::SET, &[&atv(values[0]), &atv(values[1])]);
        Name::from_der(&der::sequence(&[&set])).expect("a name")
    };
    assert_ne!(rdn(["x", "x"]), rdn(["x", "y"]));
    assert_ne!(rdn(["x", "y"]), rdn(["x", "x"]));
    assert_eq!(rdn(["x", "y"]), rdn(["Y", "x"]));
}

/// A response that says the leaf is good, with `alg` and `sign`, and the certificate of its responder.
fn response(id: &CertId, signer: &PrivateKey, cert: Option<&Certificate>) -> Vec<u8> {
    let plain = ocsp::respond(id, Status::Good, NOW - 10, NOW + DAY, signer).expect("a response");
    let Some(cert) = cert else { return plain };
    // The same basic response with the certificate added at its end.
    let mut top = der::Reader::new(der::read_single(&plain, tag::SEQUENCE).expect("DER").value);
    let status = top.read_tlv(tag::ENUMERATED).expect("a status").raw.to_vec();
    let bytes = top.read(tag::context(0)).expect("the bytes");
    let mut b = der::Reader::new(der::read_single(bytes, tag::SEQUENCE).expect("DER").value);
    let kind = b.read_tlv(tag::OID).expect("a type").raw.to_vec();
    let basic = b.read(tag::OCTET_STRING).expect("the response");
    let inner = der::read_single(basic, tag::SEQUENCE).expect("DER").value;
    let certs = der::constructed(tag::context(0), &[&der::sequence(&[cert.der()])]);
    let basic = der::sequence(&[inner, &certs]);
    let bytes = der::sequence(&[&kind, &der::octets(&basic)]);
    der::sequence(&[&status, &der::tlv(tag::context(0), &bytes)])
}

fn responder(ca: &Certificate, k: &PrivateKey, not_after: i64) -> (Certificate, PrivateKey) {
    let rk = key(8);
    let p = CertificateParams {
        not_after,
        ext_key_usage: vec![ocsp::OCSP_SIGNING.to_vec()],
        ..params(8, "responder", false)
    };
    (generate::issue(&p, &rk.public_key(), ca, k).expect("a responder"), rk)
}

#[test]
fn an_expired_responder_does_not_answer() {
    let (ca, k) = root();
    let leaf = leaf(&ca, &k, Vec::new());
    let id = CertId::new(&leaf, &ca).expect("an id");
    let (good, rk) = responder(&ca, &k, NOW + DAY);
    let checked = ocsp::check(&response(&id, &rk, Some(&good)), &id, &ca, NOW).expect("a status");
    assert_eq!(checked.status, Status::Good);
    let (old, rk) = responder(&ca, &k, NOW - 60);
    assert_eq!(
        ocsp::check(&response(&id, &rk, Some(&old)), &id, &ca, NOW),
        Err(Error::BadSignature)
    );
}

#[test]
fn a_responder_that_does_not_answer_is_not_a_revocation() {
    let (ca, k) = root();
    let id = CertId::new(&leaf(&ca, &k, Vec::new()), &ca).expect("an id");
    // malformedRequest, internalError, tryLater, sigRequired and unauthorized.
    for status in [1u8, 2, 3, 5, 6] {
        let r = der::sequence(&[&der::tlv(tag::ENUMERATED, &[status])]);
        assert_eq!(ocsp::check(&r, &id, &ca, NOW), Err(Error::RevocationUnknown), "{status}");
    }
}

#[test]
fn an_ocsp_id_without_the_null_parameters_is_the_same_id() {
    let (ca, k) = root();
    let id = CertId::new(&leaf(&ca, &k, Vec::new()), &ca).expect("an id");
    let good = ocsp::respond(&id, Status::Good, NOW - 10, NOW + DAY, &k).expect("a response");
    assert!(ocsp::check(&good, &id, &ca, NOW).is_ok());
    let single = |alg: &[u8]| {
        let cert_id = der::sequence(&[
            alg,
            &der::octets(&id.issuer_name_hash),
            &der::octets(&id.issuer_key_hash),
            &der::tlv(tag::INTEGER, &id.serial),
        ]);
        let one =
            der::sequence(&[&cert_id, &der::tlv(0x80, &[]), &time::encode_generalized(NOW - 10)]);
        let tbs = der::sequence(&[
            &der::tlv(0xa2, &der::octets(&id.issuer_key_hash)),
            &time::encode_generalized(NOW - 10),
            &der::sequence(&[&one]),
        ]);
        let sig = k.sign(&tbs).expect("a signature");
        let basic = der::sequence(&[&tbs, &k.default_algorithm().to_der(), &der::bits(&sig)]);
        let bytes = der::sequence(&[&der::object_id(ocsp::OCSP_BASIC), &der::octets(&basic)]);
        der::sequence(&[&der::tlv(tag::ENUMERATED, &[0]), &der::tlv(0xa0, &bytes)])
    };
    let bare = der::sequence(&[&der::object_id(oid::SHA1)]);
    assert!(ocsp::check(&single(&bare), &id, &ca, NOW).is_ok());
    let other = der::sequence(&[&der::object_id(oid::SHA256), &der::null()]);
    assert_eq!(ocsp::check(&single(&other), &id, &ca, NOW), Err(Error::UnknownIssuer));
}

#[test]
fn long_lists_are_read_without_comparing_every_pair() {
    // A hundred thousand elements: comparing each with the others takes minutes.
    let digit = |i: u32, at: u32| (i >> (7 * at) & 0x7f) as u8;
    let arcs = |i: u32| vec![0x2a, 0x81, 0x80 | digit(i, 2), 0x80 | digit(i, 1), digit(i, 0)];
    let mut policies = Vec::new();
    let mut extensions = Vec::new();
    for i in 0..100_000 {
        let id = der::object_id(&arcs(i));
        policies.extend(der::sequence(&[&id]));
        extensions.extend(der::sequence(&[&id, &der::octets(&[])]));
    }
    let list = ext::parse_policies(&der::tlv(tag::SEQUENCE, &policies)).expect("policies");
    assert_eq!(list.len(), 100_000);
    assert_eq!(ext::parse_extensions(&extensions).expect("extensions").len(), 100_000);
    let twice = [policies.clone(), der::sequence(&[&der::object_id(&arcs(0))])].concat();
    assert_eq!(ext::parse_policies(&der::tlv(tag::SEQUENCE, &twice)), Err(Error::Der));

    let atv = |i: u32| {
        let value = der::tlv(tag::UTF8_STRING, i.to_string().as_bytes());
        der::sequence(&[&der::object_id(oid::COMMON_NAME), &value])
    };
    let rdn = |order: &mut dyn Iterator<Item = u32>| {
        let set: Vec<u8> = order.flat_map(atv).collect();
        Name::from_der(&der::sequence(&[&der::tlv(tag::SET, &set)])).expect("a name")
    };
    assert_eq!(rdn(&mut (0..100_000)), rdn(&mut (0..100_000).rev()));
}

#[test]
fn a_key_restricted_to_pss_does_not_verify_pkcs1_v1_5() {
    let pem = include_str!("data/openssl/rsa-pkcs8.pem");
    let rsa = PrivateKey::from_pem(pem, None).expect("a key");
    let bits = der::bits(&rsa.public_key().key_bytes());
    let sig = rsa.sign(b"m").expect("a signature");
    let pkcs1 = SignatureAlgorithm::RsaPkcs1(HashAlgorithm::Sha256);
    let pss = |hash, salt_len| SignatureAlgorithm::RsaPss { hash, salt_len };
    let free = PublicKey::from_spki(&der::sequence(&[
        &der::sequence(&[&der::object_id(oid::RSASSA_PSS)]),
        &bits,
    ]))
    .expect("a PSS key");
    assert_eq!(rsa.public_key().verify(pkcs1, b"m", &sig), Ok(()));
    assert_eq!(free.verify(pkcs1, b"m", &sig), Err(Error::InvalidKey));
    assert_eq!(free.verify(pss(HashAlgorithm::Sha256, 32), b"m", &sig), Err(Error::BadSignature));
    let limited = der::sequence(&[&pss(HashAlgorithm::Sha256, 32).to_der(), &bits]);
    let limited = PublicKey::from_spki(&limited).expect("a PSS key");
    for (hash, salt) in [(HashAlgorithm::Sha384, 48), (HashAlgorithm::Sha256, 20)] {
        assert_eq!(limited.verify(pss(hash, salt), b"m", &sig), Err(Error::InvalidKey));
    }
    assert_eq!(
        limited.verify(pss(HashAlgorithm::Sha256, 32), b"m", &sig),
        Err(Error::BadSignature)
    );
    assert_ne!(free, limited);
    assert_ne!(free, rsa.public_key());
    assert_eq!(PublicKey::from_spki(&limited.to_spki()), Ok(limited));
}

#[test]
fn an_rsa_key_is_used_with_its_primes() {
    let pem = include_str!("data/openssl/rsa-pkcs8.pem");
    let pkcs8 = PrivateKey::from_pem(pem, None).expect("a key").to_pkcs8();
    // The same key with the first prime changed: signing would go wrong, so it is refused.
    let mut outer = der::Reader::new(der::read_single(&pkcs8, tag::SEQUENCE).expect("DER").value);
    outer.read(tag::INTEGER).expect("a version");
    outer.read(tag::SEQUENCE).expect("an algorithm");
    let key = outer.read(tag::OCTET_STRING).expect("a key").to_vec();
    let mut fields = der::Reader::new(der::read_single(&key, tag::SEQUENCE).expect("DER").value);
    let mut parts: Vec<Vec<u8>> = Vec::new();
    while !fields.is_empty() {
        parts.push(fields.read_tlv(tag::INTEGER).expect("an integer").raw.to_vec());
    }
    let encode = |parts: &[Vec<u8>]| {
        let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
        der::sequence(&parts)
    };
    assert!(PrivateKey::from_pkcs1(&encode(&parts)).is_ok());
    *parts[4].last_mut().expect("a byte") ^= 2;
    assert_eq!(PrivateKey::from_pkcs1(&encode(&parts)).err(), Some(Error::InvalidKey));
}

#[test]
fn names_and_subtrees_are_compared_up_to_a_limit() {
    let many = |n: usize, suffix: &str| -> Vec<GeneralName> {
        (0..n).map(|i| dns(&format!("{i}.{suffix}"))).collect()
    };
    for (names, result) in [(400, Ok(())), (600, Err(Error::TooMuchWork))] {
        let (root, ca, k) = ca_with(constraint(&subtrees(1, &many(500, "excluded.test"))));
        let leaf = leaf(&ca, &k, many(names, "example.com"));
        assert_eq!(verify(&leaf, &[ca], &root), result, "{names}");
    }
}

#[test]
fn a_certificate_with_too_many_policy_mappings_is_refused() {
    let (root, root_key) = root();
    let pair =
        der::sequence(&[&der::object_id(ANY_POLICY_FREE[0]), &der::object_id(ANY_POLICY_FREE[1])]);
    let value = der::tlv(tag::SEQUENCE, &pair.repeat(1_001));
    let extra =
        vec![policies(), Extension { oid: oid::POLICY_MAPPINGS.to_vec(), critical: false, value }];
    let k = key(2);
    let p = CertificateParams { extra, ..params(2, "ca", true) };
    let ca = generate::issue(&p, &k.public_key(), &root, &root_key).expect("a CA");
    let leaf = leaf(&ca, &k, Vec::new());
    assert_eq!(verify(&leaf, &[ca], &root), Err(Error::TooMuchWork));
}

#[test]
fn a_response_with_critical_extensions_or_many_certificates_is_refused() {
    let (ca, k) = root();
    let id = CertId::new(&leaf(&ca, &k, Vec::new()), &ca).expect("an id");
    let answer = |critical: bool, certificates: usize| {
        let nonce = Extension { oid: vec![0x2a, 0x03], critical, value: vec![4, 1, 7] };
        let extensions = der::tlv(tag::context(1), &der::sequence(&[&nonce.to_der()]));
        let cert_id = der::sequence(&[
            &der::sequence(&[&der::object_id(oid::SHA1), &der::null()]),
            &der::octets(&id.issuer_name_hash),
            &der::octets(&id.issuer_key_hash),
            &der::tlv(tag::INTEGER, &id.serial),
        ]);
        let at = time::encode_generalized(NOW - 10);
        let one = der::sequence(&[&cert_id, &der::tlv(0x80, &[]), &at, &extensions]);
        let by_key = der::tlv(0xa2, &der::octets(&id.issuer_key_hash));
        let tbs = der::sequence(&[&by_key, &at, &der::sequence(&[&one]), &extensions]);
        let sig = der::bits(&k.sign(&tbs).expect("a signature"));
        let certs = der::tlv(tag::SEQUENCE, &ca.der().repeat(certificates));
        let basic = der::sequence(&[
            &tbs,
            &k.default_algorithm().to_der(),
            &sig,
            &der::tlv(tag::context(0), &certs),
        ]);
        let bytes = der::sequence(&[&der::object_id(ocsp::OCSP_BASIC), &der::octets(&basic)]);
        der::sequence(&[&der::tlv(tag::ENUMERATED, &[0]), &der::tlv(0xa0, &bytes)])
    };
    assert_eq!(ocsp::check(&answer(false, 1), &id, &ca, NOW).map(|c| c.status), Ok(Status::Good));
    assert_eq!(ocsp::check(&answer(true, 1), &id, &ca, NOW), Err(Error::UnknownCriticalExtension));
    assert_eq!(ocsp::check(&answer(false, 9), &id, &ca, NOW), Err(Error::TooMuchWork));
}

#[test]
fn what_restricts_the_anchor_restricts_its_path() {
    let k = key(1);
    let anchor = |p: CertificateParams| generate::self_signed(&p, &k).expect("a root");
    let clients = anchor(CertificateParams {
        ext_key_usage: vec![oid::CLIENT_AUTH.to_vec()],
        ..params(1, "root", true)
    });
    let leaf = leaf(&clients, &k, Vec::new());
    let verify = |anchor: &Certificate, purpose| {
        let opts = VerifyOptions { purpose, ..VerifyOptions::new(NOW) };
        verify_chain(&leaf, &[], std::slice::from_ref(anchor), &opts).map(|_| ())
    };
    assert_eq!(verify(&clients, Purpose::ClientAuth), Ok(()));
    assert_eq!(verify(&clients, Purpose::ServerAuth), Err(Error::ExtKeyUsage));
    let unknown = Extension { oid: vec![0x2a, 0x03, 0x09], critical: true, value: der::null() };
    let limited = anchor(CertificateParams { extra: vec![unknown], ..params(1, "root", true) });
    assert_eq!(verify(&limited, Purpose::Any), Err(Error::UnknownCriticalExtension));
}

#[test]
fn the_limits_of_a_root_program_restrict_its_anchor() {
    let (root, k) = root();
    let other = generate::self_signed(&params(1, "root", true), &key(8)).expect("a root");
    let verify = |san: &str, anchor: &Certificate, issued_until, permitted_dns: &[&str]| {
        let limits = [AnchorLimits {
            anchor: anchor.fingerprint_sha256(),
            issued_until,
            permitted_dns: permitted_dns.iter().map(ToString::to_string).collect(),
        }];
        let opts = VerifyOptions { anchor_limits: &limits, ..VerifyOptions::new(NOW) };
        let leaf = leaf(&root, &k, vec![dns(san)]);
        verify_chain(&leaf, &[], std::slice::from_ref(&root), &opts).map(|_| ())
    };
    // The leaf was issued a day before NOW.
    let issued = NOW - DAY;
    assert_eq!(verify("a.test", &root, None, &[]), Ok(()));
    assert_eq!(verify("a.test", &root, Some(issued), &[]), Ok(()));
    assert_eq!(verify("a.test", &root, Some(issued - 1), &[]), Err(Error::UnknownIssuer));
    assert_eq!(verify("a.tr", &root, None, &["tr"]), Ok(()));
    assert_eq!(verify("a.test", &root, None, &["tr"]), Err(Error::NameConstraints));
    // The limits of another anchor do not count.
    assert_eq!(verify("a.test", &other, Some(issued - 1), &["tr"]), Ok(()));
}
