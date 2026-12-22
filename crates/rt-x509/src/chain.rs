//! Certification path building and validation (RFC 5280, section 6): signatures, validity,
//! name chaining, basic constraints and path length, key usage, extended key usage, name
//! constraints, policies, unknown critical extensions and revocation with CRLs (6.3), and the
//! host name check of a server certificate (RFC 6125).
//!
//! What restricts the trust anchor restricts the path, as in OpenSSL: its validity dates, `pathLenConstraint`,
//! `keyUsage`, `extKeyUsage`, `nameConstraints` and unknown critical extensions.

use std::cell::Cell;
use std::rc::Rc;

use crate::Error;
use crate::cert::Certificate;
use crate::constraints::Constraints;
use crate::crl::{Crl, REASON_REMOVE_FROM_CRL};
use crate::ext::{DistributionPoint, GeneralName, key_usage, reasons};
use crate::key::{PublicKey, SignatureAlgorithm};
use crate::oid;
use crate::policy::{self, PolicySettings};
use rt_crypto::HashAlgorithm;

/// Default longest path, certificates included.
pub const DEFAULT_MAX_DEPTH: usize = 32;
/// Most signatures checked for one certificate. The peer chooses the certificates the path is built from, and with
/// CAs that sign each other the number of paths grows with the factorial of their number.
const MAX_SIGNATURE_CHECKS: u32 = 100;
/// How deep the search for a CRL signer's own path may recurse.
const MAX_CRL_NESTING: usize = 3;

/// What the leaf certificate will be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// No extended key usage requirement.
    Any,
    /// TLS server (`id-kp-serverAuth`).
    ServerAuth,
    /// TLS client (`id-kp-clientAuth`).
    ClientAuth,
}

/// Which certificates of the path need a CRL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrlCheck {
    /// No revocation checking.
    None,
    /// Only the leaf (OpenSSL's `X509_V_FLAG_CRL_CHECK`).
    Leaf,
    /// Every certificate below the trust anchor.
    All,
}

/// What a root program adds to an anchor and the certificate does not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorLimits {
    /// SHA-256 of the DER encoding of the anchor.
    pub anchor: [u8; 32],
    /// The latest `notBefore` of a leaf, seconds since the epoch, when the program stopped trusting the CA for new
    /// certificates.
    pub issued_until: Option<i64>,
    /// DNS subtrees outside which the anchor is not trusted, as those of `nameConstraints`; empty for no limit.
    pub permitted_dns: Vec<String>,
}

/// Inputs of path validation.
#[derive(Clone, Debug)]
pub struct VerifyOptions<'a> {
    /// Validation time, seconds since the epoch.
    pub now: i64,
    /// Intended use of the leaf.
    pub purpose: Purpose,
    /// Available CRLs, complete and delta.
    pub crls: &'a [Crl],
    /// Which certificates need a CRL.
    pub crl_check: CrlCheck,
    /// Policy inputs.
    pub policy: PolicySettings,
    /// Longest path, certificates included.
    pub max_depth: usize,
    /// Whether signatures with SHA-1 are accepted. OpenSSL 3 refuses them from security
    /// level 1 on; old test suites such as PKITS need them.
    pub weak_digests: bool,
    /// Limits of some of the anchors.
    pub anchor_limits: &'a [AnchorLimits],
}

impl<'a> VerifyOptions<'a> {
    /// Defaults: any purpose, no revocation checking, any policy.
    #[must_use]
    pub fn new(now: i64) -> VerifyOptions<'a> {
        VerifyOptions {
            now,
            purpose: Purpose::Any,
            crls: &[],
            crl_check: CrlCheck::None,
            policy: PolicySettings::default(),
            max_depth: DEFAULT_MAX_DEPTH,
            weak_digests: false,
            anchor_limits: &[],
        }
    }
}

