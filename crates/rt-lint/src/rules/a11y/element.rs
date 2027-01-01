//! The JSX elements of a module, each with the one around it.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{
    Expr, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementName, JSXExpr, Lit, UnaryOp,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{self, Visit};

use crate::module::{Module, bare, bounds};
use crate::names::str_text;

/// What the tag of an element names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag<'a> {
    /// An element of HTML or SVG.
    Html(&'a str),
    /// A component of the standard library, with its name there.
    Library(&'a str),
    /// A component of the program, whose HTML the module does not say.
    Component,
}

/// What the tag of an element names in a module.
pub fn tag<'a>(module: &Module<'a>, element: &'a JSXElement) -> Tag<'a> {
    let JSXElementName::Ident(name) = &element.opening.name else { return Tag::Component };
    if name.sym.starts_with(|c: char| c.is_ascii_lowercase()) {
        return if name.sym.contains('-') { Tag::Component } else { Tag::Html(&name.sym) };
    }
    match module.imported_name(name) {
        Some((from, own)) if from.starts_with("rt:") => Tag::Library(own),
        _ => Tag::Component,
    }
}

/// An element.
#[derive(Clone, Copy, Debug)]
pub struct Element<'a> {
    pub node: &'a JSXElement,
    pub tag: Tag<'a>,
    /// The place in the list of the element around it.
    pub parent: Option<usize>,
}

/// The elements of a module, in the order of the text.
pub struct Tree<'m, 'a> {
    pub module: &'m Module<'a>,
    pub elements: Vec<Element<'a>>,
}

struct Gather<'t, 'm, 'a> {
    tree: &'t mut Tree<'m, 'a>,
    around: Option<usize>,
}

impl<'a> Visit<'a> for Gather<'_, '_, 'a> {
    fn jsx(&mut self, element: &'a JSXElement) {
        let own = self.tree.elements.len();
        let tag = tag(self.tree.module, element);
        self.tree.elements.push(Element { node: element, tag, parent: self.around });
        let around = self.around.replace(own);
        walk::walk_jsx(self, element);
        self.around = around;
    }
}

impl<'m, 'a> Tree<'m, 'a> {
    pub fn of(module: &'m Module<'a>) -> Self {
        let mut tree = Self { module, elements: Vec::new() };
        walk::walk_module(&mut Gather { tree: &mut tree, around: None }, module.ast);
        tree
    }

    /// The elements around one, from the nearest.
    pub fn around(&self, element: &Element<'a>) -> impl Iterator<Item = &Element<'a>> {
        let outer = |element: &&Element<'a>| element.parent.map(|parent| &self.elements[parent]);
        std::iter::successors(element.parent.map(|parent| &self.elements[parent]), outer)
    }

    /// The elements of HTML, each with its tag.
    pub fn html(&self) -> impl Iterator<Item = (&Element<'a>, &'a str)> {
        self.elements.iter().filter_map(|element| match element.tag {
            Tag::Html(tag) => Some((element, tag)),
            _ => None,
        })
    }

    /// The value of an attribute, when the module says it.
    pub fn text(&self, element: &Element<'a>, name: &str) -> Option<String> {
        constant(self.module, element.attr(name)?)
    }

    /// Whether an attribute is there with something in it, as far as the module says.
    pub fn is_given(&self, element: &Element<'a>, name: &str) -> bool {
        element.attr(name).is_some_and(|attr| constant(self.module, attr).is_none_or(|text| !text.trim().is_empty()))
    }

    /// Whether an element is hidden from the tools that read a page aloud.
    pub fn is_hidden(&self, element: &Element<'a>) -> bool {
        self.text(element, "aria-hidden").is_some_and(|text| text == "true")
    }

    /// A finding at the tag of an element.
    pub fn at_tag(&self, code: Code, message: impl Into<String>, element: &Element<'a>, label: &str) -> Diagnostic {
        self.module.finding(code, message, element.node.opening.name.span(), label)
    }

    /// A finding at a node.
    pub fn at(&self, code: Code, message: impl Into<String>, place: Span, label: &str) -> Diagnostic {
        self.module.finding(code, message, place, label)
    }
}

impl<'a> Element<'a> {
    /// The attributes written one by one, with their names.
    pub fn attrs(&self) -> impl Iterator<Item = (&'a str, &'a JSXAttr)> {
        self.node.opening.attrs.iter().filter_map(|attr| match attr {
            JSXAttrOrSpread::JSXAttr(attr) => match &attr.name {
                JSXAttrName::Ident(name) => Some((&*name.sym, attr)),
                JSXAttrName::JSXNamespacedName(_) => None,
            },
            JSXAttrOrSpread::SpreadElement(_) => None,
        })
    }

    /// The attribute of a name, which HTML writes in any case: `tabIndex` and `tabindex` are one.
    pub fn attr(&self, name: &str) -> Option<&'a JSXAttr> {
        self.attrs().find(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, attr)| attr)
    }

    pub fn has(&self, name: &str) -> bool {
        self.attr(name).is_some()
    }

    /// Whether it takes attributes that the module does not name.
    pub fn is_open(&self) -> bool {
        self.node.opening.attrs.iter().any(|attr| matches!(attr, JSXAttrOrSpread::SpreadElement(_)))
    }
}

/// The text of an attribute that is always the same; `true` when it has no value.
pub fn constant(module: &Module<'_>, attr: &JSXAttr) -> Option<String> {
    match &attr.value {
        None => Some("true".to_owned()),
        Some(JSXAttrValue::Str(text)) => Some(str_text(text).to_owned()),
        Some(JSXAttrValue::JSXExprContainer(value)) => match &value.expr {
            JSXExpr::Expr(value) => constant_value(module, value),
            JSXExpr::JSXEmptyExpr(_) => None,
        },
        Some(_) => None,
    }
}

fn constant_value(module: &Module<'_>, value: &Expr) -> Option<String> {
    match module.held(value) {
        Expr::Lit(Lit::Str(text)) => Some(str_text(text).to_owned()),
        Expr::Lit(Lit::Num(number)) => Some(rtc_types::number_text(number.value)),
        Expr::Lit(Lit::Bool(word)) => Some(word.value.to_string()),
        Expr::Tpl(template) if template.exprs.is_empty() => {
            Some(template.quasis.first()?.cooked.as_ref()?.as_str()?.to_owned())
        }
        Expr::Unary(unary) if unary.op == UnaryOp::Minus => match bare(&unary.arg) {
            Expr::Lit(Lit::Num(number)) => Some(rtc_types::number_text(-number.value)),
            _ => None,
        },
        _ => None,
    }
}

/// The value of an attribute as it is written.
pub fn written<'a>(module: &Module<'a>, attr: &JSXAttr) -> Option<&'a str> {
    let (start, end) = bounds(attr.value.as_ref()?);
    Some(module.slice(start, end))
}
