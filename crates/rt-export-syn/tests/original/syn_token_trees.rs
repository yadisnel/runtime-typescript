use rt_export_syn::proc_macro2::TokenStream;
use rt_export_syn::quote::quote;
use rt_export_syn::syn::Lit;

#[test]
fn test_struct() {
    let input = "
        #[derive(Debug, Clone)]
        pub struct Item {
            pub ident: Ident,
            pub attrs: Vec<Attribute>,
        }
    ";

    snapshot!(input as TokenStream, @r##"
    TokenStream(
        `# [derive (Debug , Clone)] pub struct Item { pub ident : Ident , pub attrs : Vec < Attribute >, }`,
    )
    "##);
}

#[test]
fn test_literal_mangling() {
    let code = "0_4";
    let parsed: Lit = rt_export_syn::syn::parse_str(code).unwrap();
    assert_eq!(code, quote!(#parsed).to_string());
}
