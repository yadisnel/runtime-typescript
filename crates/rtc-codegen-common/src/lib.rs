//! What the back ends share: the trait both implement, how the values and the objects of the IR are held
//! (`contracts/layouts.md`), and the tables the runtime reads.
#![forbid(unsafe_code)]

pub mod backend;
pub mod constants;
pub mod data;
pub mod dwarf;
pub mod encode;
pub mod layout;
pub mod lsda;
pub mod names;
pub mod objects;
pub mod parallel;
pub mod program;
pub mod rt_lines;
pub mod runtime;
pub mod shape_places;
pub mod type_tables;
