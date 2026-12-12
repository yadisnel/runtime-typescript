//! JSX (007 T018, FR-001, FR-012): elements and fragments are checked against the `JSX` namespace that
//! `rt:ui/jsx-runtime` exports (`jsxImportSource: "rt:ui"`): an intrinsic element's props are its property of
//! `JSX.IntrinsicElements` (TS2339 for an unknown tag), a component's props are its first parameter and its result
//! must be a `JSX.Element` (TS2786); each attribute fits its prop (TS2322 at its name, also for one the props do not
//! have), a required prop left out is TS2741 at the tag, and an element is a `JSX.Element`.

use rtc_swc::ast::{
    Expr, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXElementName, JSXExpr, JSXFragment,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Property, Type, TypeId, well_known};

/// The module whose `JSX` namespace types the elements.
const RUNTIME: &str = "rt:ui/jsx-runtime";

impl Checker {
    /// The type `JSX.<member>` of the runtime's namespace, if the program has it.
    fn jsx_type(&self, member: &str) -> Option<TypeId> {
        let runtime = self.modules.iter().find(|m| {
            m.name.strip_suffix(".d.ts").or_else(|| m.name.strip_suffix(".ts")).is_some_and(|n| n == RUNTIME)
        });
        let index = runtime.and_then(|m| m.namespaces.get("JSX").copied()).or_else(|| self.lookup_namespace("JSX"))?;
        self.namespaces[index].get(member).copied()
    }

    /// A JSX element: its tag's props, its attributes and children checked; a `JSX.Element`.
    pub(crate) fn jsx_element(&mut self, element: &JSXElement) -> TypeId {
        let props = self.jsx_props(&element.opening.name);
        // Props that are not an object take no attributes one by one: the attributes together do not fit them.
        let shaped = props.and_then(|p| {
            let p = self.types.expand(p);
            match self.types.get(p) {
                Type::Object { properties, .. } => Some((p, properties.clone())),
                _ => None,
            }
        });
        let given = self.jsx_attributes(&element.opening.attrs, shaped.as_ref().map(|(p, _)| *p));
        if let (Some(props), None) = (props, &shaped)
            && props != well_known::ERROR
        {
            let properties = given.iter().map(|(name, ty)| Property::new(name.clone(), *ty)).collect();
            let attributes = self.types.intern(Type::Object { properties, calls: Vec::new() });
            let message = self.not_assignable(attributes, props, false);
            self.report(codes::NOT_ASSIGNABLE, element.opening.name.span(), message);
        }
        let given: Vec<String> = given.into_iter().map(|(name, _)| name).collect();
        let has_children = element
            .children
            .iter()
            .any(|c| !matches!(c, JSXElementChild::JSXText(t) if t.value.to_string_lossy().trim().is_empty()));
        self.jsx_children(&element.children);
        if let Some((props, properties)) = shaped {
            self.jsx_missing(props, &properties, &given, has_children, element.opening.name.span());
        }
        self.jsx_type("Element").unwrap_or(well_known::ERROR)
    }

    /// A fragment: its children checked; a `JSX.Element`.
    pub(crate) fn jsx_fragment(&mut self, fragment: &JSXFragment) -> TypeId {
        self.jsx_children(&fragment.children);
        self.jsx_type("Element").unwrap_or(well_known::ERROR)
    }

    /// The props a tag takes: an intrinsic element's from `JSX.IntrinsicElements`, a component's first parameter.
    fn jsx_props(&mut self, name: &JSXElementName) -> Option<TypeId> {
        let JSXElementName::Ident(tag) = name else { return None };
        let intrinsic = tag.sym.starts_with(|c: char| c.is_ascii_lowercase()) || tag.sym.contains('-');
        if intrinsic {
            let elements = self.jsx_type("IntrinsicElements")?;
            let props = self.property(elements, &tag.sym);
            if props.is_none() {
                // The official compiler puts this one at the `<` of the element.
                let at = Span { lo: tag.span.lo - rtc_swc::common::BytePos(1), hi: tag.span.hi };
                let message = format!("Property '{}' does not exist on type 'JSX.IntrinsicElements'.", tag.sym);
                self.report(codes::NO_PROPERTY, at, message);
            }
            return props;
        }
        let component = self.check_expr(&Expr::Ident(tag.clone()), None);
        if component == well_known::ERROR {
            return None;
        }
        let Some(signature) = self.first_signature(component) else {
            let message = format!("JSX element type '{}' does not have any construct or call signatures.", tag.sym);
            self.report_official(2604, tag.span, message);
            return None;
        };
        if let Some(element) = self.jsx_type("Element")
            && !self.assignable(signature.ret, element)
        {
            let message = format!("'{}' cannot be used as a JSX component.", tag.sym);
            self.report_official(2786, tag.span, message);
            return None;
        }
        // A component without parameters takes whatever attributes it is given.
        signature.params.first().map(|p| p.ty)
    }

