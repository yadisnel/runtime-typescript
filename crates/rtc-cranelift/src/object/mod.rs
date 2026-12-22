//! Writes the functions and the data of a [`Module`](crate::module::Module) to an ELF relocatable file.

mod backend;
mod unwind;

pub use crate::object::backend::{ObjectBuilder, ObjectModule, ObjectProduct};
