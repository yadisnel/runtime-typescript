//! `lint::a11y-aria-valid`: roles and `aria-*` attributes that do not exist, or that their element does not take.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::common::Spanned;

use super::element::{Element, Tree};
use super::roles::{ATTRIBUTES, NAMED_BY_OTHERS, Value, exists, implicit, permitted, required, takes};

/// The elements that take neither a role nor an `aria-*` attribute (ARIA in HTML, section 4).
const WITHOUT: [&str; 18] = [
    "base", "col", "colgroup", "head", "html", "link", "map", "meta", "noscript", "param", "script", "slot", "source",
    "style", "template", "title", "track", "datalist",
];
/// The types of `<input>` that have the state of their role by themselves.
const WITH_STATE: [&str; 3] = ["checkbox", "radio", "range"];

/// What is wrong with the roles and the attributes of each element.
pub fn check(tree: &Tree<'_, '_>, out: &mut Vec<Diagnostic>) {
    for (element, tag) in tree.html() {
        let of_role = role(tree, element, tag, out);
        for (name, attr) in element.attrs().filter(|(name, _)| name.starts_with("aria-")) {
            let problem = attribute(tree, element, tag, name, of_role.as_deref());
            out.extend(problem.map(|(message, label)| tree.at(Code::LintA11yAriaValid, message, attr.span(), &label)));
        }
    }
}

/// The role of an element, when the module says it. What is wrong with the one it is given goes to `out`.
fn role(tree: &Tree<'_, '_>, element: &Element<'_>, tag: &str, out: &mut Vec<Diagnostic>) -> Option<String> {
    let ty = tree.text(element, "type");
    // An `<input>` whose type is not known may be any of them.
    let is_known = tag != "input" || !element.has("type") || ty.is_some();
    let own = implicit(tag, ty.as_deref(), element.has("href")).filter(|_| is_known);
    let Some(attr) = element.attr("role") else { return own.filter(|_| !element.is_open()).map(str::to_owned) };
    let given = tree.text(element, "role")?;
    let given: Vec<&str> =
        given.split_whitespace().filter(|role| !NAMED_BY_OTHERS.iter().any(|start| role.starts_with(start))).collect();
    let mut problem = |message: String, label: &str| {
        out.push(tree.at(Code::LintA11yAriaValid, message, attr.span(), label));
    };
    if let Some(unknown) = given.iter().find(|role| !exists(role)) {
        problem(format!("there is no role `{unknown}`"), "not a role of ARIA");
        return None;
    }
    let first = *given.first()?;
    let all = permitted(tag, ty.as_deref(), element.has("href")).filter(|_| is_known);
    if let Some(wrong) = given.iter().find(|role| all.is_some_and(|all| !all.contains(role))) {
        problem(format!("`<{tag}>` does not take the role `{wrong}`"), "it has its own meaning");
        return None;
    }
    let has_state = own == Some(first) || ty.is_some_and(|ty| WITH_STATE.contains(&ty.as_str()));
    let missing: Vec<&str> = required(first).iter().copied().filter(|name| !element.has(name)).collect();
    if !missing.is_empty() && !has_state && !element.is_open() {
        problem(format!("the role `{first}` needs `{}`", missing.join("` and `")), "its state is not said");
    }
    Some(first.to_owned())
}

/// What is wrong with an attribute: the message and the label.
fn attribute(
    tree: &Tree<'_, '_>,
    element: &Element<'_>,
    tag: &str,
    name: &str,
    role: Option<&str>,
) -> Option<(String, String)> {
    let Some((_, value)) = ATTRIBUTES.iter().find(|(own, _)| *own == name) else {
        return Some((format!("there is no attribute `{name}`"), "not an attribute of ARIA".to_owned()));
    };
    if WITHOUT.contains(&tag) {
        return Some((format!("`<{tag}>` takes no `{name}`"), "nobody reads it".to_owned()));
    }
    if let Some(text) = tree.text(element, name)
        && !value.admits(&text)
    {
        return Some((format!("`{name}` cannot be `{text}`"), value.expected()));
    }
    let ty = tree.text(element, "type");
    if name == "aria-checked" && tag == "input" && matches!(ty.as_deref(), Some("checkbox" | "radio")) {
        return Some((format!("`<input>` says by itself what `{name}` says"), "write `checked`".to_owned()));
    }
    let role = role.filter(|role| !takes(role, name))?;
    let owner = if element.has("role") { format!("the role `{role}`") } else { format!("`<{tag}>`") };
    Some((format!("{owner} takes no `{name}`"), "it says nothing here".to_owned()))
}

impl Value {
    fn admits(self, text: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Integer => text.trim().parse::<i64>().is_ok(),
            Self::Number => text.trim().parse::<f64>().is_ok(),
            Self::One(words) => words.contains(&text),
            Self::Several(words) => text.split_whitespace().all(|word| words.contains(&word)),
        }
    }

    fn expected(self) -> String {
        let listed = |words: &[&str]| words.iter().map(|word| format!("`{word}`")).collect::<Vec<_>>().join(", ");
        match self {
            Self::Any => String::new(),
            Self::Integer => "an integer".to_owned(),
            Self::Number => "a number".to_owned(),
            Self::One(words) => format!("one of {}", listed(words)),
            Self::Several(words) => format!("some of {}", listed(words)),
        }
    }
}
