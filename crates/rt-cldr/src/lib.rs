//! The data of Unicode 17 and CLDR 48 that `rt-cldrgen` generates (D-050), and the algorithms of the Unicode Character
//! Database: normalization, the boundaries of graphemes, words and sentences, and case. They work on code points, so
//! that a string with lone surrogates needs nothing special. [`Bundles`] reads what CLDR has for each locale.
//!
//! ```
//! use rt_cldr::{Form, Granularity, breaks, normalize};
//!
//! let cps = |s: &'static str| s.chars().map(u32::from);
//! assert!(normalize(Form::Nfd, cps("ñ")).eq(cps("n\u{303}")));
//! let text = "un día 👨‍👩‍👧";
//! let places = text.char_indices().map(|(at, c)| (at, u32::from(c)));
//! let ends: Vec<usize> = breaks(Granularity::Word, places.clone(), text.len()).collect();
//! assert_eq!(ends, [2, 3, 7, 8, text.len()]);
//! assert_eq!(breaks(Granularity::Grapheme, places, text.len()).count(), 8);
//! ```
#![forbid(unsafe_code)]

mod bidi;
mod bidi_sequence;
mod bundles;
pub mod case;
mod graphemes;
pub mod idna;
mod idna_tables;
mod layout_tables;
mod lines;
mod normalize;
mod properties;
mod script_tables;
mod scripts;
mod segment;
mod sentences;
mod tables;
mod words;

pub use bidi::{Direction, DirectionRun, Levels};
pub use bundles::{Array, Bundle, Bundles, Ints, InvalidBundles, Node, Table, Value, Writer};
pub use lines::{LineBreak, line_breaks};
pub use normalize::{Form, Normalized, combining_class, is_normalized, normalize};
pub use properties::width;
pub use scripts::{Category, category, mirrored, script};
pub use segment::{Breaks, Granularity, breaks};
pub use words::is_word;

/// The CLDR root collation: `rt_collation::Tables` in its binary form.
pub const COLLATION_ROOT: &[u8] = include_bytes!("../data/collation-root.bin");

/// The collations of every locale: `rt_collation::LocaleTables` in its binary form.
pub const COLLATION_LOCALES: &[u8] = include_bytes!("../data/collation-locales.bin");

/// What CLDR has for every locale, for [`Bundles::new`]; an executable takes the part that [`Bundles::select`] gives.
pub const BUNDLES: &[u8] = include_bytes!("../data/bundles.bin");