struct Ctx<'a> {
    intermediates: &'a [Certificate],
    anchors: &'a [Certificate],
    opts: &'a VerifyOptions<'a>,
    /// CRL signers whose own path is being validated further up: they may sign the CRL that
    /// covers themselves without another level of recursion.
    pending: Vec<&'a Certificate>,
    /// Signature checks left for this path, those of its CRL signers included.
    checks: Rc<Cell<u32>>,
}

impl Ctx<'_> {
    /// Counts one signature check.
    fn spend(&self) -> Result<(), Error> {
        let left = self.checks.get().checked_sub(1).ok_or(Error::TooMuchWork)?;
        self.checks.set(left);
        Ok(())
    }

    /// Checks that `issuer`'s key signed `cert`, with a digest that is accepted.
    fn check_signature(&self, cert: &Certificate, issuer: &PublicKey) -> Result<(), Error> {
        check_digest(cert.signature_algorithm, self.opts.weak_digests)?;
        self.spend()?;
        cert.verify_signed_by(issuer)
    }
}

fn same(a: &Certificate, b: &Certificate) -> bool {
    a.der() == b.der()
}

/// Whether `parent` may have issued `child`: names chain and the key identifiers, when both
/// are present, agree.
fn may_issue(parent: &Certificate, child: &Certificate) -> bool {
    parent.subject == child.issuer
        && match (&child.authority_key_id, &parent.subject_key_id) {
            (Some(a), Some(s)) => a == s,
            _ => true,
        }
}

/// Refuses signature algorithm `alg` when its digest is too weak, unless `weak_digests` allows it.
pub(crate) fn check_digest(alg: SignatureAlgorithm, weak_digests: bool) -> Result<(), Error> {
    let hash = match alg {
        SignatureAlgorithm::RsaPkcs1(h) | SignatureAlgorithm::Ecdsa(h) => Some(h),
        SignatureAlgorithm::RsaPss { hash, .. } => Some(hash),
        SignatureAlgorithm::Ed25519 => None,
    };
    if hash == Some(HashAlgorithm::Sha1) && !weak_digests {
        return Err(Error::WeakDigest);
    }
    Ok(())
}

/// Validates `leaf` up to one of `anchors`, using `intermediates` to build the path. Returns the
/// path from the leaf to the anchor.
///
/// # Errors
///
/// The first reason the path fails, as an [`Error`]: [`Error::UnknownIssuer`] when no path reaches an
/// anchor, [`Error::Expired`] or [`Error::NotYetValid`] at the validation time, [`Error::BadSignature`],
/// [`Error::NotCa`], [`Error::PathLength`], [`Error::KeyUsage`], [`Error::ExtKeyUsage`],
/// [`Error::NameConstraints`], [`Error::Policy`], [`Error::UnknownCriticalExtension`],
/// [`Error::WeakDigest`], [`Error::Revoked`] or [`Error::RevocationUnknown`] when CRLs are checked, and
/// [`Error::TooMuchWork`] past the limits of this crate.
pub fn verify_chain<'a>(
    leaf: &'a Certificate,
    intermediates: &'a [Certificate],
    anchors: &'a [Certificate],
    opts: &'a VerifyOptions<'a>,
) -> Result<Vec<&'a Certificate>, Error> {
    let checks = Rc::new(Cell::new(MAX_SIGNATURE_CHECKS));
    build(&Ctx { intermediates, anchors, opts, pending: Vec::new(), checks }, leaf, 0)
}

fn build<'a>(
    ctx: &Ctx<'a>,
    leaf: &'a Certificate,
    nesting: usize,
) -> Result<Vec<&'a Certificate>, Error> {
    if let Some(anchor) = ctx.anchors.iter().find(|a| same(a, leaf)) {
        check_dates(anchor, ctx.opts.now)?;
        check_purpose(anchor, ctx.opts.purpose)?;
        return Ok(vec![anchor]);
    }
    let mut chain = vec![leaf];
    let mut err = None;
    match dfs(ctx, &mut chain, &mut err, nesting) {
        Some(path) => Ok(path),
        None if ctx.checks.get() == 0 => Err(Error::TooMuchWork),
        None => Err(err.unwrap_or(Error::UnknownIssuer)),
    }
}

