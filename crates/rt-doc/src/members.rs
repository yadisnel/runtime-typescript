//! What can be used of a class or of an interface from outside, each member with its documentation.

use rt_lsp::handlers::bytes_of;
use rt_lsp::names::Place;
use rt_lsp::outline::What;
use rtc_swc::ast::{
    Class, ClassMember, Decl, Expr, ParamOrTsParamProp, Pat, PropName, TsInterfaceDecl, TsParamPropParam,
    TsTypeElement, VarDeclarator,
};

use crate::declared::{Declared, documented, is_hidden, line, of_member};

/// The members of a class or of an interface; none of another declaration.
pub(crate) fn of(text: &str, decl: &Decl) -> Vec<Declared> {
    match decl {
        Decl::Class(class) => of_class(text, &class.class),
        Decl::TsInterface(interface) => of_interface(text, interface),
        _ => Vec::new(),
    }
}

/// The names of what a class or an interface extends, and that of the class of a value made with `new`.
pub(crate) fn parents<'d>(decl: &'d Decl) -> Vec<&'d str> {
    let name = |parent: &'d Expr| match parent {
        Expr::Ident(ident) => Some(&*ident.sym),
        _ => None,
    };
    match decl {
        Decl::Class(class) => class.class.super_class.iter().filter_map(|parent| name(parent)).collect(),
        Decl::Var(var) => match &*var.decls {
            [VarDeclarator { init: Some(value), .. }] => match &**value {
                Expr::New(made) => name(&made.callee).into_iter().collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        },
        Decl::TsInterface(interface) => interface.extends.iter().filter_map(|parent| name(&parent.expr)).collect(),
        _ => Vec::new(),
    }
}

/// A member whose text starts at a byte.
pub(crate) fn member(text: &str, name: &str, what: What, signature: String, start: u32) -> Declared {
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

pub(crate) fn of_class(text: &str, class: &Class) -> Vec<Declared> {
    let one = |item: &ClassMember| {
        let (name, what) = match item {
            ClassMember::Constructor(_) => ("constructor", What::Constructor),
            ClassMember::Method(method) => (name_of(&method.key)?, What::Method),
            ClassMember::ClassProp(prop) => (name_of(&prop.key)?, What::Property),
            _ => return None,
        };
        Some(member(text, name, what, of_member(text, item)?, Place::of(0, item).start))
    };
    let mut members: Vec<Declared> = class.body.iter().filter_map(one).collect();
    members.extend(class.body.iter().flat_map(|item| of_parameters(text, item)));
    members
}

/// The properties that the parameters of a constructor declare, which a class has also when its constructor is private.
fn of_parameters(text: &str, item: &ClassMember) -> Vec<Declared> {
    let ClassMember::Constructor(made) = item else { return Vec::new() };
    let one = |param: &ParamOrTsParamProp| {
        let ParamOrTsParamProp::TsParamProp(param) = param else { return None };
        let ident = match &param.param {
            TsParamPropParam::Ident(ident) => ident,
            TsParamPropParam::Assign(assign) => match &*assign.left {
                Pat::Ident(ident) => ident,
                _ => return None,
            },
        };
        let (whole, end) = (bytes_of(param), ident.type_ann.as_ref().map(|ty| bytes_of(ty.as_ref()).end));
        let signature = line(text, whole.start..end.unwrap_or(whole.end));
        let own = || member(text, &ident.id.sym, What::Property, signature, Place::of(0, param).start);
        (!is_hidden(param.accessibility)).then(own)
    };
    made.params.iter().filter_map(one).collect()
}

fn of_interface(text: &str, interface: &TsInterfaceDecl) -> Vec<Declared> {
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
