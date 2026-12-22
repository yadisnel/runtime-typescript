//! The rules about the keyboard: `lint::a11y-click-events`, `lint::a11y-tabindex-positive` and
//! `lint::a11y-autofocus`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::common::Spanned;

use super::element::{Element, Tag, Tree};

/// The elements that the keyboard reaches and presses by itself.
const PRESSED: [&str; 7] = ["button", "select", "textarea", "option", "summary", "label", "details"];
/// The events of a key.
const KEYS: [&str; 3] = ["onKeyDown", "onKeyUp", "onKeyPress"];

/// A click that only a mouse makes.
pub fn clicks(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (element, tag) in tree.html() {
        let Some(click) = element.attr("onClick") else { continue };
        if element.is_open() || is_pressed(tree, element, tag) || is_ornament(tree, element) {
            continue;
        }
        let missing = [
            (!element.has("role")).then_some("a role"),
            (!element.has("tabIndex")).then_some("a `tabIndex`"),
            (!KEYS.iter().any(|key| element.has(key))).then_some("a key handler"),
        ];
        let missing: Vec<&str> = missing.into_iter().flatten().collect();
        if !missing.is_empty() {
            let message = format!("`<{tag}>` has `onClick` without {}", missing.join(" or "));
            out.push(tree.at(Code::LintA11yClickEvents, message, click.span(), "the keyboard does not reach it"));
        }
    }
}

fn is_pressed(tree: &Tree<'_, '_>, element: &Element<'_>, tag: &str) -> bool {
    match tag {
        "a" | "area" => element.has("href"),
        "input" => tree.text(element, "type").as_deref() != Some("hidden"),
        "audio" | "video" => element.has("controls"),
        _ => PRESSED.contains(&tag) || element.has("contentEditable"),
    }
}

/// Whether an element says that it is there only for the eyes.
fn is_ornament(tree: &Tree<'_, '_>, element: &Element<'_>) -> bool {
    tree.is_hidden(element) || matches!(tree.text(element, "role").as_deref(), Some("none" | "presentation"))
}

/// A place in the order of the keyboard before that of the page.
pub fn positions(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (element, _) in tree.html() {
        let Some(attr) = element.attr("tabIndex") else { continue };
        let place = tree.text(element, "tabIndex").and_then(|text| text.trim().parse::<f64>().ok());
        if let Some(place) = place.filter(|place| *place > 0.0) {
            let message = format!("`tabIndex` {place} changes the order of the keyboard");
            out.push(tree.at(Code::LintA11yTabindexPositive, message, attr.span(), "write 0, or -1"));
        }
    }
}

/// An element that takes the focus when the page opens. In a dialog it is what the person expects.
pub fn auto_focus(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (element, tag) in tree.html() {
        let Some(attr) = element.attr("autoFocus") else { continue };
        let is_dialog = |outer: &Element<'_>| outer.tag == Tag::Html("dialog");
        let is_off = tree.text(element, "autoFocus").as_deref() == Some("false");
        if !is_off && !is_dialog(element) && !tree.around(element).any(is_dialog) {
            let message = format!("`<{tag}>` takes the focus without being asked");
            out.push(tree.at(Code::LintA11yAutofocus, message, attr.span(), "the person loses their place"));
        }
    }
}