/// Looks for a path from the last certificate of `chain` to an anchor. Every certificate after the first of `chain`
/// signed the one before it.
fn dfs<'a>(
    ctx: &Ctx<'a>,
    chain: &mut Vec<&'a Certificate>,
    err: &mut Option<Error>,
    nesting: usize,
) -> Option<Vec<&'a Certificate>> {
    let cur = *chain.last()?;
    if chain.len() >= ctx.opts.max_depth {
        err.get_or_insert(Error::PathLength);
        return None;
    }
    for anchor in ctx.anchors.iter().filter(|a| may_issue(a, cur)) {
        let mut path = chain.clone();
        path.push(anchor);
        match validate(ctx, &path, nesting) {
            Ok(()) => return Some(path),
            Err(e) => {
                err.get_or_insert(e);
            }
        }
    }
    for cand in ctx.intermediates.iter().filter(|c| may_issue(c, cur)) {
        if chain.iter().any(|c| same(c, cand)) {
            continue;
        }
        if let Err(e) = ctx.check_signature(cur, &cand.public_key) {
            err.get_or_insert(e);
            continue;
        }
        chain.push(cand);
        if let Some(p) = dfs(ctx, chain, err, nesting) {
            return Some(p);
        }
        chain.pop();
    }
    None
}

pub(crate) fn check_dates(c: &Certificate, now: i64) -> Result<(), Error> {
    if now < c.not_before {
        return Err(Error::NotYetValid);
    }
    if now > c.not_after {
        return Err(Error::Expired);
    }
    Ok(())
}

fn check_purpose(c: &Certificate, purpose: Purpose) -> Result<(), Error> {
    let wanted = match purpose {
        Purpose::Any => return Ok(()),
        Purpose::ServerAuth => oid::SERVER_AUTH,
        Purpose::ClientAuth => oid::CLIENT_AUTH,
    };
    match &c.ext_key_usage {
        Some(ekus) if !ekus.iter().any(|e| e == wanted || e == oid::ANY_EXTENDED_KEY_USAGE) => {
            Err(Error::ExtKeyUsage)
        }
        _ => Ok(()),
    }
}

/// Applies the limits of `anchor`, if it has any: the date of the leaf now, the names with those of the path.
fn add_limits(
    all: &[AnchorLimits],
    anchor: &Certificate,
    leaf: &Certificate,
    constraints: &mut Constraints,
) -> Result<(), Error> {
    if all.is_empty() {
        return Ok(());
    }
    let id = anchor.fingerprint_sha256();
    for limits in all.iter().filter(|l| l.anchor == id) {
        if limits.issued_until.is_some_and(|until| leaf.not_before > until) {
            return Err(Error::UnknownIssuer);
        }
        constraints.permit_dns(&limits.permitted_dns);
    }
    Ok(())
}

