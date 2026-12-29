//! What the shaping of text asks of a character: its script, its general category and the one that mirrors it.

use crate::properties::place;
use crate::script_tables::{MIRRORED, SCRIPTS, SCRIPTS_OF_BLOCKS, SCRIPTS_OF_INDEX};

/// `General_Category`, by its short names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    /// Unassigned.
    #[default]
    Cn,
    /// Control.
    Cc,
    /// Format.
    Cf,
    /// Private use.
    Co,
    /// Surrogate.
    Cs,
    /// Lowercase letter.
    Ll,
    /// Modifier letter.
    Lm,
    /// Other letter.
    Lo,
    /// Titlecase letter.
    Lt,
    /// Uppercase letter.
    Lu,
    /// Spacing mark.
    Mc,
    /// Enclosing mark.
    Me,
    /// Nonspacing mark.
    Mn,
    /// Decimal number.
    Nd,
    /// Letter number.
    Nl,
    /// Other number.
    No,
    /// Connector punctuation.
    Pc,
    /// Dash punctuation.
    Pd,
    /// Close punctuation.
    Pe,
    /// Final punctuation.
    Pf,
    /// Initial punctuation.
    Pi,
    /// Other punctuation.
    Po,
    /// Open punctuation.
    Ps,
    /// Currency symbol.
    Sc,
    /// Modifier symbol.
    Sk,
    /// Math symbol.
    Sm,
    /// Other symbol.
    So,
    /// Line separator.
    Zl,
    /// Paragraph separator.
    Zp,
    /// Space separator.
    Zs,
}

fn kind(c: char) -> ([u8; 4], Category) {
    let at = SCRIPTS_OF_BLOCKS.get(place(&SCRIPTS_OF_INDEX, u32::from(c))).copied().unwrap_or_default();
    SCRIPTS[usize::from(at)]
}

/// The `General_Category` of `c`.
///
/// ```
/// assert_eq!(rt_cldr::category('ñ'), rt_cldr::Category::Ll);
/// ```
#[must_use]
pub fn category(c: char) -> Category {
    kind(c).1
}

/// The `Script` of `c` by its code of ISO 15924: `Zyyy` when several scripts have it, `Zinh` when it takes that of the
/// character before, and `Zzzz` when it has none.
///
/// ```
/// assert_eq!(rt_cldr::script('ñ'), *b"Latn");
/// ```
#[must_use]
pub fn script(c: char) -> [u8; 4] {
    kind(c).0
}

/// The character that takes the place of `c` in text from right to left: `)` for `(`.
///
/// ```
/// assert_eq!(rt_cldr::mirrored('('), Some(')'));
/// assert_eq!(rt_cldr::mirrored('a'), None);
/// ```
#[must_use]
pub fn mirrored(c: char) -> Option<char> {
    let at = MIRRORED.binary_search_by_key(&u32::from(c), |pair| pair.0).ok()?;
    char::from_u32(MIRRORED[at].1)
}
