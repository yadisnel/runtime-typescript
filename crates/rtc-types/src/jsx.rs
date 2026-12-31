//! JSX: elements and fragments are checked against the `JSX` namespace that
//! `rt:ui/jsx-runtime` exports (`jsxImportSource: "rt:ui"`): an intrinsic element's props are its property of
//! `JSX.IntrinsicElements` (TS2339 for an unknown tag), a component's props are its first parameter and its result
//! must be a `JSX.Element` (TS2786); each attribute fits its prop (TS2322 at its name, also for one the props do not
//! have), a required prop left out is TS2741 at the tag, and an element is a `JSX.Element`. What is written inside a tag
//! is its prop `children`, and the type parameters of a component come from its attributes and its children.

use std::collections::{BTreeMap, HashMap};

use rtc_swc::ast::{
    Expr, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXElementName, JSXExpr,
    JSXFragment, MemberExpr, MemberProp,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Property, Signature, Type, TypeId, well_known};
use crate::jsx_calls::{self, component_expression};

/// The module whose `JSX` namespace types the elements.
const RUNTIME: &str = "rt:ui/jsx-runtime";

/// The prop that what is inside a tag gives.
const CHILDREN: &str = "children";

/// The expressions of an element checked before its props were known, with their types.
type Known = HashMap<Span, TypeId>;

/// What a tag takes.
enum Taken {
    /// Props of a known type.
    Props(TypeId),
    /// The props of a component with type parameters.
    Generic(Box<Signature>),
}

/// What `children` holds that a tag has: its children without the white space between lines.
#[must_use]
pub fn written_children(children: &[JSXElementChild]) -> Vec<&JSXElementChild> {
    let is_layout = |text: &str| text.trim().is_empty() && (text.contains('\n') || text.is_empty());
    children
        .iter()
        .filter(|child| match child {
            JSXElementChild::JSXText(text) => !is_layout(&text.value.to_string_lossy()),
            JSXElementChild::JSXExprContainer(container) => !matches!(container.expr, JSXExpr::JSXEmptyExpr(_)),
            _ => true,
        })
        .collect()
}

/// The expressions that give props to an element, with the names of the props; a spread has none.
fn jsx_expressions(element: &JSXElement) -> Vec<(Option<String>, &Expr)> {
    let mut found = Vec::new();
    for attr in &element.opening.attrs {
        match attr {
            JSXAttrOrSpread::SpreadElement(spread) => found.push((None, spread.expr.as_ref())),
            JSXAttrOrSpread::JSXAttr(attr) => {
                if let Some(expr) = attribute_expression(attr) {
                    found.push((Some(attribute_name(&attr.name).0), expr));
                }
            }
        }
    }
    if let [JSXElementChild::JSXExprContainer(container)] = written_children(&element.children).as_slice()
        && let JSXExpr::Expr(expr) = &container.expr
    {
        found.push((Some(CHILDREN.to_owned()), expr.as_ref()));
    }
    found
}

impl Checker {
    /// The type `JSX.<member>` of the runtime's namespace, if the program has it.
    fn jsx_type(&self, member: &str) -> Option<TypeId> {
        let runtime = self.modules.iter().find(|m| {
            m.name.strip_suffix(".d.ts").or_else(|| m.name.strip_suffix(".ts")).is_some_and(|n| n == RUNTIME)
        });
        let index = runtime.and_then(|m| m.namespaces.get("JSX").copied()).or_else(|| self.lookup_namespace("JSX"))?;
        self.namespaces[index].get(member)?.ty
    }

    /// An element or a fragment, whose place its calls take when no other element is around it.
    pub(crate) fn jsx(&mut self, expr: &Expr) -> TypeId {
        let reported = self.diagnostics.len();
        self.declared.elements.depth += 1;
        let ty = match expr {
            Expr::JSXElement(element) => self.jsx_element(element),
            Expr::JSXFragment(fragment) => self.jsx_fragment(fragment),
            _ => well_known::ERROR,
        };
        self.declared.elements.depth -= 1;
        if self.declared.elements.depth == 0 {
            self.jsx_calls(expr, ty, reported);
        }
        ty
    }