fn validate(ctx: &Ctx<'_>, path: &[&Certificate], nesting: usize) -> Result<(), Error> {
    let opts = ctx.opts;
    let anchor = path[path.len() - 1];
    // From the certificate the anchor issued down to the leaf.
    let certs: Vec<&Certificate> = path[..path.len() - 1].iter().rev().copied().collect();
    let n = certs.len();
    check_dates(anchor, opts.now)?;
    if anchor.version == 3 && !anchor.is_ca() {
        return Err(Error::NotCa);
    }
    if anchor.key_usage.is_some_and(|k| k & key_usage::KEY_CERT_SIGN == 0) {
        return Err(Error::KeyUsage);
    }
    if anchor.unknown_critical {
        return Err(Error::UnknownCriticalExtension);
    }
    check_purpose(anchor, opts.purpose)?;
    let mut constraints = Constraints::default();
    constraints.add(anchor);
    add_limits(opts.anchor_limits, anchor, path[0], &mut constraints)?;
    let mut max_path = n as u64;
    if let Some(p) = anchor.basic_constraints.and_then(|b| b.path_len) {
        max_path = max_path.min(p);
    }
    let mut issuer: &Certificate = anchor;
    for (idx, c) in certs.iter().enumerate() {
        let last = idx + 1 == n;
        // `dfs` checked the signatures below the one the anchor made.
        if idx == 0 {
            ctx.check_signature(c, &anchor.public_key)?;
        }
        check_dates(c, opts.now)?;
        let needs_crl = match opts.crl_check {
            CrlCheck::None => false,
            CrlCheck::Leaf => last,
            CrlCheck::All => true,
        };
        if needs_crl {
            check_revocation(ctx, c, issuer, anchor, nesting)?;
        }
        if last || !c.is_self_issued() {
            constraints.check_cert(c)?;
        }
        if c.unknown_critical {
            return Err(Error::UnknownCriticalExtension);
        }
        if !last {
            if !c.is_ca() {
                return Err(Error::NotCa);
            }
            if !c.is_self_issued() {
                if max_path == 0 {
                    return Err(Error::PathLength);
                }
                max_path -= 1;
            }
            if let Some(p) = c.basic_constraints.and_then(|b| b.path_len) {
                max_path = max_path.min(p);
            }
            if c.key_usage.is_some_and(|k| k & key_usage::KEY_CERT_SIGN == 0) {
                return Err(Error::KeyUsage);
            }
            constraints.add(c);
            check_purpose(c, opts.purpose)?;
        }
        // What a CA asks of the certificates it signs (RFC 7633, 4.2.2).
        if !issuer.tls_features.iter().all(|f| c.tls_features.contains(f)) {
            return Err(Error::TlsFeature);
        }
        issuer = c;
    }
    policy::process(&certs, &opts.policy)?;
    certs.last().map_or(Ok(()), |leaf| check_purpose(leaf, opts.purpose))
}

/// The key that signed `crl` as RFC 5280, 6.3.3 (f) asks: the issuer of the certificate if it
/// may sign CRLs, otherwise a certificate of the CRL issuer whose own path validates to the same
/// trust anchor.
fn crl_signers<'a>(
    ctx: &Ctx<'a>,
    crl: &Crl,
    issuer: &'a Certificate,
    anchor: &Certificate,
    nesting: usize,
) -> Vec<&'a Certificate> {
    let can_sign = |c: &Certificate| {
        c.subject == crl.issuer
            && c.key_usage.is_none_or(|k| k & key_usage::CRL_SIGN != 0)
            && match (&crl.authority_key_id, &c.subject_key_id) {
                (Some(a), Some(s)) => a == s,
                _ => true,
            }
    };
    let mut out = Vec::new();
    if can_sign(issuer) {
        out.push(issuer);
    }
    out.extend(ctx.pending.iter().copied().filter(|c| can_sign(c) && !same(c, issuer)));
    if nesting >= MAX_CRL_NESTING {
        return out;
    }
    let pool = ctx.intermediates.iter().chain(ctx.anchors.iter());
    let fresh = |c: &&Certificate| !same(c, issuer) && !ctx.pending.iter().any(|p| same(p, c));
    for cand in pool.filter(|c| can_sign(c)).filter(fresh) {
        // The limits of an anchor are about the certificates it vouches for, not about who signs its CRLs.
        let sub = VerifyOptions { purpose: Purpose::Any, anchor_limits: &[], ..ctx.opts.clone() };
        let mut pending = ctx.pending.clone();
        pending.push(cand);
        let sub_ctx = Ctx {
            intermediates: ctx.intermediates,
            anchors: std::slice::from_ref(anchor),
            opts: &sub,
            pending,
            checks: Rc::clone(&ctx.checks),
        };
        if build(&sub_ctx, cand, nesting + 1).is_ok() {
            out.push(cand);
        }
    }
    out
}

