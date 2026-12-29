#[test]
fn test_basic() {
    let content = "#!/usr/bin/env rustx\nfn main() {}";
    let file = rt_export_syn::syn::parse_file(content).unwrap();
    snapshot!(file, @r##"
    File {
        shebang: Some("#!/usr/bin/env rustx"),
        items: [
            Item::Fn {
                vis: Visibility::Inherited,
                modifiers: FnModifiers,
                sig: Signature {
                    safety: Safety::Default,
                    ident: "main",
                    generics: Generics,
                    output: ReturnType::Default,
                },
                block: Block {
                    stmts: [],
                },
            },
        ],
    }
    "##);
}

#[test]
fn test_comment() {
    let content = "#!//am/i/a/comment\n[allow(dead_code)] fn main() {}";
    let file = rt_export_syn::syn::parse_file(content).unwrap();
    snapshot!(file, @r#"
    File {
        attrs: [
            Attribute {
                style: AttrStyle::Inner,
                meta: Meta::List {
                    path: Path {
                        segments: [
                            PathSegment {
                                ident: "allow",
                            },
                        ],
                    },
                    delimiter: MacroDelimiter::Paren,
                    tokens: TokenStream(`dead_code`),
                },
            },
        ],
        items: [
            Item::Fn {
                vis: Visibility::Inherited,
                modifiers: FnModifiers,
                sig: Signature {
                    safety: Safety::Default,
                    ident: "main",
                    generics: Generics,
                    output: ReturnType::Default,
                },
                block: Block {
                    stmts: [],
                },
            },
        ],
    }
    "#);
}
