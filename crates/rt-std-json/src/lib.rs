//! The native part of `rt:json` (026), which the codecs that the compiler generates for each type call.
//!
//! Reading has two steps, as in Langdale and Lemire, "Parsing gigabytes of JSON per second" (VLDB Journal 2019).
//! [`Index::new`] finds where every token starts with the vector instructions of the processor. [`Reader`] walks those
//! positions and gives the values that the caller asks for. [`Writer`] writes the text that `JSON.stringify` gives.
//!
//! Strings are WTF-8, as every string of rt (D-018).

#![deny(unsafe_code)]

mod arch;
mod error;
mod number;
mod read;
mod scan;
mod string;
mod write;

pub use error::{Problem, SyntaxError};
pub use number::{Number, NumberError};
pub use read::{Kind, MAX_DEPTH, Reader, State};
pub use scan::Index;
pub use string::write_string;
pub use write::{Writer, indented, write_f64, write_integer};
