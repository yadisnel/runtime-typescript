//! The native part of `rt:sql` (036): the protocols of the databases, without sockets (D-026).
#![forbid(unsafe_code)]

pub mod decode;
mod lists;
pub mod mysql;
pub mod packed;
pub mod pool;
pub mod postgres;
pub mod row;
pub mod sqlite;
pub mod value;