    /// What the calls that take the place of `element` need to know of it.
    fn know_element(&mut self, element: &JSXElement, props: Option<TypeId>, gives: Option<TypeId>) {
        let name = &element.opening.name;
        let mut known = jsx_calls::Known { props, ..Default::default() };
        if jsx_calls::html_tag(name).is_none() {
            let is_declared = self.is_declared_component(name);
            let component = component_expression(name).filter(|_| !is_declared);
            known.component = component.and_then(|component| self.ir.type_of(self.file, &component));
            known.waits = gives.is_some_and(|gives| self.is_promised_element(gives));
        } else if let Some(props) = props {
            for (name, own) in self.given_attributes(element) {
                if known.attributes.iter().any(|(other, _)| *other == name) {
                    continue;
                }
                let wanted = self.property(props, &name).map(|ty| self.types.union(&[ty, well_known::UNDEFINED]));
                // One of nobody, such as `data-id`, has the type of its value.
                if let Some(ty) = wanted.or(own.filter(|_| name.contains('-'))) {
                    known.attributes.push((name, ty));
                }
            }
            // The object that a spread makes has these, and maybe one of nobody.
            let of_attribute = |(name, ty): &(String, TypeId)| Property { optional: true, ..Property::new(name, *ty) };
            let properties = known.attributes.iter().map(of_attribute).collect();
            known.props = Some(self.types.object(properties, Vec::new()));
        }
        self.declared.elements.known.insert(element.span, known);
    }

    /// The names of the attributes that `element` has, also those of its spreads, with the types of their values.
    fn given_attributes(&mut self, element: &JSXElement) -> Vec<(String, Option<TypeId>)> {
        let mut given = Vec::new();
        for attr in &element.opening.attrs {
            match attr {
                JSXAttrOrSpread::JSXAttr(attr) => {
                    let ty = match (&attr.value, attribute_expression(attr)) {
                        (None, _) => Some(well_known::BOOLEAN),
                        (Some(JSXAttrValue::Str(_)), _) => Some(well_known::STRING),
                        (_, expr) => expr.and_then(|expr| self.ir.type_of(self.file, expr)),
                    };
                    given.push((attribute_name(&attr.name).0, ty));
                }
                JSXAttrOrSpread::SpreadElement(spread) => {
                    let ty = self.ir.type_of(self.file, &spread.expr).unwrap_or(well_known::ERROR);
                    given.extend(self.spread_properties(ty).into_iter().map(|own| (own.name, Some(own.ty))));
                }
            }
        }
        given
    }

    /// A JSX element: its tag's props, its attributes and children checked; a `JSX.Element`.
    pub(crate) fn jsx_element(&mut self, element: &JSXElement) -> TypeId {
        let mut known = Known::new();
        let mut made = None;
        let props = match self.jsx_props(&element.opening.name, &mut made) {
            Some(Taken::Props(props)) => Some(props),
            Some(Taken::Generic(signature)) => {
                self.jsx_generic_props(&signature, element, &mut known).map(|(props, result)| {
                    made = Some(result);
                    props
                })
            }
            None => None,
        };
        // Props that are not one object, such as a union, take no attributes one by one: the object of all of them has to
        // fit.
        let shaped = props.and_then(|p| {
            let p = self.types.expand(p);
            match self.types.get(p) {
                Type::Object { properties, .. } => Some((p, properties.clone())),
                _ => None,
            }
        });
        let tag = element.opening.name.span();
        let mut whole = shaped.as_ref().map(|(props, _)| *props);
        let given = self.jsx_attributes(element, shaped.as_ref().map(|(p, _)| *p), &known);
        if let (Some(props), None) = (props, &shaped)
            && props != well_known::ERROR
        {
            whole = self.jsx_whole(element, props, &given);
        }
        let given: Vec<String> = given.into_iter().map(|(name, _)| name).collect();
        let children = written_children(&element.children);
        let wanted = shaped.as_ref().and_then(|(props, _)| self.property(*props, CHILDREN));
        let types = self.jsx_children(&children, wanted, &known);
        let types = self.promised_children(&children, types, wanted);
        if let Some(wanted) = wanted {
            self.check_jsx_children(&children, &types, wanted, tag);
        }
        if let Some((props, properties)) = shaped {
            self.jsx_missing(props, &properties, &given, !children.is_empty(), tag);
        }
        self.know_element(element, whole, made);
        self.jsx_type("Element").unwrap_or(well_known::ERROR)
    }

