mod generated;

use rt_export_syn::proc_macro2::{Ident, Literal, TokenStream};
use rt_export_syn::syn::punctuated::Punctuated;
use std::fmt::{self, Debug};

pub struct Lite<'a, T: ?Sized> {
    value: &'a T,
}
pub fn Lite<T: ?Sized>(value: &T) -> Lite<'_, T> {
    Lite { value }
}

impl Debug for Lite<'_, bool> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}", self.value)
    }
}

impl Debug for Lite<'_, u32> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}", self.value)
    }
}

impl Debug for Lite<'_, usize> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}", self.value)
    }
}

impl Debug for Lite<'_, String> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{:?}", self.value)
    }
}

impl Debug for Lite<'_, Ident> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{:?}", self.value.to_string())
    }
}

impl Debug for Lite<'_, Literal> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}", self.value)
    }
}

impl Debug for Lite<'_, TokenStream> {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let string = self.value.to_string();
        if string.len() <= 80 {
            write!(formatter, "TokenStream(`{}`)", self.value)
        } else {
            formatter
                .debug_tuple("TokenStream")
                .field(&format_args!("`{}`", string))
                .finish()
        }
    }
}

impl<T> Debug for Lite<'_, &T>
where
    for<'b> Lite<'b, T>: Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        Debug::fmt(&Lite(*self.value), formatter)
    }
}

impl<T> Debug for Lite<'_, Box<T>>
where
    for<'b> Lite<'b, T>: Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        Debug::fmt(&Lite(&**self.value), formatter)
    }
}

impl<T> Debug for Lite<'_, Vec<T>>
where
    for<'b> Lite<'b, T>: Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.value.iter().map(Lite))
            .finish()
    }
}

impl<T, P> Debug for Lite<'_, Punctuated<T, P>>
where
    for<'b> Lite<'b, T>: Debug,
    for<'b> Lite<'b, P>: Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let mut list = formatter.debug_list();
        for pair in self.value.pairs() {
            let (node, punct) = pair.into_tuple();
            list.entry(&Lite(node));
            list.entries(punct.map(Lite));
        }
        list.finish()
    }
}

struct Present;

impl Debug for Present {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("Some")
    }
}

struct Option {
    present: bool,
}

impl Debug for Option {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(if self.present { "Some" } else { "None" })
    }
}
