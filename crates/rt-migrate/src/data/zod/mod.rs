//! The schemas of Zod as types that `rt:validate` checks. A schema is converted with all that uses it, or it stays.

mod schema;
mod types;
mod uses;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_swc::ast::{ExportSpecifier, ImportSpecifier, ModuleDecl, ModuleItem};

use super::Texts;
use super::facts::{Facts, Key, Origin, exported, exported_as, facts, origin};
use crate::edits::{Edits, range, text_of};
use crate::react::names::Alias;
use crate::report::Report;
use crate::source::Read;
use crate::tidy::written as import_text;
use schema::{Found, Left, Note, Reader, Schema};
use types::{Names, completed_name, declared, input_name, of_module, written};
use uses::{How, Target, Use, uses};

/// The specifiers of Zod.
pub const ZOD: [&str; 4] = ["zod", "zod/v3", "zod/v4", "zod/v4-mini"];
const VALIDATE: &str = "rt:validate";
const TAKEN: Left = "the file has something with the name of what it needs from `rt:validate`";
const TOGETHER: Left = "it goes with another part that is left";

/// The uses of an item, by its file and its place there.
type Items = BTreeMap<(usize, usize), Vec<Use>>;

/// A project that is being converted.
struct Zod<'r, 'm> {
    reader: Reader<'r, 'm>,
    schemas: BTreeMap<Key, Result<(Schema, Found), Left>>,
    items: Items,
    left: HashMap<Key, Left>,
    /// The items that stay as they were.
    kept: HashSet<(usize, usize)>,
    names: Names,
}

