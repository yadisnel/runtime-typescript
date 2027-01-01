//! The tests of `resvg`, `usvg`, `roxmltree` and `simplecss`. The drawings with text are not here, because the import
//! has no fonts.

#[rustfmt::skip] mod css_declaration_tokenizer;
#[rustfmt::skip] mod css_select;
#[rustfmt::skip] mod css_selector_tokenizer;
#[rustfmt::skip] mod css_specificity;
#[rustfmt::skip] mod css_stylesheet;
mod limits;
#[rustfmt::skip] mod parser;
mod render;
#[rustfmt::skip] mod xml_api;
#[rustfmt::skip] mod xml_ast;
#[rustfmt::skip] mod xml_dom;
