//! The collations of the generated tables.

use rt_collation::Collations;

/// The collations of every locale.
pub fn collations() -> Collations {
    Collations::from_bytes(rt_cldr::COLLATION_ROOT, rt_cldr::COLLATION_LOCALES)
        .expect("the generated tables")
}
