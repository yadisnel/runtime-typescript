//! The roots Mozilla trusts for TLS servers, as the Common CA Database (CCADB) publishes them, with the limits
//! Mozilla puts on some of them.
//!
//! `cargo xtask roots` writes `src/table.rs` and `data/roots.der` from `data/ccadb.csv`, the report pinned by its
//! SHA-256 in `scripts/fetch-pinned.sh`.

#![forbid(unsafe_code)]

mod table;

use rt_x509::{AnchorLimits, Certificate, Error};

pub use table::ROOTS;

/// The DER encodings of the roots, one after another.
static DER: &[u8] = include_bytes!("../data/roots.der");

/// A root and what Mozilla says of it.
#[derive(Debug)]
pub struct Root {
    /// Its name in the report.
    pub name: &'static str,
    /// SHA-256 of its DER encoding.
    pub sha256: [u8; 32],
    /// The latest `notBefore` of the certificates of servers it vouches for, seconds since the epoch.
    pub issued_until: Option<i64>,
    /// The DNS subtrees it is trusted for; empty for all names.
    pub permitted_dns: &'static [&'static str],
    /// Where its encoding starts and ends.
    range: (usize, usize),
}

impl Root {
    /// The DER encoding of the certificate.
    #[must_use]
    pub fn der(&self) -> &'static [u8] {
        &DER[self.range.0..self.range.1]
    }
}

/// The certificates of [`ROOTS`]. [`limits`] goes with them: without it, some are trusted for more than they are.
///
/// # Errors
///
/// The error of the certificate that cannot be read; the tests of this crate read them all.
pub fn anchors() -> Result<Vec<Certificate>, Error> {
    ROOTS.iter().map(|root| Certificate::from_der(root.der())).collect()
}

/// The limits of the roots that have any.
#[must_use]
pub fn limits() -> Vec<AnchorLimits> {
    ROOTS
        .iter()
        .filter(|root| root.issued_until.is_some() || !root.permitted_dns.is_empty())
        .map(|root| AnchorLimits {
            anchor: root.sha256,
            issued_until: root.issued_until,
            permitted_dns: root.permitted_dns.iter().map(ToString::to_string).collect(),
        })
        .collect()
}
