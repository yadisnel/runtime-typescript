//! The class of each scope. A page has one colour for each class, in its light and dark themes.

use super::tokens::Scopes;

/// The class of the scopes that start with each name; the longest name that fits counts. An empty class takes the
/// colour of what is around away.
const CLASSES: [(&str, &str); 45] = [
    ("comment", "hl-comment"),
    ("constant", "hl-constant"),
    ("constant.character.escape", "hl-escape"),
    ("constant.numeric", "hl-number"),
    ("entity.name.class", "hl-type"),
    ("entity.name.function", "hl-function"),
    ("entity.name.namespace", "hl-type"),
    ("entity.name.section", "hl-heading"),
    ("entity.name.tag", "hl-tag"),
    ("entity.name.type", "hl-type"),
    ("entity.other.attribute-name", "hl-attribute"),
    ("entity.other.inherited-class", "hl-type"),
    ("invalid", "hl-invalid"),
    ("keyword", "hl-keyword"),
    ("keyword.operator", "hl-operator"),
    ("keyword.operator.expression", "hl-keyword"),
    ("keyword.operator.new", "hl-keyword"),
    ("keyword.other.unit", "hl-number"),
    ("markup.changed", "hl-changed"),
    ("markup.deleted", "hl-deleted"),
    ("markup.heading", "hl-heading"),
    ("markup.inserted", "hl-inserted"),
    ("meta.diff.header", "hl-heading"),
    ("meta.diff.range", "hl-changed"),
    ("meta.embedded", ""),
    ("meta.object-literal.key", "hl-property"),
    ("meta.template.expression", ""),
    ("punctuation.definition.template-expression", "hl-keyword"),
    ("punctuation.section.embedded", "hl-keyword"),
    ("storage", "hl-keyword"),
    ("storage.type.numeric", "hl-number"),
    ("string", "hl-string"),
    ("string.regexp", "hl-regexp"),
    ("support.class", "hl-type"),
    ("support.constant", "hl-constant"),
    ("support.function", "hl-function"),
    ("support.type", "hl-type"),
    ("support.type.primitive", "hl-type"),
    ("support.type.property-name", "hl-property"),
    ("variable", "hl-variable"),
    ("variable.language", "hl-keyword"),
    ("variable.object.property", "hl-property"),
    ("variable.other.constant", "hl-constant"),
    ("variable.other.property", "hl-property"),
    ("variable.parameter", "hl-variable"),
];

/// The class of a scope alone.
fn of(scope: &str) -> Option<&'static str> {
    let mut name = scope;
    loop {
        if let Ok(at) = CLASSES.binary_search_by_key(&name, |(name, _)| name) {
            return Some(CLASSES[at].1);
        }
        name = name.rsplit_once('.')?.0;
    }
}

/// The class of a part, from its innermost scope that has one.
pub(super) fn class(scopes: Option<&Scopes>) -> &'static str {
    let mut inwards = std::iter::successors(scopes, |scopes| scopes.outer.as_deref());
    inwards.find_map(|scopes| of(&scopes.name)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{CLASSES, of};

    #[test]
    fn the_longest_name_counts() {
        assert!(CLASSES.is_sorted());
        assert_eq!(of("keyword.control.ts"), Some("hl-keyword"));
        assert_eq!(of("keyword.operator.new.ts"), Some("hl-keyword"));
        assert_eq!(of("keyword.operator.assignment.ts"), Some("hl-operator"));
        assert_eq!((of("meta.embedded.block"), of("meta.function")), (Some(""), None));
    }
}
