//! The tests of `syn`, `quote` and `proc-macro2` at the imported commits.
#![recursion_limit = "1024"]

mod common;
mod debug;
#[macro_use]
mod snapshot;

mod proc_macro2_all;
mod proc_macro2_comments;
mod proc_macro2_format;
mod proc_macro2_marker;
mod proc_macro2_size;
mod quote_all;
mod syn_attribute;
mod syn_derive_input;
mod syn_expr;
mod syn_generics;
mod syn_grouping;
mod syn_ident;
mod syn_issue1108;
mod syn_issue1235;
mod syn_item;
mod syn_lit;
mod syn_meta;
mod syn_parse_buffer;
mod syn_parse_quote;
mod syn_parse_stream;
mod syn_pat;
mod syn_path;
mod syn_punctuated;
mod syn_receiver;
mod syn_shebang;
mod syn_size;
mod syn_stmt;
mod syn_token_trees;
mod syn_ty;
mod syn_visibility;
