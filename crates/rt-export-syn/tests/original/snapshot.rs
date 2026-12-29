use rt_export_syn::syn::parse::Result;
use std::str::FromStr;

macro_rules! snapshot {
    ($($args:tt)*) => {
        snapshot_impl!(() $($args)*)
    };
}

macro_rules! snapshot_impl {
    (($expr:ident) as $t:ty, @$snapshot:literal) => {
        let tokens = crate::snapshot::TryIntoTokens::try_into_tokens($expr).unwrap();
        let $expr: $t = rt_export_syn::syn::parse_quote!(#tokens);
        let debug = crate::debug::Lite(&$expr);
        crate::snapshot::is(&debug, $snapshot);
    };
    (($($expr:tt)*) as $t:ty, @$snapshot:literal) => {{
        let tokens = crate::snapshot::TryIntoTokens::try_into_tokens($($expr)*).unwrap();
        let syntax_tree: $t = rt_export_syn::syn::parse_quote!(#tokens);
        let debug = crate::debug::Lite(&syntax_tree);
        crate::snapshot::is(&debug, $snapshot);
        syntax_tree
    }};
    (($($expr:tt)*) , @$snapshot:literal) => {{
        let syntax_tree = $($expr)*;
        let debug = crate::debug::Lite(&syntax_tree);
        crate::snapshot::is(&debug, $snapshot);
        syntax_tree
    }};
    (($($expr:tt)*) $next:tt $($rest:tt)*) => {
        snapshot_impl!(($($expr)* $next) $($rest)*)
    };
}

pub trait TryIntoTokens {
    fn try_into_tokens(self) -> Result<rt_export_syn::proc_macro2::TokenStream>;
}

impl TryIntoTokens for &str {
    fn try_into_tokens(self) -> Result<rt_export_syn::proc_macro2::TokenStream> {
        let tokens = rt_export_syn::proc_macro2::TokenStream::from_str(self)?;
        Ok(tokens)
    }
}

impl TryIntoTokens for rt_export_syn::proc_macro2::TokenStream {
    fn try_into_tokens(self) -> Result<rt_export_syn::proc_macro2::TokenStream> {
        Ok(self)
    }
}

/// The lines of a snapshot without the indentation they share, nor the empty ones at its ends.
fn lines(text: &str) -> Vec<&str> {
    let is_blank = |line: &&str| line.trim().is_empty();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let shared = text
        .lines()
        .filter(|line| !is_blank(line))
        .map(indent)
        .min()
        .unwrap_or(0);
    let mut lines: Vec<&str> = text
        .lines()
        .skip_while(is_blank)
        .map(|line| line.get(shared..).unwrap_or(""))
        .collect();
    while lines.last().is_some_and(is_blank) {
        lines.pop();
    }
    lines
}

/// Compares what is printed with its snapshot, as `insta` does.
#[track_caller]
pub fn is(found: &dyn std::fmt::Debug, snapshot: &str) {
    let found = format!("{found:#?}");
    assert_eq!(lines(&found), lines(snapshot), "{found}");
}
