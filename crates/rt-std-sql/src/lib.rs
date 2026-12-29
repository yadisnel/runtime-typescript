//! The native part of `rt:sql` (036): the protocols of the databases, without sockets (D-026), SQLite, and the
//! operations of `std/sql/`.
#![forbid(unsafe_code)]

pub mod address;
pub mod calls;
mod databases;
pub mod decode;
pub mod dialect;
pub mod failure;
mod file;
mod lists;
pub mod mysql;
pub mod packed;
pub mod pool;
pub mod postgres;
pub mod question;
pub mod row;
pub mod server;
pub mod sqlite;
pub mod streams;
pub mod value;
mod way;
