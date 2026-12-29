//! `[boundaries]` and `[workspace.boundaries]` of a manifest (059 FR-013), and the names of the layers in their rules.

use std::ops::Range;

use rt_toml::tree::{Item, Table, Value};
use rtc_resolve::boundaries::{Layer, List, Rule};

use crate::manifest::Wrong;

/// The layers and the rules of a table. The place of each rule is its line: who prints it knows the file.
#[derive(Clone, Debug, Default)]
pub struct Boundaries {
    /// The layers, in their order.
    pub layers: Vec<Layer>,
    /// The rules, in their order.
    pub rules: Vec<Rule>,
}

/// What a table may have, and what is wrong with it.
struct Reader<'t> {
    text: &'t str,
    /// The path of the table, for the messages.
    path: &'static str,
    found: &'t mut Vec<Wrong>,
}

/// What `[boundaries]` says; `packages` are the names that a pattern may have besides those of the layers.
pub(crate) fn of_package(item: Option<&Item>, text: &str, packages: &[&str], found: &mut Vec<Wrong>) -> Boundaries {
    let mut reader = Reader { text, path: "boundaries", found };
    let Some(table) = reader.table(item, &["layers", "rules"]) else { return Boundaries::default() };
    let layers: Vec<Layer> = reader.items(table, "layers").into_iter().filter_map(|item| reader.layer(item)).collect();
    let rules = reader.items(table, "rules");
    let known: Vec<&str> = layers.iter().map(|layer| layer.name.as_str()).collect();
    let rules = rules.into_iter().filter_map(|item| {
        let rule = reader.rule(item)?;
        reader.layers_of(&rule, item, &known, packages);
        Some(rule)
    });
    Boundaries { rules: rules.collect(), layers }
}

/// What `[workspace.boundaries]` says: rules between packages, without layers.
pub(crate) fn of_workspace(item: Option<&Item>, text: &str, found: &mut Vec<Wrong>) -> Vec<Rule> {
    let mut reader = Reader { text, path: "workspace.boundaries", found };
    let Some(table) = reader.table(item, &["rules"]) else { return Vec::new() };
    reader.items(table, "rules").into_iter().filter_map(|item| reader.rule(item)).collect()
}

/// Whether a pattern can only be the name of a layer or of a package without a scope.
fn is_plain(pattern: &str) -> bool {
    !pattern.contains(['*', ':', '/', '@', '.'])
}

impl Reader<'_> {
    fn wrong(&mut self, span: &Range<usize>, why: &str) {
        self.found.push((span.clone(), format!("`{}` {why}", self.path)));
    }

    /// The table of a value, when it has no other key.
    fn table<'i>(&mut self, item: Option<&'i Item>, keys: &[&str]) -> Option<&'i Table> {
        let item = item?;
        let Value::Table(table) = &item.value else {
            self.wrong(&item.span, &format!("has a table there, and this is {}", item.value.kind()));
            return None;
        };
        if let Some((key, _)) = table.iter().find(|(key, _)| !keys.contains(&key.name.as_str())) {
            let known: Vec<String> = keys.iter().map(|key| format!("`{key}`")).collect();
            self.wrong(&key.span, &format!("has no key `{}` there; it has {}", key.name, known.join(", ")));
        }
        Some(table)
    }

    /// The values of a list, which may not be there.
    fn items<'i>(&mut self, table: &'i Table, name: &str) -> Vec<&'i Item> {
        match table.get(name) {
            None => Vec::new(),
            Some(Item { value: Value::Array(items), .. }) => items.iter().collect(),
            Some(item) => {
                self.wrong(&item.span, &format!("has `{name}`, which is a list of tables"));
                Vec::new()
            }
        }
    }

    /// The text of a key that has to be there.
    fn text(&mut self, table: &Table, name: &str, span: &Range<usize>) -> Option<String> {
        match table.get(name).map(|item| &item.value) {
            Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
            _ => {
                self.wrong(span, &format!("needs a text in `{name}`"));
                None
            }
        }
    }

    fn layer(&mut self, item: &Item) -> Option<Layer> {
        let table = self.table(Some(item), &["name", "path"])?;
        let (name, path) = (self.text(table, "name", &item.span), self.text(table, "path", &item.span));
        let layer = Layer { name: name?, path: path? };
        if !is_plain(&layer.name) {
            self.wrong(&item.span, &format!("calls a layer `{}`; its name is a word", layer.name));
            return None;
        }
        Some(layer)
    }

    fn rule(&mut self, item: &Item) -> Option<Rule> {
        let table = self.table(Some(item), &["from", "allow", "deny"])?;
        let from = self.text(table, "from", &item.span)?;
        let list = match (table.get("allow"), table.get("deny")) {
            (Some(allow), None) => List::Allow(self.patterns(allow)?),
            (None, Some(deny)) => List::Deny(self.patterns(deny)?),
            _ => {
                self.wrong(&item.span, "needs `allow` or `deny` in each rule, and not both");
                return None;
            }
        };
        let before = self.text.get(..item.span.start).unwrap_or_default();
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        Some(Rule { from, list, place: line.to_string() })
    }

    fn patterns(&mut self, item: &Item) -> Option<Vec<String>> {
        let text = |item: &Item| if let Value::String(text) = &item.value { Some(text.clone()) } else { None };
        let texts = match &item.value {
            Value::Array(items) => items.iter().map(text).collect::<Option<Vec<String>>>(),
            _ => None,
        };
        if texts.is_none() {
            self.wrong(&item.span, "has a list of texts in each rule");
        }
        texts
    }

    /// A rule names layers that exist.
    fn layers_of(&mut self, rule: &Rule, item: &Item, known: &[&str], packages: &[&str]) {
        let (List::Allow(patterns) | List::Deny(patterns)) = &rule.list;
        let is_unknown = |pattern: &&String| {
            let pattern = pattern.as_str();
            is_plain(pattern) && !known.contains(&pattern) && !packages.contains(&pattern)
        };
        let from = Some(&rule.from).filter(|from| is_plain(from) && !known.contains(&from.as_str()));
        if let Some(name) = from.or_else(|| patterns.iter().find(is_unknown)) {
            let known = if known.is_empty() { "none".to_owned() } else { known.join(", ") };
            self.wrong(&item.span, &format!("names the layer `{name}`, and the layers are: {known}"));
        }
    }
}
