//! The JSX of an island as calls of `std/ui/client/elements.ts`. An element becomes a function that puts it in
//! the page: the first time it takes the nodes that the server wrote, in the order in which this writes them.

use std::collections::HashMap;

use rtc_swc::ast::{
    Expr, ExprOrSpread, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXExpr, JSXFragment, PropOrSpread,
    Stmt,
};
use rtc_swc::common::{DUMMY_SP, Span, Spanned};
use rtc_types::jsx::{attribute_name, written_children};
use rtc_types::jsx_calls::{component_expression, html_tag};
use rtc_types::jsx_html::{self, Written};

use crate::tree;

const CHILDREN: &str = "children";

/// What is put in the page after something else, and where.
struct Body<'n> {
    /// The name of the place.
    to: &'n str,
    stmts: Vec<Stmt>,
}

/// Writes the elements of a module.
#[derive(Debug)]
pub(crate) struct Elements<'f> {
    /// How many variables there are.
    made: u32,
    /// The names of the properties of each object that an element takes its attributes from.
    spreads: &'f HashMap<Span, Vec<String>>,
}

/// Where the value of an attribute comes from.
enum Source {
    /// The attribute has no value.
    Alone,
    Text(String),
    Value(Expr),
}

impl<'f> Elements<'f> {
    pub fn new(spreads: &'f HashMap<Span, Vec<String>>) -> Self {
        Self { made: 0, spreads }
    }

    fn variable(&mut self) -> String {
        self.made += 1;
        format!("@{}", self.made)
    }

    /// What takes the place of `element`, whose expressions are JavaScript by now.
    pub fn element(&mut self, element: &JSXElement) -> Expr {
        self.view(|elements, body| elements.write_element(body, element))
    }

    pub fn fragment(&mut self, fragment: &JSXFragment) -> Expr {
        self.view(|elements, body| elements.write_children(body, &fragment.children))
    }

