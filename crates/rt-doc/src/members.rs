//! What can be used of a class or of an interface from outside, each member with its documentation.

use rt_lsp::handlers::bytes_of;
use rt_lsp::names::Place;
use rt_lsp::outline::What;
use rtc_swc::ast::{Class, ClassDecl, ClassMember, Expr, PropName, TsInterfaceDecl, TsTypeElement};

use crate::declared::{Declared, documented, line, of_member};

/// A member whose text starts at a byte.
fn member(text: &str, name: &str, what: What, signature: String, start: u32) -> Declared {
    let (doc, example) = documented(text, start);
    Declared { doc, example, start, ..Declared::plain(name.to_owned(), what, signature) }
}

/// The name of a property that is written as a name or as a text.
fn name_of(name: &PropName) -> Option<&str> {
    match name {
        PropName::Ident(ident) => Some(&ident.sym),
        PropName::Str(text) => text.value.as_str(),
        _ => None,
    }
}

pub(crate) fn of_class(text: &str, declared: &ClassDecl) -> Vec<Declared> {
    let class: &Class = &declared.class;
    let one = |item: &ClassMember| {
        let (name, what) = match item {
            ClassMember::Constructor(_) => ("constructor", What::Constructor),
            ClassMember::Method(method) => (name_of(&method.key)?, What::Method),
            ClassMember::ClassProp(prop) => (name_of(&prop.key)?, What::Property),
            _ => return None,
        };
        Some(member(text, name, what, of_member(text, item)?, Place::of(0, item).start))
    };
    class.body.iter().filter_map(one).collect()
}

pub(crate) fn of_interface(text: &str, interface: &TsInterfaceDecl) -> Vec<Declared> {
    let one = |item: &TsTypeElement| {
        let (key, what) = match item {
            TsTypeElement::TsPropertySignature(it) => (&it.key, What::Property),
            TsTypeElement::TsGetterSignature(it) => (&it.key, What::Property),
            TsTypeElement::TsMethodSignature(it) => (&it.key, What::Method),
            _ => return None,
        };
        let Expr::Ident(name) = &**key else { return None };
        Some(member(text, &name.sym, what, line(text, bytes_of(item)), Place::of(0, item).start))
    };
    interface.body.body.iter().filter_map(one).collect()
}
