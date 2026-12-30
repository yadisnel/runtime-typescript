//! The elements of a component: those of its framework as the ones of HTML, and the attributes that only React reads.

use rtc_swc::ast::{
    Expr, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXElementName, JSXExpr,
    JSXFragment, JSXObject, Lit, Prop, PropName, PropOrSpread,
};
use rtc_syntax::walk::Visit as _;

use super::server::{Code, Kind, Left, UI};
use super::values::{OTHER, is_framework, peeled};
use crate::edits::range;

const HTML: Left = "an element with `dangerouslySetInnerHTML` has no children";
const FORM: &str = "Form";
const META: &str = "Meta";

/// The attributes of `next/link` that say how the browser goes to the page.
const OF_LINK: [&str; 6] = ["prefetch", "replace", "scroll", "shallow", "passHref", "locale"];
/// Those of the `Link` of Remix.
const OF_REMIX_LINK: [&str; 7] =
    ["prefetch", "replace", "state", "preventScrollReset", "reloadDocument", "relative", "viewTransition"];
/// Those of the `Form` of Remix.
const OF_REMIX_FORM: [&str; 5] = ["replace", "state", "preventScrollReset", "reloadDocument", "viewTransition"];
/// The attributes of SVG with a hyphen, which React writes without it.
const OF_SVG: [&str; 34] = [
    "alignment-baseline",
    "clip-path",
    "clip-rule",
    "color-interpolation-filters",
    "dominant-baseline",
    "fill-opacity",
    "fill-rule",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "letter-spacing",
    "marker-end",
    "marker-mid",
    "marker-start",
    "pointer-events",
    "shape-rendering",
    "stop-color",
    "stop-opacity",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "text-rendering",
    "vector-effect",
    "word-spacing",
    "writing-mode",
];
/// The elements of Remix for what rt writes in the document without them.
const OF_DOCUMENT: [&str; 5] = ["Meta", "Scripts", "ScrollRestoration", "LiveReload", "PrefetchPageLinks"];
const RELATIVE: Left =
    "a link of rt does not know the route that it is in: write the address from the root, with `/` at the start";