    /// `element((to) => { … })`
    fn view(&mut self, write: impl FnOnce(&mut Self, &mut Body<'_>)) -> Expr {
        let to = self.variable();
        let mut body = Body { to: &to, stmts: Vec::new() };
        write(self, &mut body);
        let stmts = body.stmts;
        tree::runtime("element", vec![tree::doing(&[&to], stmts)])
    }

    fn write_element(&mut self, body: &mut Body<'_>, element: &JSXElement) {
        let Some(tag) = html_tag(&element.opening.name) else {
            return self.write_component(body, element);
        };
        let place = self.variable();
        let open = body.runtime("open", vec![tree::text(&tag)]);
        body.stmts.push(tree::constant(&place, open));
        let mut inside = Body { to: &place, stmts: Vec::new() };
        let children = self.write_attributes(&mut inside, element);
        let is_empty = written_children(&element.children).is_empty();
        if jsx_html::is_void(&tag) {
            body.stmts.append(&mut inside.stmts);
            return;
        }
        if jsx_html::holds_text(&tag) {
            let value = match children.filter(|_| is_empty) {
                Some(children) => children,
                None => tree::list(self.parts(&element.children)),
            };
            inside.call("texts", vec![tree::giving(&[], value)]);
        } else if let Some(children) = children.filter(|_| is_empty) {
            inside.call("child", vec![tree::giving(&[], children)]);
        } else {
            self.write_children(&mut inside, &element.children);
        }
        inside.call("close", Vec::new());
        body.stmts.append(&mut inside.stmts);
    }

    /// Writes the attributes, and gives the value of `children` when it is one of them. The last value of a name is the one
    /// that counts.
    fn write_attributes(&mut self, body: &mut Body<'_>, element: &JSXElement) -> Option<Expr> {
        let mut all: Vec<(String, Source)> = Vec::new();
        let mut set = |name: String, source: Source| {
            all.retain(|(known, _)| *known != name);
            all.push((name, source));
        };
        for attr in &element.opening.attrs {
            match attr {
                JSXAttrOrSpread::SpreadElement(spread) => {
                    let object = self.variable();
                    body.stmts.push(tree::constant(&object, spread.expr.as_ref().clone()));
                    for name in self.spreads.get(&spread.expr.span()).into_iter().flatten() {
                        set(name.clone(), Source::Value(tree::member(tree::name(&object), name)));
                    }
                }
                JSXAttrOrSpread::JSXAttr(attr) => {
                    let source = match &attr.value {
                        None => Source::Alone,
                        Some(JSXAttrValue::Str(text)) => Source::Text(text.value.to_string_lossy().into_owned()),
                        Some(value) => {
                            let Some(value) = self.value(value) else { continue };
                            Source::Value(value)
                        }
                    };
                    set(attribute_name(&attr.name).0, source);
                }
            }
        }
        let mut children = None;
        // A field takes its value as its type and its limits say.
        all.sort_by_key(|(name, _)| is_state(name));
        for (prop, source) in all {
            if prop == CHILDREN {
                children = Some(plain(source));
            } else {
                write_attribute(body, &prop, source);
            }
        }
        children
    }

    fn write_children(&mut self, body: &mut Body<'_>, children: &[JSXElementChild]) {
        // Two texts that follow one another are one node.
        let mut written = String::new();
        for child in children {
            if let JSXElementChild::JSXText(text) = child {
                written.push_str(&jsx_html::shown(&text.value.to_string_lossy()));
                continue;
            }
            body.text(&mut written);
            match child {
                JSXElementChild::JSXElement(element) => self.write_element(body, element),
                JSXElementChild::JSXFragment(fragment) => self.write_children(body, &fragment.children),
                JSXElementChild::JSXExprContainer(container) => {
                    if let JSXExpr::Expr(expr) = &container.expr {
                        body.call("child", vec![tree::giving(&[], expr.as_ref().clone())]);
                    }
                }
                JSXElementChild::JSXSpreadChild(spread) => {
                    body.call("child", vec![tree::giving(&[], spread.expr.as_ref().clone())]);
                }
                JSXElementChild::JSXText(_) => {}
            }
        }
        body.text(&mut written);
    }

    fn write_component(&mut self, body: &mut Body<'_>, element: &JSXElement) {
        let Some(callee) = component_expression(&element.opening.name) else { return };
        let mut props: Vec<PropOrSpread> = Vec::new();
        for attr in &element.opening.attrs {
            match attr {
                JSXAttrOrSpread::SpreadElement(spread) => props.push(tree::spread(spread.expr.as_ref().clone())),
                JSXAttrOrSpread::JSXAttr(attr) => {
                    let value = match &attr.value {
                        None => tree::truth(true),
                        Some(value) => self.value(value).unwrap_or_else(|| tree::name("undefined")),
                    };
                    let prop = self.prop(body, &attribute_name(&attr.name).0, value);
                    props.push(prop);
                }
            }
        }
        let mut children = self.parts(&element.children);
        let is_alone = children.len() == 1 && children[0].spread.is_none();
        if is_alone && let Some(only) = children.pop() {
            let prop = self.prop(body, CHILDREN, *only.expr);
            props.push(prop);
        } else if !children.is_empty() {
            let prop = self.prop(body, CHILDREN, tree::list(children));
            props.push(prop);
        }
        let call = tree::call(callee, vec![tree::object(props)]);
        body.call("component", vec![tree::giving(&[], call)]);
    }

    /// The property `name` of the props of a component. A value that reads signals is read again each time, and one that
    /// calls something runs again only when what it reads changes.
    fn prop(&mut self, body: &mut Body<'_>, name: &str, value: Expr) -> PropOrSpread {
        if is_fixed(&value) {
            return tree::property(name, value);
        }
        if is_read(&value) {
            return tree::getter(name, value);
        }
        let known = self.variable();
        let computed = tree::runtime("computed", vec![tree::giving(&[], value)]);
        body.stmts.push(tree::constant(&known, computed));
        tree::getter(name, tree::call(tree::name(&known), Vec::new()))
    }

    /// The children of a tag as the elements of a list.
    fn parts(&mut self, children: &[JSXElementChild]) -> Vec<ExprOrSpread> {
        let mut parts = Vec::new();
        for child in written_children(children) {
            let (expr, spread) = match child {
                JSXElementChild::JSXText(text) => (tree::text(&jsx_html::shown(&text.value.to_string_lossy())), None),
                JSXElementChild::JSXExprContainer(container) => match &container.expr {
                    JSXExpr::Expr(expr) => (expr.as_ref().clone(), None),
                    JSXExpr::JSXEmptyExpr(_) => continue,
                },
                JSXElementChild::JSXSpreadChild(spread) => (spread.expr.as_ref().clone(), Some(DUMMY_SP)),
                JSXElementChild::JSXElement(element) => (self.element(element), None),
                JSXElementChild::JSXFragment(fragment) => (self.fragment(fragment), None),
            };
            parts.push(ExprOrSpread { spread, expr: Box::new(expr) });
        }
        parts
    }

    fn value(&mut self, value: &JSXAttrValue) -> Option<Expr> {
        Some(match value {
            JSXAttrValue::Str(text) => tree::text(&text.value.to_string_lossy()),
            JSXAttrValue::JSXExprContainer(container) => match &container.expr {
                JSXExpr::Expr(expr) => expr.as_ref().clone(),
                JSXExpr::JSXEmptyExpr(_) => return None,
            },
            JSXAttrValue::JSXElement(element) => self.element(element),
            JSXAttrValue::JSXFragment(fragment) => self.fragment(fragment),
        })
    }
}

impl Body<'_> {
    /// The call of a function of the runtime that takes the place first.
    fn runtime(&self, function: &str, args: Vec<Expr>) -> Expr {
        tree::runtime(function, [tree::name(self.to)].into_iter().chain(args).collect())
    }

