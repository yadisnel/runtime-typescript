//! The dependencies of a project (059): the choice of the versions, `rt.lock`, the archives, and the packages of a
//! registry, of git and of the folders of this machine. `rt-project` finds the packages through [`place`], and the
//! commands of `rt` change them through [`prepare`].

#![forbid(unsafe_code)]

pub mod account;
mod affected;
pub mod archive;
pub mod boundaries;
pub mod credentials;
pub mod edit;
mod gather;
pub mod git;
pub mod http;
mod incompatibility;
pub mod installed;
pub mod lock;
pub mod manifest;
pub mod name;
mod partial;
pub mod place;
pub mod prepare;
pub mod pubgrub;
pub mod publish;
pub mod range;
pub mod registry;
pub mod release;
pub mod resolve;
pub mod store;
pub mod trouble;
pub mod unpack;
pub mod verify;
pub mod version;
pub mod wanted;
pub mod workflow;
pub mod workspace;
