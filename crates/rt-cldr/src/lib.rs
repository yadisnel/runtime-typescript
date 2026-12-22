//! The data of Unicode and CLDR that `rt-cldrgen` generates (D-050).
#![forbid(unsafe_code)]

/// The CLDR root collation: `rt_collation::Tables` in its binary form.
pub const COLLATION_ROOT: &[u8] = include_bytes!("../data/collation-root.bin");

/// The collations of every locale: `rt_collation::LocaleTables` in its binary form.
pub const COLLATION_LOCALES: &[u8] = include_bytes!("../data/collation-locales.bin");