    /// The object that the attributes `given` make for `props`, which are not one object type; an error when it does not fit.
    fn jsx_whole(&mut self, element: &JSXElement, props: TypeId, given: &[(String, TypeId)]) -> Option<TypeId> {
        let attributes = self.jsx_object(given.iter().cloned());
        if written_children(&element.children).is_empty() && self.assignable(attributes, props) {
            return Some(attributes);
        }
        let (at, found, wanted) = self.jsx_misfit(element, props, given).unwrap_or_else(|| {
            let widened: Vec<_> = given.iter().map(|(name, ty)| (name.clone(), self.types.widen(*ty))).collect();
            (element.opening.name.span(), self.jsx_object(widened.into_iter()), props)
        });
        let message = self.not_assignable(found, wanted, false);
        self.report(codes::NOT_ASSIGNABLE, at, message);
        None
    }

    fn jsx_object(&mut self, attributes: impl Iterator<Item = (String, TypeId)>) -> TypeId {
        let properties = attributes.map(|(name, ty)| Property::new(name, ty)).collect();
        self.types.intern(Type::Object { properties, calls: Vec::new() })
    }

    /// The first attribute that fits no member of the union `props`, with its type and the one that they have for it.
    fn jsx_misfit(
        &mut self,
        element: &JSXElement,
        props: TypeId,
        given: &[(String, TypeId)],
    ) -> Option<(Span, TypeId, TypeId)> {
        let props = self.types.expand(props);
        let members = self.types.members(props);
        given.iter().find_map(|(name, ty)| {
            let of_members: Vec<TypeId> = members.iter().filter_map(|member| self.property(*member, name)).collect();
            let wanted = self.types.union(&of_members);
            if of_members.is_empty() || self.assignable(*ty, wanted) {
                return None;
            }
            let at = element.opening.attrs.iter().find_map(|attr| match attr {
                JSXAttrOrSpread::JSXAttr(attr) => Some(attribute_name(&attr.name)).filter(|(own, _)| own == name),
                JSXAttrOrSpread::SpreadElement(_) => None,
            })?;
            Some((at.1, self.types.widen(*ty), wanted))
        })
    }

    /// A fragment: its children checked; a `JSX.Element`.
    pub(crate) fn jsx_fragment(&mut self, fragment: &JSXFragment) -> TypeId {
        let children = written_children(&fragment.children);
        let types = self.jsx_children(&children, None, &Known::new());
        self.promised_children(&children, types, None);
        self.jsx_type("Element").unwrap_or(well_known::ERROR)
    }

    /// The props of a component with type parameters: those written after its name, or those its attributes and its
    /// children give. As in a call, a function whose parameters have no type is read last, with what the others gave.
    fn jsx_generic_props(
        &mut self,
        signature: &Signature,
        element: &JSXElement,
        known: &mut Known,
    ) -> Option<(TypeId, TypeId)> {
        let opening = &element.opening;
        let written = opening.type_args.as_deref().map_or(&[][..], |args| &args.params);
        let props = signature.params.first()?.ty;
        if let Some(first) = written.first()
            && !self.type_argument_count_fits(&signature.type_params, written.len(), first.span())
        {
            // What is inside the tag is still read, with nothing known of the types its parameters stand for.
            return self.open_context(props, &signature.type_params).map(|props| (props, well_known::ERROR));
        }
        let given: Vec<TypeId> = written.iter().map(|ty| self.resolve(ty)).collect();
        self.call_type_arg_spans = written.iter().map(Spanned::span).collect();
        let (functions, values): (Vec<_>, Vec<_>) =
            jsx_expressions(element).into_iter().partition(|(_, expr)| crate::overloads::needs_context(expr));
        let mut attributes = self.jsx_plain_attributes(element);
        for (name, expr) in values {
            let wanted = name.as_ref().and_then(|name| self.property(props, name));
            let context = wanted.and_then(|ty| self.open_context(ty, &signature.type_params));
            let ty =
                self.in_open_lists(expr, (wanted, &signature.type_params), |checker| checker.check_expr(expr, context));
            known.insert(expr.span(), ty);
            match name {
                Some(name) => attributes.push(Property::new(name, ty)),
                None => attributes.extend(self.spread_properties(ty)),
            }
        }
        let mut found = self.instantiate_jsx(signature, &given, &attributes)?;
        for (name, expr) in functions {
            let wanted = name.as_ref().and_then(|name| self.property(found.0, name));
            let ty = self.check_expr(expr, wanted);
            known.insert(expr.span(), ty);
            attributes.extend(name.map(|name| Property::new(name, ty)));
            found = self.instantiate_jsx(signature, &given, &attributes)?;
        }
        self.record_type_arguments(element.span);
        Some(found)
    }

