//! Certificates from a certificate authority with ACME (RFC 8555) and the validation of RFC 8737.
//!
//! The [`Client`] asks for certificates over the [`Host`], which sends its requests and waits. A [`Solver`] shows the
//! proofs of [`challenges`] to the authority. [`renew`] says when to ask again, and [`store`] keeps the keys sealed. The
//! [`keeper`] does all of it for a [`site`], which the cores of a server share.

pub mod challenges;
mod client;
mod error;
mod jose;
pub mod keeper;
pub mod renew;
pub mod site;
pub mod store;

pub use client::{Client, Host, Issued, Method, Request, Response, Solver};
pub use error::{Error, Problem};
pub use jose::{AccountKey, External};
