use crate::syn::attr::Attribute;
use crate::syn::item::Item;
use alloc::string::String;
use alloc::vec::Vec;

ast_struct! {
    /// A complete file of Rust source code.
    ///
    /// Typically `File` objects are created with [`parse_file`].
    ///
    /// [`parse_file`]: crate::parse_file
    ///
    /// Parse a Rust source file into a `syn::File` and print out a debug
    /// representation of the syntax tree.
    ///
    /// Running with its own source code as input, this program prints output
    /// that begins with:
    pub struct File {
        pub shebang: Option<String>,
        pub frontmatter: Option<Frontmatter>,
        pub attrs: Vec<Attribute>,
        pub items: Vec<Item>,
    }
}

ast_struct! {
    /// A frontmatter section fenced by `---`.
    #[non_exhaustive]
    pub struct Frontmatter {}
}

pub(crate) mod parsing {
    use crate::syn::attr::Attribute;
    use crate::syn::error::Result;
    use crate::syn::file::File;
    use crate::syn::parse::{Parse, ParseStream};
    use alloc::vec::Vec;

    impl Parse for File {
        fn parse(input: ParseStream) -> Result<Self> {
            Ok(File {
                shebang: None,
                frontmatter: None,
                attrs: input.call(Attribute::parse_inner)?,
                items: {
                    let mut items = Vec::new();
                    while !input.is_empty() {
                        items.push(input.parse()?);
                    }
                    items
                },
            })
        }
    }
}

mod printing {
    use crate::proc_macro2::TokenStream;
    use crate::quote::{ToTokens, TokenStreamExt as _};
    use crate::syn::attr::FilterAttrs;
    use crate::syn::file::File;

    impl ToTokens for File {
        fn to_tokens(&self, tokens: &mut TokenStream) {
            tokens.append_all(self.attrs.inner());
            tokens.append_all(&self.items);
        }
    }
}
