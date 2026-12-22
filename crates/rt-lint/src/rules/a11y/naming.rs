//! The rules about what an element is called, for whoever does not see it: `lint::a11y-img-alt`, `lint::a11y-label`,
//! `lint::a11y-accessible-name`, `lint::a11y-media-captions` and `lint::a11y-html-lang`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{BinaryOp, Expr, JSXElement, JSXElementChild, JSXExpr, Lit};

use super::element::{Element, Tag, Tree, constant, tag, written};
use crate::module::{Module, bare};

/// The types of `<input>` that have no label: they have their own text, or nobody sees them.
const NOT_LABELLED: [&str; 5] = ["hidden", "submit", "reset", "button", "image"];

/// An image without its text.
pub fn image_text(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for element in &tree.elements {
        let (Tag::Html(tag @ ("img" | "area")) | Tag::Library(tag @ "Image")) = element.tag else { continue };
        if !element.has("alt") && !element.is_open() {
            let message = format!("`<{tag}>` has no `alt`");
            out.push(tree.at_tag(Code::LintA11yImgAlt, message, element, "nobody hears what it shows"));
        }
    }
}

/// A form control without its label.
pub fn control_labels(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (element, tag) in tree.html() {
        let is_control = match tag {
            "select" | "textarea" => true,
            // A type that the module does not say may be any.
            "input" => match element.attr("type") {
                Some(_) => tree.text(element, "type").is_some_and(|ty| !NOT_LABELLED.contains(&ty.as_str())),
                None => true,
            },
            _ => false,
        };
        let is_named = ["aria-label", "aria-labelledby", "title"].iter().any(|name| tree.is_given(element, name));
        if is_control && !is_named && !element.is_open() && !tree.is_hidden(element) && !is_labelled(tree, element) {
            let message = format!("`<{tag}>` has no label");
            out.push(tree.at_tag(Code::LintA11yLabel, message, element, "nobody hears what it asks for"));
        }
    }
}

/// Whether a label is around a control or names its `id`. A component around it may have the label.
fn is_labelled(tree: &Tree<'_, '_>, control: &Element<'_>) -> bool {
    if tree.around(control).any(|outer| matches!(outer.tag, Tag::Html("label") | Tag::Component)) {
        return true;
    }
    let Some(id) = control.attr("id") else { return false };
    let Some(id) = constant(tree.module, id) else { return true };
    let mut labels = tree.html().filter(|(_, tag)| *tag == "label").filter_map(|(label, _)| target(label));
    labels.any(|target| constant(tree.module, target).is_none_or(|target| target == id))
}

fn target<'a>(label: &Element<'a>) -> Option<&'a rtc_swc::ast::JSXAttr> {
    label.attr("for").or_else(|| label.attr("htmlFor"))
}

/// A button or a link without a name.
pub fn names(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for element in &tree.elements {
        let role = tree.text(element, "role");
        let is_role = matches!(role.as_deref(), Some("button" | "link"));
        let (tag, is_named) = match element.tag {
            Tag::Html("input") => match tree.text(element, "type").as_deref() {
                Some("button") => ("input", tree.is_given(element, "value")),
                Some("image") => ("input", tree.is_given(element, "alt")),
                _ => continue,
            },
            Tag::Html(tag) if tag == "button" || is_role || (tag == "a" && element.has("href")) => (tag, false),
            Tag::Library("Link") => ("Link", false),
            _ => continue,
        };
        if !is_named && !element.is_open() && !tree.is_hidden(element) && !has_name(tree.module, element.node) {
            let message = format!("`<{tag}>` has no name");
            out.push(tree.at_tag(Code::LintA11yAccessibleName, message, element, "nobody hears what it does"));
        }
    }
}

/// Whether an element has a text for whoever does not see it, as far as the module says.
fn has_name(module: &Module<'_>, node: &JSXElement) -> bool {
    let element = Element { node, tag: tag(module, node), parent: None };
    let given = |name: &str| {
        element.attr(name).is_some_and(|attr| constant(module, attr).is_none_or(|text| !text.trim().is_empty()))
    };
    let is_named = ["aria-label", "aria-labelledby", "title", "children", "innerHTML"].iter().any(|name| given(name));
    is_named || element.is_open() || node.children.iter().any(|child| child_has_text(module, child))
}

