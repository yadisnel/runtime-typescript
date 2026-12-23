//! The part of the standard built-ins of 019 that is native: what needs the tables of Unicode, CLDR, the regular
//! expression engine or the time zones. `std/lang` declares the members and calls these functions. The conformance
//! tests that both have to pass are in `test262/`: `selection.tsv` names them and `harness.ts` is what they import.

#![forbid(unsafe_code)]

pub mod date;
pub mod intl;
pub mod locale;
pub mod regexp;
pub mod string;
pub mod wtf8;