const CURRENT: Left = "rt has no link that says whether it is the one of the page: compare `ctx.url.pathname` with it";
const OUTLET: Left = "only a layout has the page inside, without a `context`";
const METHOD: Left = "a form of HTML has the methods `get` and `post`";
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
    /// The name of the attribute that is `href`.
    address: Option<&'static str>,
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
        if self.heads > 0 && ["title", "meta"].contains(&name.as_str()) {
            let own = if name == "title" { "Title" } else { META };
            return self.of_ui(own);
        }
        let as_it_is = self.text.get(range(&element.opening.name)).unwrap_or_default().to_owned();
        let plain = |name: String| Tag { name, dropped: &[], refused: &[], address: None };
        match package.as_deref() {
            Some("next/link") => Tag { dropped: &OF_LINK, refused: &["legacyBehavior"], ..plain("a".to_owned()) },
            Some("next/image") => Tag { dropped: &OF_IMAGE, refused: &["fill", "loader"], ..plain("img".to_owned()) },
            Some("@remix-run/react.Link") => {
                Tag { dropped: &OF_REMIX_LINK, address: Some("to"), ..plain("a".to_owned()) }
            }
            Some("@remix-run/react.Form") => {
                Tag { dropped: &OF_REMIX_FORM, refused: &["navigate", "fetcherKey"], ..plain("form".to_owned()) }
            }
            Some("@remix-run/react.NavLink") => {
                self.stop(CURRENT);
                plain(as_it_is)
            }
            Some("next/document.Html") => plain("html".to_owned()),
            Some("next/script") => self.of_ui("Script"),
            Some("react.Fragment") => plain(String::new()),
            Some("react.Suspense") => self.of_ui("Suspense"),
            Some(package) if is_framework(package) => {
                self.stop(OTHER);
                plain(as_it_is)
            }
            _ if name == "form" && self.has_action(element) => self.of_ui(FORM),
            _ => plain(as_it_is),
        }
    }

    /// A component of rt.
    fn of_ui(&mut self, name: &str) -> Tag {
        self.import(UI, name);
        Tag { name: name.to_owned(), dropped: &[], refused: &[], address: None }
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
        if ["key", "suppressHydrationWarning"].contains(&name.as_str())
            || tag.name.is_empty()
            || tag.dropped.contains(&name.as_str())
        {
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
        self.renamed(attr, &name, tag);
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

    /// Writes the name of HTML of the attribute called `name`, and looks at what only some of them may say.
    fn renamed(&mut self, attr: &JSXAttr, name: &str, tag: &Tag) {
        let is_html = tag.name == META || tag.name.starts_with(|c: char| c.is_ascii_lowercase());
        if is_html && let Some(own) = of_html(name) {
            self.edits.replace(range(&attr.name), own);
        }
        if tag.address == Some(name) {
            let is_whole = match &attr.value {
                Some(JSXAttrValue::Str(text)) => is_whole(&text.value.to_string_lossy()),
                _ => expression(attr).is_some_and(starts_at_root),
            };
            if !is_whole {
                self.stop(RELATIVE);
            }
            self.edits.replace(range(&attr.name), "href");
        }
        if name == "method" && tag.dropped == OF_REMIX_FORM {
            let own = attr.value.as_ref().and_then(|own| self.text.get(range(own))).unwrap_or_default();
            if !["get", "post"].contains(&own.to_lowercase().trim_matches(['"', '\''])) {
                self.stop(METHOD);
            }
        }
        if name == "onChange" && ["input", "textarea"].contains(&tag.name.as_str()) {
            self.edits.replace(range(&attr.name), "onInput");
        }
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

    pub fn child(&mut self, child: &JSXElementChild) {
        match child {
            JSXElementChild::JSXText(_) => {}
            JSXElementChild::JSXExprContainer(own) => {
                if let JSXExpr::Expr(value) = &own.expr {
                    self.expr(value);
                }
            }
            JSXElementChild::JSXSpreadChild(own) => self.expr(&own.expr),
            JSXElementChild::JSXElement(own) => {
                if !self.of_document(own, true) {
                    self.element(own);
                }
            }
            JSXElementChild::JSXFragment(own) => self.fragment(own),
        }
    }

    /// Converts an element of Remix for a part of the document: the page inside a layout, and what goes in the head and at
    /// the end of the body.
    pub fn of_document(&mut self, element: &JSXElement, is_child: bool) -> bool {
        if self.of_next(element, is_child) {
            return true;
        }
        let JSXElementName::Ident(name) = &element.opening.name else { return false };
        let package = self.names.package(&name.sym).and_then(|name| name.strip_prefix("@remix-run/react."));
        let at = range(element);
        match package {
            Some("Outlet") => {
                if self.kind != Kind::Layout || !element.opening.attrs.is_empty() {
                    self.stop(OUTLET);
                }
                self.edits.replace(at, if is_child { "{children}" } else { "children" });
            }
            Some("Links") if is_child && !self.links.is_empty() => {
                let before = &self.text[..at.start];
                let indent = &before[before.rfind('\n').unwrap_or_default()..];
                let indent = if indent.trim().is_empty() { indent } else { "" };
                self.edits.replace(at, self.links.join(indent));
            }
            Some(name) if name == "Links" || OF_DOCUMENT.contains(&name) => {
                if is_child {
                    self.edits.remove(self.text, at);
                } else {
                    self.edits.replace(at, "null");
                }
            }
            _ => return false,
        }
        true
    }

    pub fn fragment(&mut self, fragment: &JSXFragment) {
        fragment.children.iter().for_each(|child| self.child(child));
    }
}

/// The name in rt of an attribute that React calls in another way. The attributes of a drawing have the names of SVG.
fn of_html(name: &str) -> Option<String> {
    match name {
        "charSet" => Some("charset".to_owned()),
        "defaultValue" => Some("value".to_owned()),
        "defaultChecked" => Some("checked".to_owned()),
        _ => {
            let is_same =
                |own: &&&str| own.split('-').flat_map(str::chars).eq(name.chars().map(|c| c.to_ascii_lowercase()));
            // A name of React has a capital in the place of each hyphen.
            let parts =
                |own: &&&str| own.split('-').count() == 1 + name.chars().filter(char::is_ascii_uppercase).count();
            OF_SVG.iter().filter(is_same).find(parts).map(|own| (*own).to_owned())
        }
    }
}

/// Whether the browser goes to the same address from any page.
fn is_whole(address: &str) -> bool {
    ["/", "#", "http:", "https:", "mailto:", "tel:"].iter().any(|start| address.starts_with(start))
}

/// Whether an expression is a text that starts with a `/` or with a scheme.
pub fn starts_at_root(expr: &Expr) -> bool {
    match peeled(expr) {
        Expr::Lit(Lit::Str(text)) => is_whole(&text.value.to_string_lossy()),
        Expr::Tpl(text) => text.quasis.first().is_some_and(|first| is_whole(&first.raw)),
        _ => false,
    }
}

/// Whether an element does something when the browser says it, as `onClick`.
pub fn has_handler(element: &JSXElement) -> bool {
    let is_handler = |name: &str| name.strip_prefix("on").is_some_and(|rest| rest.starts_with(char::is_uppercase));
    element.opening.attrs.iter().any(|attr| matches!(attr, JSXAttrOrSpread::JSXAttr(own) if is_handler(&name_of(own))))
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