fn child_has_text(module: &Module<'_>, child: &JSXElementChild) -> bool {
    match child {
        JSXElementChild::JSXText(text) => !text.value.as_str().is_some_and(|text| text.trim().is_empty()),
        JSXElementChild::JSXExprContainer(container) => match &container.expr {
            JSXExpr::Expr(expr) => value_has_text(module, expr),
            JSXExpr::JSXEmptyExpr(_) => false,
        },
        JSXElementChild::JSXSpreadChild(_) => true,
        JSXElementChild::JSXElement(element) => element_has_text(module, element),
        JSXElementChild::JSXFragment(fragment) => fragment.children.iter().any(|child| child_has_text(module, child)),
    }
}

fn element_has_text(module: &Module<'_>, node: &JSXElement) -> bool {
    let element = Element { node, tag: tag(module, node), parent: None };
    let text = |name: &str| element.attr(name).map(|attr| constant(module, attr));
    if text("aria-hidden") == Some(Some("true".to_owned())) {
        return false;
    }
    match element.tag {
        Tag::Html("img") | Tag::Library("Image") => {
            text("alt").is_some_and(|text| text.is_none_or(|text| !text.trim().is_empty())) || has_name(module, node)
        }
        Tag::Html(_) => has_name(module, node),
        Tag::Library(_) | Tag::Component => true,
    }
}

/// Whether what an expression gives may be a text.
fn value_has_text(module: &Module<'_>, expr: &Expr) -> bool {
    match bare(expr) {
        Expr::Lit(Lit::Null(_) | Lit::Bool(_)) => false,
        Expr::Lit(Lit::Str(text)) => !crate::names::str_text(text).trim().is_empty(),
        Expr::Ident(name) if &*name.sym == "undefined" => false,
        Expr::JSXElement(element) => element_has_text(module, element),
        Expr::JSXFragment(fragment) => fragment.children.iter().any(|child| child_has_text(module, child)),
        Expr::Cond(cond) => value_has_text(module, &cond.cons) || value_has_text(module, &cond.alt),
        Expr::Bin(binary) if binary.op == BinaryOp::LogicalAnd => value_has_text(module, &binary.right),
        _ => true,
    }
}

/// A video or a sound without its captions.
pub fn captions(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (at, element) in tree.elements.iter().enumerate() {
        let Tag::Html(tag @ ("video" | "audio")) = element.tag else { continue };
        let is_silent = element.has("muted") && tree.text(element, "muted").as_deref() != Some("false");
        if element.is_open() || is_silent || tree.is_hidden(element) || has_captions(tree, at) {
            continue;
        }
        let message = format!("`<{tag}>` has no captions");
        out.push(tree.at_tag(Code::LintA11yMediaCaptions, message, element, "nobody reads what it says"));
    }
}

/// Whether the media at `at` has a track of captions, or a child that may be one.
fn has_captions(tree: &Tree<'_, '_>, at: usize) -> bool {
    let inside = |element: &&Element<'_>| element.parent == Some(at);
    let mut tracks = 0;
    for child in tree.elements.iter().filter(inside) {
        match child.tag {
            Tag::Html("track") => tracks += 1,
            Tag::Html(_) => continue,
            Tag::Library(_) | Tag::Component => return true,
        }
        let kind = child.attr("kind").map(|kind| constant(tree.module, kind));
        if child.is_open() || kind.is_some_and(|kind| kind.is_none_or(|kind| kind == "captions")) {
            return true;
        }
    }
    let is_value = |child: &JSXElementChild| match child {
        JSXElementChild::JSXExprContainer(container) => matches!(container.expr, JSXExpr::Expr(_)),
        JSXElementChild::JSXSpreadChild(_) => true,
        _ => false,
    };
    tracks == 0 && tree.elements[at].node.children.iter().any(is_value)
}

/// A page without its language.
pub fn language(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (element, _) in tree.html().filter(|(_, tag)| *tag == "html") {
        if !tree.is_given(element, "lang") && !element.is_open() {
            let message = "`<html>` does not say its language";
            let mut found = tree.at_tag(Code::LintA11yHtmlLang, message, element, "write `lang`");
            if let Some(lang) = element.attr("lang").and_then(|lang| written(tree.module, lang)) {
                found = found.note(format!("its `lang` is {lang}"));
            }
            out.push(found);
        }
    }
}
