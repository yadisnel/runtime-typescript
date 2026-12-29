// Assumes proc-macro2's "span-locations" feature is off.

use rt_export_syn::syn::{Expr, Item, Lit, Pat, Type};
use std::mem;

#[test]
fn test_expr_size() {
    assert_eq!(mem::size_of::<Expr>(), 168);
}

#[test]
fn test_item_size() {
    assert_eq!(mem::size_of::<Item>(), 360);
}

#[test]
fn test_type_size() {
    assert_eq!(mem::size_of::<Type>(), 248);
}

#[test]
fn test_pat_size() {
    assert_eq!(mem::size_of::<Pat>(), 184);
}

#[test]
fn test_lit_size() {
    assert_eq!(mem::size_of::<Lit>(), 24);
}
