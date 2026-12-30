//! `rt doc` (062): the public API of a project, from its types and its comments, as pages, as JSON and as text for
//! coding agents, and the examples of its comments as programs.

#![forbid(unsafe_code)]

mod assigned;
pub mod comment;
pub mod declared;
pub mod examples;
pub mod html;
mod inherited;
pub mod json;
pub mod llms;
mod members;
pub mod openapi;
pub mod package;
pub mod page;
mod reader;
pub mod search;
pub mod shown;
