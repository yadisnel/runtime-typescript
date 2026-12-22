//! The options a tailoring's rules set (`[strength 2]`, `[caseFirst upper]`, `[reorder Grek]`…). A tailoring's setting
//! replaces the default.

use crate::sortkey::{Alternate, Strength};

/// Which case sorts first at the tertiary level (`caseFirst`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseFirst {
    /// As the weights say (the default).
    Off,
    /// Lowercase first.
    Lower,
    /// Uppercase first.
    Upper,
}

/// The last group of characters `shifted` ignores (`maxVariable`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaxVariable {
    /// Spaces.
    Space,
    /// Spaces and punctuation (the default).
    Punct,
    /// Also symbols.
    Symbol,
    /// Also currency symbols.
    Currency,
}

/// What a tailoring sets; `None` leaves the default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// `[strength n]`
    pub strength: Option<Strength>,
    /// `[alternate …]`
    pub alternate: Option<Alternate>,
    /// `[maxVariable …]`
    pub max_variable: Option<MaxVariable>,
    /// `[caseFirst …]`
    pub case_first: Option<CaseFirst>,
    /// `[caseLevel on|off]`
    pub case_level: Option<bool>,
    /// `[normalization on|off]`
    pub normalization: Option<bool>,
    /// `[numericOrdering on|off]`
    pub numeric_ordering: Option<bool>,
    /// `[backwards 2]`: secondary weights compared from the end.
    pub backwards: bool,
    /// `[reorder …]`: script codes and group names, in order.
    pub reorder: Option<Vec<String>>,
}