    /// The attributes, each against its prop; the names given, with the types of their values.
    fn jsx_attributes(&mut self, attrs: &[JSXAttrOrSpread], props: Option<TypeId>) -> Vec<(String, TypeId)> {
        let mut given = Vec::new();
        for attr in attrs {
            let attr = match attr {
                JSXAttrOrSpread::JSXAttr(attr) => attr,
                JSXAttrOrSpread::SpreadElement(spread) => {
                    self.check_expr(&spread.expr, None);
                    continue;
                }
            };
            // A namespaced name (`data:role`) is one prop name, colon included.
            let (name, span) = match &attr.name {
                JSXAttrName::Ident(name) => (name.sym.to_string(), name.span),
                JSXAttrName::JSXNamespacedName(name) => (format!("{}:{}", name.ns.sym, name.name.sym), name.span()),
            };
            let wanted = props.and_then(|p| self.property(p, &name));
            let value = self.jsx_value(attr.value.as_ref(), wanted);
            given.push((name.clone(), self.types.widen(value)));
            let Some(props) = props else { continue };
            match wanted {
                Some(wanted) if !self.assignable(value, wanted) => {
                    let message = self.not_assignable(value, wanted, false);
                    self.report(codes::NOT_ASSIGNABLE, span, message);
                }
                Some(_) => {}
                None => {
                    let shown = self.types.display(props);
                    let message = format!("Property '{name}' does not exist on type '{shown}'.");
                    self.report(codes::NOT_ASSIGNABLE, span, message);
                }
            }
        }
        given
    }

    /// The type of an attribute's value: `true` with none, a string literal, an expression read with the prop's type
    /// as context, or an element.
    fn jsx_value(&mut self, value: Option<&JSXAttrValue>, wanted: Option<TypeId>) -> TypeId {
        match value {
            None => well_known::TRUE,
            Some(JSXAttrValue::Str(s)) => {
                self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned()))
            }
            Some(JSXAttrValue::JSXExprContainer(container)) => match &container.expr {
                JSXExpr::Expr(expr) => self.check_expr(expr, wanted),
                JSXExpr::JSXEmptyExpr(_) => well_known::UNDEFINED,
            },
            Some(JSXAttrValue::JSXElement(element)) => self.jsx_element(element),
            Some(JSXAttrValue::JSXFragment(fragment)) => self.jsx_fragment(fragment),
        }
    }

    fn jsx_children(&mut self, children: &[JSXElementChild]) {
        for child in children {
            match child {
                JSXElementChild::JSXExprContainer(container) => {
                    if let JSXExpr::Expr(expr) = &container.expr {
                        self.check_expr(expr, None);
                    }
                }
                JSXElementChild::JSXSpreadChild(spread) => {
                    self.check_expr(&spread.expr, None);
                }
                JSXElementChild::JSXElement(element) => {
                    self.jsx_element(element);
                }
                JSXElementChild::JSXFragment(fragment) => {
                    self.jsx_fragment(fragment);
                }
                JSXElementChild::JSXText(_) => {}
            }
        }
    }

    /// TS2741 at the tag for the first required prop left out; `children` is given by the element's children, which
    /// the props must then take (TS2322).
    fn jsx_missing(&mut self, props: TypeId, properties: &[Property], given: &[String], has_children: bool, at: Span) {
        if has_children && properties.iter().all(|p| p.name != "children") {
            let shown = self.types.display(props);
            let message = format!("Property 'children' does not exist on type '{shown}'.");
            self.report(codes::NOT_ASSIGNABLE, at, message);
            return;
        }
        let missing = properties
            .iter()
            .find(|p| !p.optional && !given.contains(&p.name) && (!has_children || p.name != "children"));
        if let Some(missing) = missing {
            let shown = self.types.display(props);
            let message =
                format!("Property '{}' is missing in type '{{}}' but required in type '{shown}'.", missing.name);
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
    }
}
