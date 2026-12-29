extern crate proc_macro;

use std::mem;

#[test]
fn test_proc_macro_size() {
    assert_eq!(mem::size_of::<proc_macro::Span>(), 4);
    assert_eq!(mem::size_of::<Option<proc_macro::Span>>(), 4);
    assert_eq!(mem::size_of::<proc_macro::Group>(), 20);
    assert_eq!(mem::size_of::<proc_macro::Ident>(), 12);
    assert_eq!(mem::size_of::<proc_macro::Punct>(), 8);
    assert_eq!(mem::size_of::<proc_macro::Literal>(), 16);
    assert_eq!(mem::size_of::<proc_macro::TokenStream>(), 4);
}

#[test]
fn test_proc_macro2_wrapper_size_without_locations() {
    assert_eq!(mem::size_of::<rt_export_syn::proc_macro2::Span>(), 4);
    assert_eq!(
        mem::size_of::<Option<rt_export_syn::proc_macro2::Span>>(),
        8
    );
    assert_eq!(mem::size_of::<rt_export_syn::proc_macro2::Group>(), 24);
    assert_eq!(mem::size_of::<rt_export_syn::proc_macro2::Ident>(), 24);
    assert_eq!(mem::size_of::<rt_export_syn::proc_macro2::Punct>(), 12);
    assert_eq!(mem::size_of::<rt_export_syn::proc_macro2::Literal>(), 24);
    assert_eq!(
        mem::size_of::<rt_export_syn::proc_macro2::TokenStream>(),
        32
    );
}
