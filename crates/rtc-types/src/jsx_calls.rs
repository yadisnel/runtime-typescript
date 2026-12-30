//! JSX as calls (042 FR-002, R2). An element becomes the call of a function with the values of its attributes and its
//! children, in their order, that gives an element with the function that writes it: the fixed HTML between two values is
//! one text, and each value has the function that escapes it where it is. What is written inside a tag is part of the
//! function of that tag, and the component of an element is called while that element is written. What is made here is
//! checked as any other code, in the place of the element, so no other pass knows of JSX. The promise of an element goes
//! through `@waiting`, so a page without one has no code that waits (FR-011).
//!
//! `<li class={kind}>Total: {total}<Star of={one} /></li>` becomes, with `@` before the names that no program writes:
//!
//! ```ts
//! ((@0: string, @1: JSX.Element, @2: StarProps) => @element((@to) => {
//!   @raw(@to, "<li");
//!   @attribute(@to, "class", @0);
//!   @raw(@to, ">Total: ");
//!   @child(@to, @1);
//!   @component(@to, () => Star(@2));
//!   @raw(@to, "</li>");
//! }))(kind, total, { of: one })
//! ```

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{
    Expr, ExprOrSpread, JSXAttr, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXElementName, JSXExpr,
    JSXFragment, JSXMemberExpr, JSXObject, MemberExpr, MemberProp, PropOrSpread, Stmt,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk_mut::{change_expression, change_expressions};

use crate::binder::{Checker, SymbolKind};
use crate::intern::{TypeId, well_known};
use crate::ir::{ModuleIr, Program};
use crate::jsx::{attribute_name, written_children};
use crate::jsx_html::{self, Written};
use crate::jsx_tree::Tree;

/// The module with the functions that the elements call.
const ELEMENTS: &str = "rt:ui/elements.ts";
/// The functions of that module.
const FUNCTIONS: [&str; 11] =
    ["element", "waiting", "raw", "child", "rawChild", "component", "attribute", "truth", "url", "urls", "style"];
const CHILDREN: &str = "children";
/// Where the function of an element writes.
const TO: &str = "@to";
/// The type of an element.
const ELEMENT: &str = "@Element";

/// What the check of an element found, which its calls need.
#[derive(Clone, Debug, Default)]
pub(crate) struct Known {
    /// The type of its props.
    pub props: Option<TypeId>,
    /// The type of each attribute of an element of HTML: those written, and those of its spreads.
    pub attributes: Vec<(String, TypeId)>,
    /// The type of the component, when its name is not that of a declared function.
    pub component: Option<TypeId>,
    /// Whether the component gives the promise of an element.
    pub waits: bool,
}

/// The JSX of a program while it is checked, and the calls that take its place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Elements {
    /// What is known of the outermost element that is being checked and of those inside.
    pub known: HashMap<Span, Known>,
    /// The children that are the promise of an element.
    pub promised: HashSet<Span>,
    /// How many elements are around the one being checked.
    pub depth: usize,
    /// By file and place.
    pub calls: HashMap<(usize, Span), Expr>,
}

/// The function of an element while it is made.
#[derive(Default)]
struct Body {
    /// Its parameters with their types, and the values for them.
    params: Vec<(String, Option<String>)>,
    values: Vec<Expr>,
    stmts: Vec<Stmt>,
    /// The fixed HTML that is not written yet.
    fixed: String,
}

struct Calls<'k> {
    known: &'k HashMap<Span, Known>,
    promised: &'k HashSet<Span>,
    tree: Tree,
    /// The types that the parameters name.
    types: Vec<TypeId>,
    /// How many parameters there are.
    params: usize,
}

