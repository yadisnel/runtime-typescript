//! The entry points as compiled code calls them (010 T014 to T017): `values.rs` has those that make and read values, and
//! `exceptions.rs` those that throw, through frames that Miri, which runs no assembly, does not have.

mod bytes;
mod calls;
#[cfg(not(miri))]
mod clone;
#[path = "../common/mod.rs"]
mod common;
mod console;
mod constants;
mod cores;
mod crypto;
mod decimals;
mod encodings;
#[cfg(not(miri))]
mod exceptions;
#[cfg(not(miri))]
mod ffi;
#[cfg_attr(miri, path = "frames_miri.rs")]
mod frames;
mod hashes;
mod intl;
mod json;
mod json_read;
mod lifecycle;
mod logs;
mod numbers;
#[cfg(not(miri))]
mod process;
#[cfg(not(miri))]
mod regexes;
mod requests;
mod settled;
mod shared_bytes;
mod strays;
mod strings;
mod symbol_values;
mod timers;
mod turns;
#[cfg(not(miri))]
mod urls;
mod values;
mod weak;
mod web;
