//! crates: rt-x509
//! The certificates, the lists of revoked ones, the requests and the keys of others (032 FR-001): any bytes are read or
//! refused without a panic, and what is read keeps its bytes. The first byte chooses what they are.

use rt_x509::csr::CertificateRequest;
use rt_x509::{Certificate, Crl, PrivateKey, verify_hostname};

/// Reads the input.
pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    match first % 5 {
        0 => {
            let Ok(certificate) = Certificate::from_der(rest) else { return };
            assert_eq!(certificate.der(), rest);
            assert_eq!(Certificate::from_pem_all(&certificate.to_pem()).expect("its own PEM").len(), 1);
            // Whether it is of the host or signs itself, the answer comes without a panic.
            let _ = verify_hostname(&certificate, "a.example");
            let _ = verify_hostname(&certificate, "127.0.0.1");
            let _ = certificate.verify_signed_by(&certificate.public_key);
            let _ = (certificate.must_staple(), certificate.is_ca(), certificate.is_self_issued());
        }
        1 => {
            if let Ok(list) = Crl::from_der(rest) {
                assert_eq!(list.der(), rest);
            }
        }
        2 => {
            if let Ok(request) = CertificateRequest::from_der(rest) {
                assert_eq!(request.der(), rest);
            }
        }
        3 => drop(Certificate::from_pem_all(&String::from_utf8_lossy(rest))),
        _ => drop(PrivateKey::from_pem(&String::from_utf8_lossy(rest), None)),
    }
}
