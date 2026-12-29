//! What the database says of the queries of a program, and what the compiler checks with it (036, D-045).
//!
//! `rt sql prepare` writes a [`records::Record`] for each query. The build reads them without a database: [`check`]
//! compares the types of the program with those of the record, and [`infer`] gives the row of a query that names none.
#![forbid(unsafe_code)]

pub mod check;
pub mod diff;
pub mod infer;
pub mod kinds;
pub mod migrations;
mod outer;
pub mod queries;
pub mod records;
pub mod schema;
pub mod scratch;
pub mod servers;
pub mod sqlite;
mod words;
