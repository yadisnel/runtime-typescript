//! The regular expression and the text of a pattern that was read (URL Pattern Standard, sections 2.2 and 2.3).

use rt_regex::is_name_character;

use super::parts::{Modifier, Options, Part, Type, WILDCARD};

fn push_escaped(out: &mut String, text: &str, special: &str) {
    for c in text.chars() {
        if special.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
}

fn push_regex(out: &mut String, text: &str) {
    push_escaped(out, text, ".+*?^${}()[]|/\\");
}

/// Writes a fixed text so that a pattern reads it as such.
pub(super) fn push_text(out: &mut String, text: &str) {
    push_escaped(out, text, "+*?:{}()\\");
}

/// The regular expression of a name without one: up to the next delimiter.
pub(super) fn segment(options: Options) -> String {
    let mut out = "[^".to_owned();
    push_regex(&mut out, options.delimiter.map(String::from).as_deref().unwrap_or_default());
    out.push_str("]+?");
    out
}

/// The regular expression of a pattern, and the name of each of its groups.
pub(super) fn regex(parts: &[Part], options: Options) -> (String, Vec<String>) {
    let mut out = "^".to_owned();
    let mut names = Vec::new();
    for part in parts {
        if part.kind == Type::Fixed {
            if part.modifier == Modifier::None {
                push_regex(&mut out, &part.value);
            } else {
                out.push_str("(?:");
                push_regex(&mut out, &part.value);
                out.push(')');
                out.push_str(part.modifier.text());
            }
            continue;
        }
        names.push(part.name.clone());
        push_group(&mut out, part, options);
    }
    out.push('$');
    (out, names)
}

fn push_group(out: &mut String, part: &Part, options: Options) {
    let matcher = match part.kind {
        Type::Segment => segment(options),
        Type::Wildcard => WILDCARD.to_owned(),
        Type::Regexp | Type::Fixed => part.value.clone(),
    };
    let modifier = part.modifier.text();
    let is_repeated = matches!(part.modifier, Modifier::ZeroOrMore | Modifier::OneOrMore);
    if part.prefix.is_empty() && part.suffix.is_empty() {
        if is_repeated {
            out.extend(["((?:", &matcher, ")", modifier, ")"]);
        } else {
            out.extend(["(", &matcher, ")", modifier]);
        }
        return;
    }
    let (mut prefix, mut suffix) = (String::new(), String::new());
    push_regex(&mut prefix, &part.prefix);
    push_regex(&mut suffix, &part.suffix);
    if !is_repeated {
        out.extend(["(?:", &prefix, "(", &matcher, ")", &suffix, ")", modifier]);
        return;
    }
    // The first prefix and the last suffix are out of the group, and those between two matches are in it.
    let end = if part.modifier == Modifier::ZeroOrMore { "?" } else { "" };
    out.extend(["(?:", &prefix, "((?:", &matcher, ")(?:", &suffix, &prefix]);
    out.extend(["(?:", &matcher, "))*)", &suffix, ")", end]);
}

fn starts_with_name_character(text: &str) -> bool {
    text.chars().next().is_some_and(|c| is_name_character(c, false))
}

/// Whether a group needs braces so that what is around it is not read as part of it.
fn needs_braces(before: Option<&Part>, part: &Part, after: Option<&Part>, options: Options) -> bool {
    if !part.suffix.is_empty() || (!part.prefix.is_empty() && !options.is_prefix(&part.prefix)) {
        return true;
    }
    if part.has_own_name()
        && part.kind == Type::Segment
        && part.modifier == Modifier::None
        && let Some(after) = after.filter(|after| after.prefix.is_empty() && after.suffix.is_empty())
    {
        let is_joined =
            if after.kind == Type::Fixed { starts_with_name_character(&after.value) } else { !after.has_own_name() };
        if is_joined {
            return true;
        }
    }
    part.prefix.is_empty()
        && before.is_some_and(|before| {
            before.kind == Type::Fixed && options.prefix.is_some_and(|prefix| before.value.ends_with(prefix))
        })
}

/// Writes a pattern again, each of the same meaning in the same way.
pub(super) fn pattern(parts: &[Part], options: Options) -> String {
    let mut out = String::new();
    for (at, part) in parts.iter().enumerate() {
        if part.kind == Type::Fixed {
            let has_braces = part.modifier != Modifier::None;
            out.push_str(if has_braces { "{" } else { "" });
            push_text(&mut out, &part.value);
            out.push_str(if has_braces { "}" } else { "" });
            out.push_str(part.modifier.text());
            continue;
        }
        let before = at.checked_sub(1).and_then(|at| parts.get(at));
        let has_braces = needs_braces(before, part, parts.get(at + 1), options);
        out.push_str(if has_braces { "{" } else { "" });
        push_text(&mut out, &part.prefix);
        push_matcher(&mut out, before, part, has_braces, options);
        push_text(&mut out, &part.suffix);
        out.push_str(if has_braces { "}" } else { "" });
        out.push_str(part.modifier.text());
    }
    out
}

fn push_matcher(out: &mut String, before: Option<&Part>, part: &Part, has_braces: bool, options: Options) {
    let has_name = part.has_own_name();
    if has_name {
        out.push(':');
        out.push_str(&part.name);
    }
    match part.kind {
        Type::Regexp => out.extend(["(", &part.value, ")"]),
        Type::Segment if !has_name => out.extend(["(", &segment(options), ")"]),
        Type::Segment if starts_with_name_character(&part.suffix) => out.push('\\'),
        Type::Segment | Type::Fixed => {}
        Type::Wildcard => {
            let is_alone = before.is_none_or(|before| before.kind == Type::Fixed || before.modifier != Modifier::None);
            let is_star = !has_name && (is_alone || has_braces || !part.prefix.is_empty());
            out.push_str(if is_star { "*" } else { "(.*)" });
        }
    }
}
