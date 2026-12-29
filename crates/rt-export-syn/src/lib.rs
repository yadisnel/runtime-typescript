//! `syn` 3.0.12, `quote` 1.0.47, `proc-macro2` 1.0.113 and `unicode-ident` 1.0.27: the syntax of Rust for the attribute
//! `rt::export` (060). Nothing else uses them.

#![deny(unsafe_code)]

extern crate alloc;
extern crate proc_macro;

pub mod proc_macro2;
#[macro_use]
pub mod quote;
#[macro_use]
pub mod syn;
pub mod unicode_ident;
