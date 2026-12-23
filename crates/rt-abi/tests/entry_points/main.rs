//! The entry points as compiled code calls them (010 T014 to T017): `values.rs` has those that make and read values, and
//! `exceptions.rs` those that throw, through frames that Miri, which runs no assembly, does not have.

mod bytes;
#[cfg(not(miri))]
mod clone;
#[path = "../common/mod.rs"]
mod common;
mod console;
mod decimals;
#[cfg(not(miri))]
mod exceptions;
#[cfg_attr(miri, path = "frames_miri.rs")]
mod frames;
mod hashes;
mod intl;
mod json;
mod numbers;
#[cfg(not(miri))]
mod regexes;
mod settled;
mod strings;
mod symbol_values;
mod timers;
mod turns;
mod values;
mod weak;