impl Checker {
    /// Makes the calls for `expr`, an element with no other around, and checks them in its place. Without the module of
    /// the functions, as in a program that is only checked, or with an error, there are none.
    pub(crate) fn jsx_calls(&mut self, expr: &Expr, element: TypeId, reported: usize) {
        let known = std::mem::take(&mut self.declared.elements.known);
        let promised = std::mem::take(&mut self.declared.elements.promised);
        if self.diagnostics.len() > reported {
            return;
        }
        let Some(module) = self.modules.iter().position(|module| module.name == ELEMENTS) else { return };
        let tree = Tree::new(expr.span().lo);
        let mut calls = Calls { known: &known, promised: &promised, tree, types: Vec::new(), params: 0 };
        let made = calls.of(expr);
        let types = calls.types;
        self.push_scope();
        self.declare_type(ELEMENT, element);
        for (at, ty) in types.into_iter().enumerate() {
            self.declare_type(&type_name(at), ty);
        }
        for name in FUNCTIONS {
            if let Some(symbol) = self.exported(module, name, 0).and_then(|found| found.value) {
                self.name_symbol(&format!("@{name}"), symbol);
            }
        }
        let before = self.diagnostics.len();
        self.check_expr(&made, Some(element));
        self.pop_scope();
        let file = self.file;
        if self.diagnostics.len() == before {
            if !self.modules[file].imports.contains(&module) {
                self.modules[file].imports.push(module);
            }
            self.declared.elements.calls.insert((file, expr.span()), made);
        }
    }

    /// Whether the component `name` is called by its name, as a function or a constant of the program is.
    pub(crate) fn is_declared_component(&self, name: &JSXElementName) -> bool {
        let JSXElementName::Ident(name) = name else { return false };
        let kind = self.lookup(&name.sym).map(|symbol| self.symbols[symbol].kind);
        matches!(kind, Some(SymbolKind::Function | SymbolKind::Const))
    }
}

/// Puts the calls of each element in its place.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    let mut elements = std::mem::take(&mut program.elements);
    if elements.is_empty() {
        return;
    }
    for module in modules {
        change_expressions(&mut module.ast, &mut |expr| {
            if matches!(expr, Expr::JSXElement(_) | Expr::JSXFragment(_))
                && let Some(calls) = elements.remove(&(module.file, expr.span()))
            {
                *expr = calls;
            }
        });
    }
}

fn type_name(at: usize) -> String {
    format!("@Type{at}")
}

/// The expression that names a component.
#[must_use]
pub fn component_expression(name: &JSXElementName) -> Option<Expr> {
    match name {
        JSXElementName::Ident(name) => Some(Expr::Ident(name.clone())),
        JSXElementName::JSXMemberExpr(member) => Some(member_expression(member)),
        JSXElementName::JSXNamespacedName(_) => None,
    }
}

fn member_expression(member: &JSXMemberExpr) -> Expr {
    let object = match &member.obj {
        JSXObject::Ident(name) => Expr::Ident(name.clone()),
        JSXObject::JSXMemberExpr(inner) => member_expression(inner),
    };
    let prop = MemberProp::Ident(member.prop.clone());
    Expr::Member(MemberExpr { span: member.span, obj: Box::new(object), prop })
}

/// The tag of an element of HTML.
#[must_use]
pub fn html_tag(name: &JSXElementName) -> Option<String> {
    match name {
        JSXElementName::Ident(tag) => {
            let is_html = tag.sym.starts_with(|c: char| c.is_ascii_lowercase()) || tag.sym.contains('-');
            is_html.then(|| tag.sym.to_string())
        }
        JSXElementName::JSXNamespacedName(name) => Some(format!("{}:{}", name.ns.sym, name.name.sym)),
        JSXElementName::JSXMemberExpr(_) => None,
    }
}

