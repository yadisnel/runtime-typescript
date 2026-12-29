#[test]
fn issue1108() {
    let data = "impl<x<>>::x for";
    let _ = rt_export_syn::syn::parse_file(data);
}
