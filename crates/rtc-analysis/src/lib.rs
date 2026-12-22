//! rt's whole-program analysis (008): on the typed IR of 007 it computes what makes the code fast. Each pass reads the
//! IR and gives tables keyed by the nodes of the IR; none changes it. A pass that cannot prove a fact takes the safe
//! choice.

#![forbid(unsafe_code)]

mod collect;
pub mod compat;
pub mod escape;
pub mod inspect;
pub mod layout;
pub mod model;
pub mod mono;
pub mod natives;
pub mod parallel;
pub mod reach;
pub mod repr;
pub mod shapes;
pub mod subst;
pub mod uses;