    /// The props of `signature` for the attributes read so far, and what it gives.
    fn instantiate_jsx(
        &mut self,
        signature: &Signature,
        given: &[TypeId],
        attributes: &[Property],
    ) -> Option<(TypeId, TypeId)> {
        let attributes = self.types.object(attributes.to_vec(), Vec::new());
        let called = self.instantiate_call(signature, given, &[attributes], None);
        called.params.first().map(|p| (p.ty, called.ret))
    }

    /// The props of an element whose types need no expression to be read: texts, names alone and elements.
    fn jsx_plain_attributes(&mut self, element: &JSXElement) -> Vec<Property> {
        let shown = self.jsx_type("Element").unwrap_or(well_known::ERROR);
        let mut found = Vec::new();
        for attr in &element.opening.attrs {
            let JSXAttrOrSpread::JSXAttr(attr) = attr else { continue };
            let ty = match &attr.value {
                None => well_known::TRUE,
                Some(JSXAttrValue::Str(_)) => self.jsx_value(attr.value.as_ref(), None, &Known::new()),
                Some(JSXAttrValue::JSXExprContainer(_)) => continue,
                Some(JSXAttrValue::JSXElement(_) | JSXAttrValue::JSXFragment(_)) => shown,
            };
            found.push(Property::new(attribute_name(&attr.name).0, ty));
        }
        if let [JSXElementChild::JSXElement(_) | JSXElementChild::JSXFragment(_)] =
            written_children(&element.children).as_slice()
        {
            found.push(Property::new(CHILDREN.to_owned(), shown));
        }
        found
    }

    /// The properties a spread of a value of type `ty` gives.
    fn spread_properties(&mut self, ty: TypeId) -> Vec<Property> {
        let ty = self.types.expand(ty);
        self.types.declared_properties(ty)
    }

    /// What goes inside a tag: an element or the promise of one. A `JSX` namespace without it takes elements only.
    fn jsx_child(&mut self) -> Option<TypeId> {
        self.jsx_type("Child").or_else(|| self.jsx_type("Element"))
    }

    /// Whether a value of type `ty` goes inside a tag and is no element until it is settled.
    fn is_promised_element(&mut self, ty: TypeId) -> bool {
        let (Some(element), Some(child)) = (self.jsx_type("Element"), self.jsx_child()) else { return false };
        !self.assignable(ty, element) && self.assignable(ty, child)
    }

    /// The props a tag takes: an intrinsic element's from `JSX.IntrinsicElements`, a component's first parameter. What a
    /// component gives goes to `gives`.
    fn jsx_props(&mut self, name: &JSXElementName, gives: &mut Option<TypeId>) -> Option<Taken> {
        if let JSXElementName::Ident(tag) = name
            && jsx_calls::html_tag(name).is_some()
        {
            let elements = self.jsx_type("IntrinsicElements")?;
            let props = self.property(elements, &tag.sym);
            if props.is_none() {
                // The official compiler puts this one at the `<` of the element.
                let at = Span { lo: tag.span.lo - rtc_swc::common::BytePos(1), hi: tag.span.hi };
                let message = format!("Property '{}' does not exist on type 'JSX.IntrinsicElements'.", tag.sym);
                self.report(codes::NO_PROPERTY, at, message);
            }
            return props.map(Taken::Props);
        }
        let expr = component_expression(name)?;
        let shown = shown_name(&expr);
        let component = self.check_expr(&expr, None);
        if component == well_known::ERROR {
            return None;
        }
        let Some(signature) = self.first_signature(component) else {
            let message = format!("JSX element type '{shown}' does not have any construct or call signatures.");
            self.report_official(2604, name.span(), message);
            return None;
        };
        *gives = Some(signature.ret);
        if let Some(element) = self.jsx_child()
            && !self.assignable(signature.ret, element)
        {
            let message = format!("'{shown}' cannot be used as a JSX component.");
            self.report_official(2786, name.span(), message);
            return None;
        }
        // A component without parameters takes whatever attributes it is given.
        let props = signature.params.first()?.ty;
        Some(if signature.type_params.is_empty() { Taken::Props(props) } else { Taken::Generic(Box::new(signature)) })
    }