    fn call(&mut self, function: &str, args: Vec<Expr>) {
        let call = self.runtime(function, args);
        self.stmts.push(tree::statement(call));
    }

    fn text(&mut self, written: &mut String) {
        if !written.is_empty() {
            self.call("text", vec![tree::text(written)]);
            written.clear();
        }
    }
}

fn plain(source: Source) -> Expr {
    match source {
        Source::Alone => tree::truth(true),
        Source::Text(text) => tree::text(&text),
        Source::Value(value) => value,
    }
}

/// Whether an attribute says only the first state of an element, which has the later ones in a property.
fn is_state(name: &str) -> bool {
    matches!(name, "value" | "checked" | "muted")
}

fn write_attribute(body: &mut Body<'_>, prop: &str, source: Source) {
    let how = jsx_html::written(prop);
    let name = jsx_html::attribute(prop);
    if how == Written::Handler {
        let event = prop.strip_prefix("on").unwrap_or(prop).to_ascii_lowercase();
        return body.call("on", vec![tree::text(&event), tree::giving(&[], plain(source))]);
    }
    // What never changes is what the server wrote. A URL may be one that the page does not take.
    let is_url = matches!(how, Written::Url | Written::Urls);
    let fixed = match &source {
        Source::Alone => Some(if how == Written::Truth { "true" } else { "" }),
        Source::Text(text) => Some(text.as_str()).filter(|text| !(is_url && text.contains(':'))),
        Source::Value(_) => None,
    };
    if let Some(fixed) = fixed.filter(|_| !is_state(&name)) {
        return body.call("fixed", vec![tree::text(&name), tree::text(fixed)]);
    }
    let read = tree::giving(&[], plain(source));
    let function = match how {
        Written::Style => return body.call("style", vec![read]),
        Written::Truth => "truth",
        Written::Url => "url",
        Written::Urls => "urls",
        Written::Plain | Written::Handler => "attribute",
    };
    body.call(function, vec![tree::text(&name), read]);
}

/// Whether `value` is the same each time that it is read.
fn is_fixed(value: &Expr) -> bool {
    match value {
        Expr::Lit(_) | Expr::Arrow(_) | Expr::Fn(_) | Expr::Ident(_) | Expr::This(_) => true,
        Expr::Paren(paren) => is_fixed(&paren.expr),
        Expr::Unary(unary) => is_fixed(&unary.arg),
        // An element that nobody put in the page yet.
        Expr::Call(call) => {
            matches!(&call.callee, rtc_swc::ast::Callee::Expr(callee) if matches!(callee.as_ref(), Expr::Ident(name) if &*name.sym == "@element"))
        }
        _ => false,
    }
}

/// Whether `value` only reads: the properties of names, and signals.
fn is_read(value: &Expr) -> bool {
    match value {
        Expr::Member(member) => {
            is_read(&member.obj)
                && !matches!(&member.prop, rtc_swc::ast::MemberProp::Computed(key) if !is_read(&key.expr))
        }
        Expr::Bin(binary) => is_read(&binary.left) && is_read(&binary.right),
        Expr::Cond(cond) => is_read(&cond.test) && is_read(&cond.cons) && is_read(&cond.alt),
        Expr::Unary(unary) => is_read(&unary.arg),
        Expr::Tpl(template) => template.exprs.iter().all(|expr| is_read(expr)),
        Expr::Paren(paren) => is_read(&paren.expr),
        Expr::Call(call) => {
            is_fixed(value)
                || call.args.is_empty()
                    && matches!(&call.callee, rtc_swc::ast::Callee::Expr(callee) if matches!(callee.as_ref(), Expr::Ident(_)))
        }
        _ => is_fixed(value),
    }
}
