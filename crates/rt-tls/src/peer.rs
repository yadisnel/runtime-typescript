//! What a connection checks of its peer: the certificate path, of a handshake and of a ticket, the stapled OCSP
//! response and `CertificateVerify`.

use std::borrow::Cow;

use rt_x509::ext::key_usage;
use rt_x509::ocsp::{self, CertId, Status};
use rt_x509::{Certificate, Purpose, VerifyOptions, verify_chain};

use crate::codec::Reader;
use crate::config::{OcspPolicy, Trust};
use crate::conn::{Connection, OCSP_STATUS_TYPE, Role};
use crate::msgs;
use crate::suites::SignatureScheme;
use crate::{Alert, Error};

/// The path of `certs`, leaf first, to an anchor of `trust` at `now_ms`: the certificates that validate the leaf,
/// the anchor included, and none of the others that `certs` holds.
///
/// # Errors
///
/// [`Error::Local`] with [`Alert::DecodeError`] without certificates, and [`Error::Certificate`] when no path
/// validates or the leaf's key may not sign.
pub(crate) fn verify_path(
    trust: &Trust,
    certs: &[Certificate],
    purpose: Purpose,
    now_ms: i64,
) -> Result<Vec<Certificate>, Error> {
    let (leaf, rest) = certs.split_first().ok_or(Error::Local(Alert::DecodeError))?;
    if trust.is_unchecked {
        return Ok(certs.to_vec());
    }
    let opts = VerifyOptions {
        purpose,
        crls: &trust.crls,
        crl_check: trust.crl_check,
        anchor_limits: &trust.limits,
        ..VerifyOptions::new(now_ms.div_euclid(1000))
    };
    let mut anchors = Cow::Borrowed(trust.anchors.as_slice());
    if let Some(pin) = &trust.pinned {
        let pinned = rest.iter().filter(|c| rt_crypto::sha256(c.der()) == *pin);
        anchors.to_mut().extend(pinned.cloned());
    }
    let path = verify_chain(leaf, rest, &anchors, &opts).map_err(Error::Certificate)?;
    // The peer proves its identity with a signature (RFC 8446, 4.4.2.2; RFC 8422, 5.3).
    if leaf.key_usage.is_some_and(|usage| usage & key_usage::DIGITAL_SIGNATURE == 0) {
        return Err(Error::Certificate(rt_x509::Error::KeyUsage));
    }
    Ok(path.into_iter().cloned().collect())
}

/// Checks that the certificate of the server, the first of `certs`, is for `name`, unless `trust` checks nothing.
///
/// # Errors
///
/// [`Error::Certificate`] when it is for other names.
pub(crate) fn has_name(
    trust: &Trust,
    certs: &[Certificate],
    name: Option<&str>,
) -> Result<(), Error> {
    match (name, certs.first()) {
        (Some(name), Some(leaf)) if !trust.is_unchecked => {
            rt_x509::verify_hostname(leaf, name).map_err(Error::Certificate)
        }
        _ => Ok(()),
    }
}

/// Whether the server of `chain`, leaf first, must have stapled a response that says good.
pub(crate) fn needs_staple(policy: OcspPolicy, chain: &[Certificate]) -> bool {
    match policy {
        OcspPolicy::Off => false,
        OcspPolicy::WhenStapled => chain.first().is_some_and(Certificate::must_staple),
        OcspPolicy::Required => true,
    }
}

impl Connection {
    fn trust(&self) -> &Trust {
        match &self.role {
            Role::Client(c) => &c.trust,
            Role::Server(s) => &s.trust,
        }
    }

    /// Validates a peer chain from a Certificate message and keeps its path.
    pub(crate) fn validate_chain(
        &mut self,
        entries: &[msgs::CertEntry],
        purpose: Purpose,
    ) -> Result<(), Error> {
        let certs: Vec<Certificate> = entries
            .iter()
            .map(|e| Certificate::from_der(&e.der))
            .collect::<Result<_, _>>()
            .map_err(|_| Error::Local(Alert::BadCertificate))?;
        let path = verify_path(self.trust(), &certs, purpose, self.now_ms)?;
        if let Role::Client(client) = &self.role {
            has_name(&client.trust, &certs, self.server_name.as_deref())?;
        }
        self.peer_chain = path;
        Ok(())
    }

    /// Checks an OCSP response the server stapled (`CertificateStatus`: status type ocsp and the
    /// response) for the validated leaf: a revoked certificate fails the handshake, an answer that
    /// does not check is `bad_certificate_status_response`, and `unknown` counts as no answer.
    pub(crate) fn check_staple(&mut self, status: &[u8]) -> Result<(), Error> {
        let bad = Error::Local(Alert::BadCertificateStatusResponse);
        let mut r = Reader::new(status);
        if r.u8()? != OCSP_STATUS_TYPE {
            return Err(bad);
        }
        let response = r.vec24()?;
        r.finish()?;
        let leaf = self.peer_chain.first().ok_or(Error::Local(Alert::InternalError))?;
        // A leaf that is itself an anchor has a path of one certificate.
        let signed_leaf = |a: &&Certificate| leaf.verify_signed_by(&a.public_key).is_ok();
        let issuer = self
            .peer_chain
            .get(1)
            .or_else(|| self.trust().anchors.iter().find(signed_leaf))
            .ok_or(bad)?;
        let id = CertId::new(leaf, issuer).map_err(|_| bad)?;
        match ocsp::check(response, &id, issuer, self.now_ms.div_euclid(1000)) {
            Ok(c) => {
                match c.status {
                    Status::Good => self.good_until = Some(c.current_until()),
                    Status::Unknown => {}
                    Status::Revoked(_) => {
                        return Err(Error::Certificate(rt_x509::Error::Revoked));
                    }
                }
                Ok(())
            }
            Err(_) => Err(bad),
        }
    }

    /// Fails when the client or the certificate requires a stapled response that says good and none came.
    pub(crate) fn require_staple(&self) -> Result<(), Error> {
        let Role::Client(cfg) = &self.role else { return Ok(()) };
        if self.good_until.is_none() && needs_staple(cfg.ocsp, &self.peer_chain) {
            return Err(Error::StapleRequired);
        }
        Ok(())
    }

    /// Checks a `CertificateVerify` from the peer.
    pub(crate) fn check_cert_verify(
        &mut self,
        body: &[u8],
        offered: &[SignatureScheme],
        server: bool,
    ) -> Result<(), Error> {
        let cv = msgs::CertificateVerify::parse(body)?;
        let content = crate::kx::verify_content(server, &self.transcript_hash()?);
        let leaf = self.peer_chain.first().ok_or(Error::Local(Alert::InternalError))?;
        crate::kx::verify(leaf, cv.scheme, offered, &content, &cv.signature)
    }
}