    /// The attributes, each against its prop; the names given, with the types of their values.
    fn jsx_attributes(&mut self, element: &JSXElement, props: Option<TypeId>, known: &Known) -> Vec<(String, TypeId)> {
        let mut given = Vec::new();
        let mut written = BTreeMap::new();
        for attr in &element.opening.attrs {
            let attr = match attr {
                JSXAttrOrSpread::JSXAttr(attr) => attr,
                JSXAttrOrSpread::SpreadElement(spread) => {
                    let ty = self.jsx_expression(&spread.expr, None, known);
                    self.report_replaced(&mut written, ty);
                    if let Some(props) = props {
                        self.record_lost(spread.expr.span(), ty, props);
                    }
                    given.extend(self.jsx_spread(ty, props, element.opening.name.span()));
                    continue;
                }
            };
            let (name, span) = attribute_name(&attr.name);
            written.insert(name.clone(), span);
            let wanted = props.and_then(|p| self.property(p, &name));
            if let (Some(wanted), Some(expr)) = (wanted, attribute_expression(attr)) {
                let value = match known.get(&expr.span()) {
                    Some(ty) => self.check_jsx_expression(expr, *ty, wanted, span),
                    None => self.check_against(expr, wanted, span, false),
                };
                given.push((name, value));
                continue;
            }
            let value = self.jsx_value(attr.value.as_ref(), wanted, known);
            given.push((name.clone(), value));
            let Some(props) = props else { continue };
            if let Some(wanted) = wanted {
                self.check_jsx_fit(value, wanted, span);
            } else if !name.contains('-') {
                // As in the official compiler, a name with a hyphen may be of nobody: `data-id`.
                let shown = self.types.display(props);
                let message = format!("Property '{name}' does not exist on type '{shown}'.");
                self.report(codes::NOT_ASSIGNABLE, span, message);
            }
        }
        given
    }

    /// The props a spread gives, each against the one of the tag; TS2322 at the tag for one that does not fit.
    fn jsx_spread(&mut self, ty: TypeId, props: Option<TypeId>, tag: Span) -> Vec<(String, TypeId)> {
        let given = self.spread_properties(ty);
        for property in &given {
            if let Some(wanted) = props.and_then(|p| self.property(p, &property.name)) {
                self.check_jsx_fit(property.ty, wanted, tag);
            }
        }
        given.into_iter().filter(|p| !p.optional).map(|p| (p.name, p.ty)).collect()
    }

