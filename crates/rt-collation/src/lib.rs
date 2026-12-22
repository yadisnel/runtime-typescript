//! Collation: the Unicode Collation Algorithm (UTS #10) with the CLDR root and the tailorings of the locales as ICU has
//! them (D-050). It has NFD, collation elements with contractions, contexts and implicit weights, and sort keys whose
//! bytes compare as the strings do. The tables come from `rt-cldr`, and an executable holds those of its locales.
//!
//! ```
//! use rt_collation::{Collations, Strength};
//!
//! let collations = Collations::from_bytes(rt_cldr::COLLATION_ROOT, rt_cldr::COLLATION_LOCALES).unwrap();
//! let en = collations.collation("en");
//! assert!(collations.compare(&en, "a", "A").is_lt() && collations.compare(&en, "A", "b").is_lt());
//! let base = rt_collation::Collation { strength: Strength::Primary, ..en };
//! assert!(collations.compare(&base, "canción", "CANCION").is_eq());
//! // Swedish sorts ö after z.
//! let sv = collations.collation("sv");
//! assert!(collations.compare(&sv, "z", "ö").is_lt() && collations.compare(&en, "ö", "z").is_lt());
//! ```
#![forbid(unsafe_code)]

mod collations;
mod data;
mod elements;
mod fxhash;
mod locale_data;
mod locales;
mod nfd;
mod options;
mod reorder;
mod root;
mod sortkey;
mod tailored;

pub use collations::{Collations, TailoringId};
pub use data::{
    COMMON_WEIGHT16, Ce, DataError, FIRST_HAN, FIRST_UNASSIGNED, HanOrder, MERGE_SEPARATOR_PRIMARY,
    Tables,
};
pub use elements::{Mappings, elements, elements_numeric};
pub use locale_data::{LocaleTables, TailoringData};
pub use locales::{BundleInfo, LocaleModel, Resolved};
pub use options::{CaseFirst, MaxVariable, Settings};
pub use reorder::Reordering;
pub use root::Root;
pub use sortkey::{Alternate, Strength};
pub use tailored::Tailored;

/// A collation: its options and the tailoring of its locale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Collation {
    /// Levels compared (`strength`).
    pub strength: Strength,
    /// How spaces and punctuation weigh (`alternate`).
    pub alternate: Alternate,
    /// Which case sorts first (`caseFirst`).
    pub case_first: CaseFirst,
    /// A level for case between accents and the tertiary differences (`caseLevel`).
    pub case_level: bool,
    /// Runs of digits compare as numbers (`numericOrdering`).
    pub numeric_ordering: bool,
    /// The last group `shifted` ignores (`maxVariable`).
    pub max_variable: MaxVariable,
    /// Canonical reordering of combining marks before comparing (`normalization`).
    pub normalization: bool,
    /// Accents compared from the end (`backwards`).
    pub backwards: bool,
    /// The locale's tailoring; `None` is the root collation.
    pub tailoring: Option<TailoringId>,
}

impl Default for Collation {
    /// The root collation with ICU's defaults, without normalization.
    fn default() -> Collation {
        Collation {
            strength: Strength::Tertiary,
            alternate: Alternate::NonIgnorable,
            case_first: CaseFirst::Off,
            case_level: false,
            numeric_ordering: false,
            max_variable: MaxVariable::Punct,
            normalization: false,
            backwards: false,
            tailoring: None,
        }
    }
}