impl Calls<'_> {
    /// What takes the place of `expr`: the calls of an element, or the same code with those of the elements inside.
    fn of(&mut self, expr: &Expr) -> Expr {
        let mut changed = expr.clone();
        change_expression(&mut changed, &mut |part| {
            let made = match part {
                Expr::JSXElement(element) => self.element(element),
                Expr::JSXFragment(fragment) => self.fragment(fragment),
                _ => return,
            };
            *part = made;
        });
        changed
    }

    /// What takes the place of `expr` as a child: an element, also for the promise of one.
    fn child_of(&mut self, expr: &Expr) -> Expr {
        let made = self.of(expr);
        if self.promised.contains(&expr.span()) { self.waiting(made) } else { made }
    }

    /// The element that writes what the promise `value` gives.
    fn waiting(&mut self, value: Expr) -> Expr {
        let callee = self.tree.name("@waiting");
        self.tree.call(callee, vec![value], None)
    }

    fn element(&mut self, element: &JSXElement) -> Expr {
        let mut body = Body::default();
        self.write_element(&mut body, element);
        self.finish(body)
    }

    fn fragment(&mut self, fragment: &JSXFragment) -> Expr {
        let mut body = Body::default();
        self.write_children(&mut body, &fragment.children);
        self.finish(body)
    }

    /// The element that `body` writes.
    fn finish(&mut self, mut body: Body) -> Expr {
        self.flush(&mut body);
        let writer = self.tree.doing(&[(TO.to_owned(), None)], body.stmts);
        let callee = self.tree.name("@element");
        let made = self.tree.call(callee, vec![writer], None);
        if body.params.is_empty() {
            return made;
        }
        let function = self.tree.giving(&body.params, made);
        let function = self.tree.paren(function);
        self.tree.call(function, body.values, None)
    }

    /// Writes the fixed HTML so far.
    fn flush(&mut self, body: &mut Body) {
        if !body.fixed.is_empty() {
            let text = std::mem::take(&mut body.fixed);
            let text = self.tree.text(&text);
            self.write(body, "raw", vec![text]);
        }
    }

    /// Calls `function` with where to write and `args`, after what is written before.
    fn write(&mut self, body: &mut Body, function: &str, args: Vec<Expr>) {
        self.flush(body);
        let args = [self.tree.name(TO)].into_iter().chain(args).collect();
        let call = self.tree.write(&format!("@{function}"), args);
        body.stmts.push(call);
    }

    /// The name of the type `ty` for a parameter.
    fn type_of(&mut self, ty: TypeId) -> String {
        let at = self.types.iter().position(|known| *known == ty).unwrap_or_else(|| {
            self.types.push(ty);
            self.types.len() - 1
        });
        type_name(at)
    }

    /// The parameter that has `value`, whose type is the one named `ty`.
    fn param(&mut self, body: &mut Body, ty: String, value: Expr) -> String {
        let name = format!("@{}", self.params);
        self.params += 1;
        body.params.push((name.clone(), Some(ty)));
        body.values.push(value);
        name
    }

    fn write_element(&mut self, body: &mut Body, element: &JSXElement) {
        let known = self.known.get(&element.span).cloned().unwrap_or_default();
        let Some(tag) = html_tag(&element.opening.name) else {
            return self.write_component(body, element, &known);
        };
        body.fixed.push('<');
        body.fixed.push_str(&tag);
        let children = self.write_attributes(body, element, &known);
        body.fixed.push('>');
        if jsx_html::is_void(&tag) {
            return;
        }
        let is_empty = written_children(&element.children).is_empty();
        if jsx_html::drops_line_break(&tag) && (children.is_some() || !is_empty) {
            body.fixed.push('\n');
        }
        match children.filter(|_| is_empty) {
            Some(children) if jsx_html::is_raw(&tag) => self.write(body, "rawChild", vec![children]),
            Some(children) => self.write(body, "child", vec![children]),
            None if jsx_html::is_raw(&tag) => self.write_raw(body, &element.children),
            None => self.write_children(body, &element.children),
        }
        body.fixed.push_str("</");
        body.fixed.push_str(&tag);
        body.fixed.push('>');
    }

    /// Writes the attributes. With a spread they are those of an object, which may have the children too.
    fn write_attributes(&mut self, body: &mut Body, element: &JSXElement, known: &Known) -> Option<Expr> {
        let attrs = &element.opening.attrs;
        if !attrs.iter().any(|attr| matches!(attr, JSXAttrOrSpread::SpreadElement(_))) {
            let mut children = None;
            for attr in attrs {
                let JSXAttrOrSpread::JSXAttr(attr) = attr else { continue };
                if attribute_name(&attr.name).0 == CHILDREN {
                    let value = attr.value.as_ref().and_then(|value| self.value(value))?;
                    let param = self.param(body, ELEMENT.to_owned(), value);
                    children = Some(self.tree.name(&param));
                } else {
                    self.write_attribute(body, attr, known);
                }
            }
            return children;
        }
        let given = self.props(element, &[]);
        let ty = self.type_of(known.props?);
        let object = self.param(body, ty, given);
        let mut children = None;
        for (prop, _) in &known.attributes {
            let of = self.tree.name(&object);
            let value = self.tree.member(of, prop);
            if prop == CHILDREN {
                children = Some(value);
            } else {
                self.write_value(body, prop, value);
            }
        }
        children
    }

    fn write_attribute(&mut self, body: &mut Body, attr: &JSXAttr, known: &Known) {
        let prop = attribute_name(&attr.name).0;
        let (name, how) = (jsx_html::attribute(&prop), jsx_html::written(&prop));
        let is_url = matches!(how, Written::Url | Written::Urls);
        match &attr.value {
            _ if how == Written::Handler => {}
            None if how == Written::Truth => body.fixed.extend([" ", name.as_str(), "=\"true\""]),
            None => body.fixed.extend([" ", name.as_str()]),
            Some(JSXAttrValue::Str(text)) => {
                let text = text.value.to_string_lossy();
                if is_url && text.contains(':') {
                    let value = self.tree.text(&text);
                    return self.write_value(body, &prop, value);
                }
                body.fixed.extend([" ", name.as_str(), "=\"", &jsx_html::escaped_value(&text), "\""]);
            }
            Some(value) => {
                let Some(value) = self.value(value) else { return };
                let ty = known.attributes.iter().find(|(known, _)| *known == prop);
                let ty = self.type_of(ty.map_or(well_known::UNKNOWN, |(_, ty)| *ty));
                let param = self.param(body, ty, value);
                let value = self.tree.name(&param);
                self.write_value(body, &prop, value);
            }
        }
    }

    /// Writes the attribute of `prop` with `value`.
    fn write_value(&mut self, body: &mut Body, prop: &str, value: Expr) {
        let function = match jsx_html::written(prop) {
            Written::Handler => return,
            Written::Style => return self.write(body, "style", vec![value]),
            Written::Plain => "attribute",
            Written::Truth => "truth",
            Written::Url => "url",
            Written::Urls => "urls",
        };
        let name = self.tree.text(&jsx_html::attribute(prop));
        self.write(body, function, vec![name, value]);
    }

    /// Writes the children of a `script` or of a `style` as one value: two texts may end the element together.
    fn write_raw(&mut self, body: &mut Body, children: &[JSXElementChild]) {
        let mut parts = Vec::new();
        self.raw_parts(children, &mut parts);
        if parts.is_empty() {
            return;
        }
        let list = self.tree.list(parts);
        let param = self.param(body, ELEMENT.to_owned(), list);
        let value = self.tree.name(&param);
        self.write(body, "rawChild", vec![value]);
    }

    fn raw_parts(&mut self, children: &[JSXElementChild], parts: &mut Vec<ExprOrSpread>) {
        for child in written_children(children) {
            match child {
                JSXElementChild::JSXFragment(fragment) => self.raw_parts(&fragment.children, parts),
                child => parts.extend(self.child(child)),
            }
        }
    }

    /// Writes the children of a tag.
    fn write_children(&mut self, body: &mut Body, children: &[JSXElementChild]) {
        for child in children {
            let value = match child {
                JSXElementChild::JSXText(text) => {
                    let text = jsx_html::shown(&text.value.to_string_lossy());
                    body.fixed.push_str(&jsx_html::escaped(&text));
                    continue;
                }
                JSXElementChild::JSXElement(element) => {
                    self.write_element(body, element);
                    continue;
                }
                JSXElementChild::JSXFragment(fragment) => {
                    self.write_children(body, &fragment.children);
                    continue;
                }
                JSXElementChild::JSXExprContainer(container) => match &container.expr {
                    JSXExpr::Expr(expr) => self.child_of(expr),
                    JSXExpr::JSXEmptyExpr(_) => continue,
                },
                JSXElementChild::JSXSpreadChild(spread) => self.of(&spread.expr),
            };
            let param = self.param(body, ELEMENT.to_owned(), value);
            let value = self.tree.name(&param);
            self.write(body, "child", vec![value]);
        }
    }

    /// Writes what the component of `element` gives when it is called with its props.
    fn write_component(&mut self, body: &mut Body, element: &JSXElement, known: &Known) {
        let Some(mut callee) = component_expression(&element.opening.name) else { return };
        if let Some(ty) = known.component {
            let ty = self.type_of(ty);
            let param = self.param(body, ty, callee);
            callee = self.tree.name(&param);
        }
        let mut args = Vec::new();
        if let Some(props) = known.props {
            let given = self.props(element, &written_children(&element.children));
            let ty = self.type_of(props);
            let param = self.param(body, ty, given);
            args.push(self.tree.name(&param));
        }
        let mut call = self.tree.call(callee, args, element.opening.type_args.clone());
        if known.waits {
            call = self.waiting(call);
        }
        let call = self.tree.giving(&[], call);
        self.write(body, "component", vec![call]);
    }

    /// The object with the attributes of `element` and `children`.
    fn props(&mut self, element: &JSXElement, children: &[&JSXElementChild]) -> Expr {
        let mut props: Vec<PropOrSpread> = Vec::new();
        for attr in &element.opening.attrs {
            let attr = match attr {
                JSXAttrOrSpread::SpreadElement(spread) => {
                    let value = self.of(&spread.expr);
                    props.push(self.tree.spread(value));
                    continue;
                }
                JSXAttrOrSpread::JSXAttr(attr) => attr,
            };
            let value = match &attr.value {
                None => Some(self.tree.truth()),
                Some(value) => self.value(value),
            };
            let value = value.unwrap_or_else(|| self.tree.name("undefined"));
            props.push(self.tree.property(&attribute_name(&attr.name).0, value));
        }
        let mut given: Vec<ExprOrSpread> = children.iter().filter_map(|child| self.child(child)).collect();
        let is_alone = given.len() == 1 && given[0].spread.is_none();
        if is_alone && let Some(only) = given.pop() {
            props.push(self.tree.property(CHILDREN, *only.expr));
        } else if !given.is_empty() {
            let list = self.tree.list(given);
            props.push(self.tree.property(CHILDREN, list));
        }
        self.tree.object(props)
    }

    /// The value of an attribute.
    fn value(&mut self, value: &JSXAttrValue) -> Option<Expr> {
        Some(match value {
            JSXAttrValue::Str(text) => self.tree.text(&text.value.to_string_lossy()),
            JSXAttrValue::JSXExprContainer(container) => match &container.expr {
                JSXExpr::Expr(expr) => self.of(expr),
                JSXExpr::JSXEmptyExpr(_) => return None,
            },
            JSXAttrValue::JSXElement(element) => self.element(element),
            JSXAttrValue::JSXFragment(fragment) => self.fragment(fragment),
        })
    }

    /// A child as a part of the prop `children`.
    fn child(&mut self, child: &JSXElementChild) -> Option<ExprOrSpread> {
        let (expr, spread) = match child {
            JSXElementChild::JSXText(text) => (self.tree.text(&jsx_html::shown(&text.value.to_string_lossy())), None),
            JSXElementChild::JSXExprContainer(container) => match &container.expr {
                JSXExpr::Expr(expr) => (self.child_of(expr), None),
                JSXExpr::JSXEmptyExpr(_) => return None,
            },
            JSXElementChild::JSXSpreadChild(spread) => (self.of(&spread.expr), Some(self.tree.span())),
            JSXElementChild::JSXElement(element) => (self.element(element), None),
            JSXElementChild::JSXFragment(fragment) => (self.fragment(fragment), None),
        };
        Some(ExprOrSpread { spread, expr: Box::new(expr) })
    }
}
