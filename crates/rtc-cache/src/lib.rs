//! The cache of the compiler (018): what each stage gives for a module, kept in files whose names are the hash of
//! everything the result depends on (`contracts/cache-layout.md`). Nothing here knows what an entry means.

#![forbid(unsafe_code)]

pub mod key;
pub mod store;
pub mod trim;

pub use key::{Inputs, Key};
pub use store::{Found, Kind, Store};
