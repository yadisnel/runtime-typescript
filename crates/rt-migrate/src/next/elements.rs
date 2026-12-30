//! The elements of a component: those of Next.js as the ones of HTML, and the attributes that only React reads.

use rtc_swc::ast::{
    Expr, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXElementName, JSXExpr,
    JSXFragment, JSXObject, Prop, PropName, PropOrSpread,
};
use rtc_syntax::walk::Visit as _;

use super::server::{Code, Left, UI};
use super::values::{OTHER, is_framework, peeled};
use crate::edits::range;

const HTML: Left = "an element with `dangerouslySetInnerHTML` has no children";
const FORM: &str = "Form";

/// The attributes of `next/link` that say how the browser goes to the page.
const OF_LINK: [&str; 6] = ["prefetch", "replace", "scroll", "shallow", "passHref", "locale"];
/// Those of `next/image` that say how the server makes the image.
const OF_IMAGE: [&str; 5] = ["priority", "quality", "placeholder", "blurDataURL", "unoptimized"];

/// What an element is in rt.
struct Tag {
    /// Its name; empty for a fragment.
    name: String,
    /// The attributes that it does not have.
    dropped: &'static [&'static str],
    /// Those that change what it does, which rt has in another way.
    refused: &'static [&'static str],
}

impl Code<'_> {
    pub fn element(&mut self, element: &JSXElement) {
        let tag = self.tag(element);
        for name in [Some(&element.opening.name), element.closing.as_ref().map(|closing| &closing.name)] {
            if let Some(name) = name.filter(|own| self.text.get(range(*own)) != Some(tag.name.as_str())) {
                self.edits.replace(range(name), tag.name.clone());
            }
        }
        let mut html = None;
        for attr in &element.opening.attrs {
            match attr {
                JSXAttrOrSpread::SpreadElement(spread) => self.expr(&spread.expr),
                JSXAttrOrSpread::JSXAttr(own) => html = html.or(self.attribute(own, &tag)),
            }
        }
        if let Some(html) = html {
            return self.raw(element, &tag.name, &html);
        }
        element.children.iter().for_each(|child| self.child(child));
    }

    fn tag(&mut self, element: &JSXElement) -> Tag {
        let (name, package) = match &element.opening.name {
            JSXElementName::Ident(name) => (name.sym.to_string(), self.names.package(&name.sym).map(str::to_owned)),
            JSXElementName::JSXMemberExpr(own) => {
                let of = match &own.obj {
                    JSXObject::Ident(object) => self.names.package(&object.sym),
                    JSXObject::JSXMemberExpr(_) => None,
                };
                (String::new(), of.map(|of| format!("{of}.{}", own.prop.sym)))
            }
            JSXElementName::JSXNamespacedName(_) => (String::new(), None),
        };
        let as_it_is = self.text.get(range(&element.opening.name)).unwrap_or_default().to_owned();
        let plain = |name: String| Tag { name, dropped: &[], refused: &[] };
        match package.as_deref() {
            Some("next/link") => Tag { name: "a".to_owned(), dropped: &OF_LINK, refused: &["legacyBehavior"] },
            Some("next/image") => Tag { name: "img".to_owned(), dropped: &OF_IMAGE, refused: &["fill", "loader"] },
            Some("react.Fragment") => plain(String::new()),
            Some("react.Suspense") => {
                self.import(UI, "Suspense");
                plain("Suspense".to_owned())
            }
            Some(package) if is_framework(package) => {
                self.stop(OTHER);
                plain(as_it_is)
            }
            _ if name == "form" && self.has_action(element) => {
                self.import(UI, FORM);
                plain(FORM.to_owned())
            }
            _ => plain(as_it_is),
        }
    }

    /// Whether a form gives its data to an action of the server.
    fn has_action(&self, element: &JSXElement) -> bool {
        element.opening.attrs.iter().any(|attr| match attr {
            JSXAttrOrSpread::JSXAttr(own) if name_of(own) == "action" => {
                matches!(expression(own), Some(Expr::Ident(name)) if self.actions.contains(&*name.sym))
            }
            _ => false,
        })
    }

    /// Converts an attribute, and gives the HTML that it says.
    fn attribute(&mut self, attr: &JSXAttr, tag: &Tag) -> Option<String> {
        let name = name_of(attr);
        if name == "ref" || tag.refused.contains(&name.as_str()) {
            self.stop(OTHER);
            return None;
        }
        if name == "key" || tag.name.is_empty() || tag.dropped.contains(&name.as_str()) {
            self.without(attr);
            return None;
        }
        if name == "dangerouslySetInnerHTML" {
            let html = expression(attr).and_then(html_of).map(|html| self.rendered(html));
            if html.is_none() {
                self.stop(OTHER);
            }
            self.without(attr);
            return html;
        }
        if name == "onChange" && ["input", "textarea"].contains(&tag.name.as_str()) {
            self.edits.replace(range(&attr.name), "onInput");
        }
        match &attr.value {
            // The form has the action itself.
            Some(_) if name == "action" && tag.name == FORM => {}
            Some(JSXAttrValue::JSXExprContainer(own)) => {
                if let JSXExpr::Expr(value) = &own.expr {
                    self.expr(value);
                }
            }
            Some(JSXAttrValue::JSXElement(own)) => self.element(own),
            Some(JSXAttrValue::JSXFragment(own)) => self.fragment(own),
            Some(JSXAttrValue::Str(_)) | None => {}
        }
        None
    }

    /// Takes out an attribute with the space before it.
    fn without(&mut self, attr: &JSXAttr) {
        let at = range(attr);
        let start = self.text.get(..at.start).map_or(at.start, |before| before.trim_end().len());
        self.edits.replace(start..at.end, "");
    }

    /// Writes `html` as the only child of `element`, which has the name `name` now.
    fn raw(&mut self, element: &JSXElement, name: &str, html: &str) {
        let is_text = |child: &JSXElementChild| matches!(child, JSXElementChild::JSXText(own) if self.text.get(range(own)).is_some_and(|own| own.trim().is_empty()));
        if !element.children.iter().all(is_text) {
            return self.stop(HTML);
        }
        self.import(UI, "unsafeHTML");
        let end = range(&element.opening).end;
        if element.opening.self_closing {
            let start = self.text[..end - "/>".len()].trim_end().len();
            self.edits.replace(start..end, format!(">{{unsafeHTML({html})}}</{name}>"));
        } else {
            let close = element.closing.as_ref().map_or(end, |closing| range(closing).start);
            self.edits.replace(end..close, format!("{{unsafeHTML({html})}}"));
        }
    }

    fn child(&mut self, child: &JSXElementChild) {
        match child {
            JSXElementChild::JSXText(_) => {}
            JSXElementChild::JSXExprContainer(own) => {
                if let JSXExpr::Expr(value) = &own.expr {
                    self.expr(value);
                }
            }
            JSXElementChild::JSXSpreadChild(own) => self.expr(&own.expr),
            JSXElementChild::JSXElement(own) => self.element(own),
            JSXElementChild::JSXFragment(own) => self.fragment(own),
        }
    }

    fn fragment(&mut self, fragment: &JSXFragment) {
        fragment.children.iter().for_each(|child| self.child(child));
    }
}

fn name_of(attr: &JSXAttr) -> String {
    match &attr.name {
        JSXAttrName::Ident(name) => name.sym.to_string(),
        JSXAttrName::JSXNamespacedName(name) => format!("{}:{}", name.ns.sym, name.name.sym),
    }
}

/// The value of an attribute between braces.
fn expression(attr: &JSXAttr) -> Option<&Expr> {
    let Some(JSXAttrValue::JSXExprContainer(own)) = &attr.value else { return None };
    if let JSXExpr::Expr(value) = &own.expr { Some(peeled(value)) } else { None }
}

/// The text of `{ __html: text }`.
fn html_of(expr: &Expr) -> Option<&Expr> {
    let Expr::Object(object) = expr else { return None };
    let [PropOrSpread::Prop(prop)] = object.props.as_slice() else { return None };
    match prop.as_ref() {
        Prop::KeyValue(own) if matches!(&own.key, PropName::Ident(name) if &*name.sym == "__html") => Some(&own.value),
        _ => None,
    }
}