fn check_revocation(
    ctx: &Ctx<'_>,
    cert: &Certificate,
    issuer: &Certificate,
    anchor: &Certificate,
    nesting: usize,
) -> Result<(), Error> {
    let now = ctx.opts.now;
    let default_dp = [DistributionPoint { name: None, reasons: None, crl_issuer: Vec::new() }];
    let dps: &[DistributionPoint] = if cert.crl_distribution_points.is_empty() {
        &default_dp
    } else {
        &cert.crl_distribution_points
    };
    let usable = |c: &&Crl| {
        !c.unknown_critical
            && c.is_current(now)
            && check_digest(c.signature_algorithm, ctx.opts.weak_digests).is_ok()
    };
    let mut mask = 0u16;
    let mut revoked = false;
    for dp in dps {
        for crl in ctx.opts.crls.iter().filter(usable).filter(|c| c.delta_base.is_none()) {
            if mask & reasons::ALL == reasons::ALL || revoked {
                break;
            }
            if !crl.in_scope(cert, dp)? {
                continue;
            }
            let interim = crl.reasons() & dp.reasons.unwrap_or(reasons::ALL);
            if interim & !mask == 0 {
                continue;
            }
            let signers = crl_signers(ctx, crl, issuer, anchor, nesting);
            let Some(signer) = signers.iter().find(|s| {
                ctx.spend().is_ok()
                    && s.public_key
                        .verify(crl.signature_algorithm, crl.tbs(), &crl.signature)
                        .is_ok()
            }) else {
                continue;
            };
            let delta_entry = ctx
                .opts
                .crls
                .iter()
                .filter(usable)
                .filter(|d| crl.accepts_delta(d))
                .filter(|d| {
                    ctx.spend().is_ok()
                        && signer
                            .public_key
                            .verify(d.signature_algorithm, d.tbs(), &d.signature)
                            .is_ok()
                })
                .find_map(|d| d.find(cert));
            let entry = delta_entry.or_else(|| crl.find(cert));
            if entry.is_some_and(|e| e.reason != Some(REASON_REMOVE_FROM_CRL)) {
                revoked = true;
            }
            mask |= interim;
        }
    }
    if revoked {
        Err(Error::Revoked)
    } else if mask & reasons::ALL == reasons::ALL {
        Ok(())
    } else {
        Err(Error::RevocationUnknown)
    }
}

/// Checks that `cert` is valid for `host` (RFC 6125): an IP address literal against the
/// iPAddress names, otherwise against the dNSName names with a wildcard allowed only as the whole
/// leftmost label. The common name is not consulted.
///
/// # Errors
///
/// [`Error::HostnameMismatch`] when `host` is not among the certificate's names.
pub fn verify_hostname(cert: &Certificate, host: &str) -> Result<(), Error> {
    let host = host.trim_end_matches('.');
    if let Some(bytes) = crate::ip::parse(host) {
        return if cert.subject_alt_names.contains(&GeneralName::Ip(bytes)) {
            Ok(())
        } else {
            Err(Error::HostnameMismatch)
        };
    }
    let ok = cert.subject_alt_names.iter().any(|g| match g {
        GeneralName::Dns(pattern) => dns_matches(pattern, host),
        _ => false,
    });
    if ok { Ok(()) } else { Err(Error::HostnameMismatch) }
}

fn dns_matches(pattern: &str, host: &str) -> bool {
    let pattern = pattern.trim_end_matches('.');
    if host.is_empty() || pattern.is_empty() {
        return false;
    }
    match pattern.strip_prefix("*.") {
        Some(rest) => {
            // The wildcard covers exactly one label and never a bare public suffix.
            rest.contains('.')
                && host.split_once('.').is_some_and(|(label, tail)| {
                    !label.is_empty() && tail.eq_ignore_ascii_case(rest)
                })
        }
        None => !pattern.contains('*') && pattern.eq_ignore_ascii_case(host),
    }
}