/// Converts the schemas in the changes of each file.
pub fn convert(modules: &[Read<'_>], alias: Option<&Alias>, report: &mut Report) -> Vec<Texts> {
    let facts = facts(modules, alias);
    if !facts.iter().any(|own| own.imported(|package| ZOD.contains(&package)).next().is_some()) {
        return Vec::new();
    }
    let mut own = Zod::new(Reader { modules, facts: &facts });
    own.settle();
    own.tell(report);
    (0..modules.len()).filter_map(|file| own.file(file)).collect()
}

impl<'r, 'm> Zod<'r, 'm> {
    fn new(reader: Reader<'r, 'm>) -> Self {
        let mut keys = BTreeSet::new();
        for (file, own) in reader.facts.iter().enumerate() {
            let all = own.consts.keys().map(|name| Key { file, name: name.clone() });
            keys.extend(all.filter(|key| reader.is_schema(key)));
        }
        let read = |key: &Key| {
            let mut found = Found::default();
            let value = reader.facts[key.file].consts[&key.name].value;
            reader.schema(key.file, value, &mut found).map(|schema| (schema, found))
        };
        let schemas = keys.iter().map(|key| (key.clone(), read(key))).collect();
        let mut items = Items::new();
        for (file, module) in reader.modules.iter().enumerate() {
            let is_own = |item: &ModuleItem| {
                let at = range(item);
                keys.iter().any(|key| key.file == file && reader.facts[file].consts[&key.name].at == at)
            };
            for (place, item) in module.ast.body.iter().enumerate().filter(|(_, item)| !is_own(item)) {
                let own = uses(&reader, file, item);
                if !own.is_empty() {
                    items.insert((file, place), own);
                }
            }
        }
        Self { reader, schemas, items, left: HashMap::new(), kept: HashSet::new(), names: Names::new() }
    }

    fn facts(&self, file: usize) -> &'r Facts<'m> {
        &self.reader.facts[file]
    }

    /// Finds what is left: a schema that is no type, with all that goes with it.
    fn settle(&mut self) {
        let wrong = self.schemas.iter().filter_map(|(key, own)| own.as_ref().err().map(|why| (key.clone(), *why)));
        self.left = wrong.collect();
        loop {
            self.spread();
            self.name();
            let Some(key) = self.schemas.keys().find(|key| !self.left.contains_key(key) && self.clashes(key)) else {
                break;
            };
            self.left.insert(key.clone(), TAKEN);
        }
        // An error of Zod may be of any schema.
        let has_left = !self.left.is_empty() || !self.kept.is_empty();
        let of_errors = self.items.iter().filter(|(_, own)| own.iter().any(|own| matches!(own, Use::Error { .. })));
        let of_errors: Vec<(usize, usize)> = of_errors.map(|(at, _)| *at).collect();
        if has_left && of_errors.iter().any(|at| !self.kept.contains(at)) {
            self.kept.extend(of_errors);
            self.spread();
            self.name();
        }
    }

    /// Leaves what goes with a part that is left, until nothing more does.
    fn spread(&mut self) {
        loop {
            let before = (self.left.len(), self.kept.len());
            for (at, own) in &self.items {
                let keys: BTreeSet<&Key> = own.iter().flat_map(keys_of).collect();
                for own in own {
                    if let Use::Left { key, why } = own {
                        self.kept.insert(*at);
                        self.left.extend(key.iter().map(|key| (key.clone(), *why)));
                    }
                }
                if self.kept.contains(at) || keys.iter().any(|key| self.left.contains_key(key)) {
                    self.kept.insert(*at);
                    for key in keys {
                        self.left.entry(key.clone()).or_insert(TOGETHER);
                    }
                }
            }
            for (key, own) in &self.schemas {
                let Ok((schema, found)) = own else { continue };
                let mut inside = BTreeSet::new();
                schema.named(&mut inside);
                inside.extend(&found.taken);
                if self.left.contains_key(key) || inside.iter().any(|key| self.left.contains_key(key)) {
                    for key in inside.into_iter().chain([key]) {
                        self.left.entry(key.clone()).or_insert(TOGETHER);
                    }
                }
            }
            if before == (self.left.len(), self.kept.len()) {
                break;
            }
        }
    }

    /// Whether a file that says the schema `key` has a name of `rt:validate` for something else.
    fn clashes(&self, key: &Key) -> bool {
        let files = self.files(key);
        let mut text = String::from("validate tryValidate is ");
        if let Some(Ok((schema, _))) = self.schemas.get(key) {
            text.push_str(&written(schema, &self.names));
        }
        files.iter().any(|file| of_module(&text).any(|name| self.facts(*file).has(name)))
            || self.names.get(key).is_none_or(|own| files.iter().any(|file| !self.is_free(*file, key, own)))
    }

    /// The files that say a schema.
    fn files(&self, key: &Key) -> BTreeSet<usize> {
        let of_items = self.items.iter().filter(|(_, own)| own.iter().any(|own| keys_of(own).contains(key)));
        let imported = (0..self.reader.facts.len()).filter(|file| self.reader.local(*file, key).is_some());
        of_items.map(|((file, _), _)| *file).chain(imported).chain([key.file]).collect()
    }

    /// The `z.infer` of a schema in its file.
    fn alias(&self, key: &Key) -> Option<String> {
        let own = self.facts(key.file).types.iter().filter(|(_, own)| {
            let uses = self.reader.modules[key.file].ast.body.iter().position(|item| range(item) == own.at);
            let uses = uses.and_then(|place| self.items.get(&(key.file, place)));
            uses.is_some_and(|uses| {
                matches!(uses.as_slice(), [Use::Infer { key: other, at, is_input: false }]
                    if other == key && *at == range(own.value))
            })
        });
        own.map(|(name, _)| name).min().cloned()
    }

    /// Whether `name` may be the type of a schema in the file `file`.
    fn is_free(&self, file: usize, key: &Key, name: &str) -> bool {
        if !self.facts(file).has(name) {
            return true;
        }
        let is_schema = |other: &Key| other == key || Some(&other.name) == self.alias(key).as_ref();
        let own = origin(self.reader.facts, file, name);
        matches!(own, Some(Origin::Own(other)) if other.file == key.file && is_schema(&other))
    }

    /// Gives each schema its name as a type.
    fn name(&mut self) {
        let mut names = Names::new();
        let mut taken: HashSet<(usize, String)> = HashSet::new();
        for key in self.schemas.keys().filter(|key| !self.left.contains_key(key)) {
            let whole = key.name.split_at_checked(1);
            let whole = whole.map_or_else(String::new, |(start, rest)| start.to_uppercase() + rest);
            let short = whole.strip_suffix("Schema").filter(|own| !own.is_empty()).unwrap_or(&whole).to_owned();
            let files = self.files(key);
            let mut all = self.alias(key).into_iter().chain([short, whole]);
            let own = all.find(|name| {
                files.iter().all(|file| self.is_free(*file, key, name) && !taken.contains(&(*file, name.clone())))
            });
            let Some(own) = own else { continue };
            taken.extend(files.iter().map(|file| (*file, own.clone())));
            names.insert(key.clone(), own);
        }
        self.names = names;
    }

    fn tell(&self, report: &mut Report) {
        for (key, own) in &self.schemas {
            let module = &self.reader.modules[key.file];
            let at = self.facts(key.file).consts[&key.name].at.clone();
            if let Some(why) = self.left.get(key) {
                report.left((module.path, module.text), at, &format!("`{}`", key.name), why);
                continue;
            }
            let Ok((_, found)) = own else { continue };
            let notes: Vec<&str> = found.notes.iter().map(|own: &Note| own.text()).collect();
            let more = if notes.is_empty() { String::new() } else { format!(": {}", notes.join("; ")) };
            report.converted(module.path, format!("`{}`, as the type `{}`{more}", key.name, self.names[key]));
        }
        for ((file, place), own) in &self.items {
            let module = &self.reader.modules[*file];
            let why = own.iter().find_map(|own| match own {
                Use::Left { key: None, why } => Some(*why),
                _ => None,
            });
            let own = why.or_else(|| {
                own.iter().find_map(|own| match own {
                    Use::Error { .. } if self.kept.contains(&(*file, *place)) => Some(TOGETHER),
                    _ => None,
                })
            });
            if let Some(why) = own {
                let item = &module.ast.body[*place];
                let start = text_of(module.text, item).lines().next().unwrap_or_default().trim_end_matches(['{', ' ']);
                report.left((module.path, module.text), range(item), &format!("`{start}`"), why);
            }
        }
    }

    /// The changes of a file; nothing when it has none.
    fn file(&self, file: usize) -> Option<Texts> {
        let mut edits = Edits::default();
        // What is written in the file, whose names tell what it imports.
        let mut said = String::new();
        let mut put = |edits: &mut Edits, at, text: String| {
            said.push_str(&text);
            said.push(' ');
            edits.replace(at, text);
        };
        for (key, own) in self.schemas.iter().filter(|(key, _)| key.file == file && !self.left.contains_key(key)) {
            let (Ok((schema, _)), facts) = (own, self.facts(file)) else { continue };
            let alias = self.alias(key).filter(|own| *own == self.names[key]);
            let is_exported = |name: &str| facts.exports(name);
            let is_exported = is_exported(&key.name) || alias.as_deref().is_some_and(is_exported);
            let text = declared(schema, &self.names[key], &self.names, is_exported);
            put(&mut edits, facts.consts[&key.name].at.clone(), text);
        }
        let module = &self.reader.modules[file];
        for ((_, place), own) in self.items.range((file, 0)..(file + 1, 0)) {
            if self.kept.contains(&(file, *place)) {
                continue;
            }
            let item = &module.ast.body[*place];
            if let [Use::Infer { key, at, .. }] = own.as_slice()
                && key.file == file
                && self.alias(key).as_ref() == Some(&self.names[key])
                && self.facts(file).types.get(&self.names[key]).is_some_and(|own| range(own.value) == *at)
            {
                edits.remove(module.text, range(item));
                continue;
            }
            for own in own {
                self.used(own, &mut edits, &mut put);
            }
        }
        for item in &module.ast.body {
            self.passed(file, item, &mut edits);
        }
        if edits.is_empty() {
            return None;
        }
        let mut imports: BTreeSet<String> = of_module(&said).map(str::to_owned).collect();
        let is_type = |name: &str| name.starts_with(char::is_uppercase) && name != "ValidationError";
        imports = imports.into_iter().map(|name| if is_type(&name) { format!("type {name}") } else { name }).collect();
        let imports = if imports.is_empty() { Vec::new() } else { vec![(VALIDATE.to_owned(), imports)] };
        Some(Texts { file, edits, imports: imports.into_iter().collect() })
    }

    /// Writes a use as rt has it.
    fn used(&self, own: &Use, edits: &mut Edits, put: &mut impl FnMut(&mut Edits, std::ops::Range<usize>, String)) {
        match own {
            Use::Call { target, how, callee, whole, end } => {
                let (ty, completed) = match target {
                    Target::Named(key) => {
                        let name = &self.names[key];
                        let has_defaults =
                            self.schemas[key].as_ref().is_ok_and(|(schema, _)| schema.defaults().next().is_some());
                        if has_defaults { (input_name(name), Some(completed_name(name))) } else { (name.clone(), None) }
                    }
                    Target::Written(own) => (written(&own.0, &self.names), None),
                };
                let (function, after) = match (how, &completed) {
                    (How::Is, _) => ("is", String::new()),
                    (How::Safe, None) => ("tryValidate", String::new()),
                    (How::Safe, Some(own)) => ("tryValidate", format!(".map({own})")),
                    (How::Parse, None) => ("validate", String::new()),
                    (How::Parse, Some(_)) => ("validate", ")".to_owned()),
                };
                let before = completed.filter(|_| *how == How::Parse).map(|own| format!("{own}(")).unwrap_or_default();
                put(edits, callee.clone(), format!("{before}{function}<{ty}>"));
                if *end < whole.end || !after.is_empty() {
                    edits.replace(*end..whole.end, after);
                }
            }
            Use::Infer { key, at, is_input } => {
                let name = &self.names[key];
                let has_defaults =
                    self.schemas[key].as_ref().is_ok_and(|(schema, _)| schema.defaults().next().is_some());
                edits.replace(at.clone(), if *is_input && has_defaults { input_name(name) } else { name.clone() });
            }
            Use::Name { at, text } => edits.replace(at.clone(), *text),
            Use::Error { at } => put(edits, at.clone(), "ValidationError".to_owned()),
            Use::Body { at } => edits.replace(*at..*at, ": unknown"),
            Use::Left { .. } => {}
        }
    }

    /// The names that a schema has for the files that import it.
    fn given(&self, key: &Key) -> Vec<String> {
        let name = &self.names[key];
        let mut out = vec![format!("type {name}")];
        if self.schemas[key].as_ref().is_ok_and(|(schema, _)| schema.defaults().next().is_some()) {
            out.extend([format!("type {}", input_name(name)), completed_name(name)]);
        }
        out
    }

    /// The names of a list with the types in the place of the schemas; nothing when it has none.
    fn listed<'t>(&self, all: impl Iterator<Item = (Option<Key>, &'t str)>, is_of_types: bool) -> Option<String> {
        let mut said: BTreeSet<String> = BTreeSet::new();
        let mut list: Vec<String> = Vec::new();
        let mut is_changed = false;
        for (key, text) in all {
            is_changed |= key.is_some();
            for whole in key.map_or_else(|| vec![text.to_owned()], |key| self.given(&key)) {
                let is_type = whole.starts_with("type ");
                let name = whole.trim_start_matches("type ").to_owned();
                // An import of types has no functions, and does not say `type` twice.
                if (is_type || !is_of_types || whole == text) && said.insert(name.clone()) {
                    list.push(if is_of_types { name } else { whole });
                }
            }
        }
        is_changed.then(|| list.join(", "))
    }

    /// Changes the schemas that an import or an export names into their types.
    fn passed(&self, file: usize, item: &ModuleItem, edits: &mut Edits) {
        let text = self.reader.modules[file].text;
        let is_converted = |key: &Key| self.names.contains_key(key);
        let own = |name: &str| match origin(self.reader.facts, file, name) {
            Some(Origin::Own(key)) => Some(key).filter(is_converted),
            _ => None,
        };
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => {
                let named = import.specifiers.iter().filter_map(|specifier| {
                    let ImportSpecifier::Named(named) = specifier else { return None };
                    Some((own(&named.local.sym), import_text(text, specifier)))
                });
                let Some(list) = self.listed(named, import.type_only) else { return };
                let others = import.specifiers.iter().filter(|own| !matches!(own, ImportSpecifier::Named(_)));
                let mut whole: Vec<String> = others.map(|own| import_text(text, own).to_owned()).collect();
                whole.push(format!("{{ {list} }}"));
                let word = if import.type_only { "import type" } else { "import" };
                let source = text_of(text, import.src.as_ref());
                edits.replace(range(item), format!("{word} {} from {source};", whole.join(", ")));
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => {
                let named = export.specifiers.iter().map(|specifier| {
                    let key = match specifier {
                        ExportSpecifier::Named(named) if export.src.is_none() => own(&exported(&named.orig)),
                        ExportSpecifier::Named(named) => {
                            let name = exported(named.exported.as_ref().unwrap_or(&named.orig));
                            exported_as(self.reader.facts, file, &name).filter(is_converted)
                        }
                        _ => None,
                    };
                    (key, text_of(text, specifier))
                });
                let Some(list) = self.listed(named, export.type_only) else { return };
                let word = if export.type_only { "export type" } else { "export" };
                let from = export.src.as_ref().map(|own| format!(" from {}", text_of(text, own.as_ref())));
                edits.replace(range(item), format!("{word} {{ {list} }}{};", from.unwrap_or_default()));
            }
            _ => {}
        }
    }
}

/// The schemas that a use names.
fn keys_of(own: &Use) -> BTreeSet<&Key> {
    match own {
        Use::Call { target: Target::Named(key), .. } | Use::Infer { key, .. } => BTreeSet::from([key]),
        Use::Call { target: Target::Written(own), .. } => {
            let mut out: BTreeSet<&Key> = own.1.taken.iter().collect();
            own.0.named(&mut out);
            out
        }
        Use::Left { key, .. } => key.iter().collect(),
        _ => BTreeSet::new(),
    }
}
