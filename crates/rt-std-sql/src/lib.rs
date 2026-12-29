//! The native part of `rt:sql` (036): the protocols of the databases, which know nothing of sockets (D-026), SQLite, and
//! the operations of `std/sql/`.
#![forbid(unsafe_code)]

pub mod address;
pub mod calls;
pub mod client;
mod databases;
pub mod decode;
pub mod dialect;
pub mod failure;
mod file;
mod held;
mod lists;
pub mod mysql;
pub mod network;
pub mod packed;
pub mod pool;
pub mod postgres;
mod postgres_calls;
pub mod question;
pub mod row;
pub mod server;
pub mod sqlite;
pub mod streams;
pub mod value;
mod way;