    /// TS2322 at `at` for a value that does not fit the prop it is given to.
    fn check_jsx_fit(&mut self, value: TypeId, wanted: TypeId, at: Span) {
        if !self.assignable(value, wanted) && !self.report_unknown_href(value, wanted, at) {
            let message = self.not_assignable(value, wanted, false);
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
    }

    /// An expression whose type is `ty` against the prop it is given to: the error is at each part that explains it,
    /// or at `at`. Returns `ty`.
    fn check_jsx_expression(&mut self, expr: &Expr, ty: TypeId, wanted: TypeId, at: Span) -> TypeId {
        if !self.assignable(ty, wanted) {
            self.report_misfit(expr, ty, wanted, at, false);
        }
        self.record_any(expr, ty, wanted);
        ty
    }

    /// An expression of an element, unless its type is known already.
    fn jsx_expression(&mut self, expr: &Expr, wanted: Option<TypeId>, known: &Known) -> TypeId {
        known.get(&expr.span()).copied().unwrap_or_else(|| self.check_expr(expr, wanted))
    }

    /// The type of an attribute's value: `true` with none, a string literal, an expression read with the prop's type
    /// as context, or an element.
    fn jsx_value(&mut self, value: Option<&JSXAttrValue>, wanted: Option<TypeId>, known: &Known) -> TypeId {
        match value {
            None => well_known::TRUE,
            Some(JSXAttrValue::Str(s)) => {
                self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned()))
            }
            Some(JSXAttrValue::JSXExprContainer(container)) => match &container.expr {
                JSXExpr::Expr(expr) => self.jsx_expression(expr, wanted, known),
                JSXExpr::JSXEmptyExpr(_) => well_known::UNDEFINED,
            },
            Some(JSXAttrValue::JSXElement(element)) => self.jsx_element(element),
            Some(JSXAttrValue::JSXFragment(fragment)) => self.jsx_fragment(fragment),
        }
    }

    /// The types of the children of a tag. A child that is alone is read with the type of `children` as its context.
    fn jsx_children(&mut self, children: &[&JSXElementChild], wanted: Option<TypeId>, known: &Known) -> Vec<TypeId> {
        let context = wanted.filter(|_| children.len() == 1);
        let mut types = Vec::new();
        for child in children {
            types.push(match child {
                JSXElementChild::JSXExprContainer(container) => match &container.expr {
                    JSXExpr::Expr(expr) => self.jsx_expression(expr, context, known),
                    JSXExpr::JSXEmptyExpr(_) => well_known::UNDEFINED,
                },
                JSXElementChild::JSXSpreadChild(spread) => {
                    let spread = self.check_expr(&spread.expr, None);
                    self.element_of(spread)
                }
                JSXElementChild::JSXElement(element) => self.jsx_element(element),
                JSXElementChild::JSXFragment(fragment) => self.jsx_fragment(fragment),
                JSXElementChild::JSXText(_) => well_known::STRING,
            });
        }
        types
    }

    /// The types of the children, where a promise that the prop `children` does not take is the element that its calls
    /// make of it.
    fn promised_children(
        &mut self,
        children: &[&JSXElementChild],
        types: Vec<TypeId>,
        wanted: Option<TypeId>,
    ) -> Vec<TypeId> {
        let mut changed = Vec::with_capacity(types.len());
        for (child, ty) in children.iter().zip(types) {
            let expr = match child {
                JSXElementChild::JSXExprContainer(container) => match &container.expr {
                    JSXExpr::Expr(expr) => Some(expr),
                    JSXExpr::JSXEmptyExpr(_) => None,
                },
                _ => None,
            };
            let is_taken = wanted.is_some_and(|wanted| self.assignable(ty, wanted));
            if let Some(expr) = expr
                && !is_taken
                && self.is_promised_element(ty)
            {
                self.declared.elements.promised.insert(expr.span());
                changed.push(self.jsx_type("Element").unwrap_or(ty));
            } else {
                changed.push(ty);
            }
        }
        changed
    }

    /// The children against the prop `children`. One child is the prop itself: TS2322 at it, TS2747 at a text, or
    /// TS2745 at the tag when only a list fits. Several are a list: each against its elements, or TS2746 at the tag
    /// when no list fits.
    fn check_jsx_children(&mut self, children: &[&JSXElementChild], types: &[TypeId], wanted: TypeId, tag: Span) {
        let types = &self.converted_children(types, wanted)[..];
        let (value, is_alone) = match types {
            [] => return,
            [one] => (*one, true),
            several => {
                let element = self.types.union(several);
                (self.types.intern(Type::Array { element, readonly: false }), false)
            }
        };
        if self.assignable(value, wanted) {
            self.record_children(children, types, (wanted, is_alone));
            return;
        }
        let is_list = |checker: &Self, ty: TypeId| {
            matches!(
                checker.types.get(ty),
                Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::Template { .. } | Type::StringLiteral(_)
            )
        };
        let members = self.child_members(wanted);
        let nullish = [well_known::NULL, well_known::UNDEFINED];
        let (lists, others): (Vec<_>, Vec<_>) =
            members.into_iter().filter(|m| !nullish.contains(m)).partition(|m| is_list(self, *m));
        let shown = self.types.display(wanted);
        if is_alone && others.is_empty() {
            let message = format!(
                "This JSX tag's '{CHILDREN}' prop expects type '{shown}' which requires multiple children, but only a single child was provided."
            );
            return self.report_official(2745, tag, message);
        }
        if !is_alone && lists.is_empty() {
            let message = format!(
                "This JSX tag's '{CHILDREN}' prop expects a single child of type '{shown}', but multiple children were provided."
            );
            return self.report_official(2746, tag, message);
        }
        let wanted = if is_alone { wanted } else { self.elements_of(&lists) };
        for (child, ty) in children.iter().zip(types) {
            self.check_jsx_child(child, *ty, wanted, tag);
        }
    }

    /// Records what the children of `types` take from `any` to `wanted`, the type of `children`.
    fn record_children(&mut self, children: &[&JSXElementChild], types: &[TypeId], (wanted, is_alone): (TypeId, bool)) {
        let wanted = if is_alone {
            wanted
        } else {
            let mut lists = self.child_members(wanted);
            lists.retain(|member| matches!(self.types.get(*member), Type::Array { .. }));
            self.elements_of(&lists)
        };
        for (child, ty) in children.iter().zip(types) {
            if let JSXElementChild::JSXExprContainer(container) = child
                && let JSXExpr::Expr(expr) = &container.expr
            {
                self.record_any(expr, *ty, wanted);
            }
        }
    }

    /// The members of the type of `children`, with every name of a type opened.
    fn child_members(&mut self, wanted: TypeId) -> Vec<TypeId> {
        let mut found = Vec::new();
        let mut waiting = vec![wanted];
        while let Some(next) = waiting.pop() {
            match self.context_members(next)[..] {
                [same] if same == next => found.push(next),
                ref opened => waiting.extend(opened.iter().rev().filter(|member| !found.contains(member))),
            }
        }
        found
    }

    /// What the lists hold.
    fn elements_of(&mut self, lists: &[TypeId]) -> TypeId {
        let elements: Vec<TypeId> = lists.iter().map(|list| self.element_of(*list)).collect();
        self.types.union(&elements)
    }

    /// The types of the children, where one with a number that rt converts on its own is already of the type it is given to.
    fn converted_children(&mut self, types: &[TypeId], wanted: TypeId) -> Vec<TypeId> {
        let target = if types.len() == 1 {
            wanted
        } else {
            let mut lists = self.child_members(wanted);
            lists.retain(|member| matches!(self.types.get(*member), Type::Array { .. }));
            self.elements_of(&lists)
        };
        let members = self.child_members(target);
        let opened = self.types.union(&members);
        types.iter().map(|ty| if self.converts(*ty, opened) == Some(true) { target } else { *ty }).collect()
    }

    /// One child against the type it is given to.
    fn check_jsx_child(&mut self, child: &JSXElementChild, ty: TypeId, wanted: TypeId, tag: Span) {
        match child {
            JSXElementChild::JSXText(text) if !self.assignable(ty, wanted) => {
                let shown = self.types.display(wanted);
                let message = format!(
                    "The component does not accept text as child elements. Text in JSX has the type 'string', but the expected type of '{CHILDREN}' is '{shown}'."
                );
                self.report_official(2747, text.span, message);
            }
            JSXElementChild::JSXExprContainer(container) => match &container.expr {
                JSXExpr::Expr(expr) => {
                    self.check_jsx_expression(expr, ty, wanted, container.span);
                }
                JSXExpr::JSXEmptyExpr(_) => {}
            },
            JSXElementChild::JSXElement(_) | JSXElementChild::JSXFragment(_) => {
                self.check_jsx_fit(ty, wanted, child.span());
            }
            JSXElementChild::JSXText(_) | JSXElementChild::JSXSpreadChild(_) => self.check_jsx_fit(ty, wanted, tag),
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

/// The name of a component as it is written.
fn shown_name(component: &Expr) -> String {
    match component {
        Expr::Ident(name) => name.sym.to_string(),
        Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) => {
            format!("{}.{}", shown_name(obj), name.sym)
        }
        _ => String::new(),
    }
}

/// The name of an attribute and its place. A namespaced name (`data:role`) is one prop name, colon included.
#[must_use]
pub fn attribute_name(name: &JSXAttrName) -> (String, Span) {
    match name {
        JSXAttrName::Ident(name) => (name.sym.to_string(), name.span),
        JSXAttrName::JSXNamespacedName(name) => (format!("{}:{}", name.ns.sym, name.name.sym), name.span()),
    }
}

/// The expression in braces that is the value of an attribute.
fn attribute_expression(attr: &JSXAttr) -> Option<&Expr> {
    let Some(JSXAttrValue::JSXExprContainer(container)) = &attr.value else { return None };
    let JSXExpr::Expr(expr) = &container.expr else { return None };
    Some(expr)
}
