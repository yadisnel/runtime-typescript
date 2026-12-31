//! The messages that the islands use. The browser gets, beside the module of an island, the texts that its code names
//! in the language of the page. A tree that is not all in the program goes whole in the module that has it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rt_blake3::hash;
use rtc_analysis::templates::known_text;
use rtc_client::Said;
use rtc_swc::ast::{CallExpr, Callee, Expr, MemberExpr, MemberProp, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::ir::Program;

use super::trees::{DEFINE, Reader, TRANSLATE, Tree, USE, own, plain, properties, values};

/// The method that says whether a language has a text.
const HAS: &str = "has";
/// The language of the texts of the base locale, whose tag the program does not say.
const BASE: &str = "";

type Texts = BTreeMap<String, String>;
/// A variable of the program: its file and the place of its name.
type Variable = (usize, Span);

/// Some messages whose texts are all in the program.
struct Definition {
    id: String,
    base: Texts,
    translations: Vec<(String, Texts)>,
}

/// A use of the language of a page, or of some messages.
struct Use {
    file: usize,
    span: Span,
    /// The messages, by their index; none for the language alone.
    of: Option<usize>,
    /// The text; none for any of them.
    key: Option<String>,
    /// Whether it may be in a language that is not that of the page.
    is_everywhere: bool,
}

/// The texts of an island in a language.
pub(crate) struct TextFile {
    /// The language, empty for the base locale.
    pub locale: String,
    pub said: Said,
}

/// The messages of a program, for its islands.
#[derive(Default)]
pub(crate) struct Extracted {
    /// The name of the messages that each call of `defineMessages` makes, by its place.
    pub ids: HashMap<Variable, String>,
    definitions: Vec<Definition>,
    uses: Vec<Use>,
}

/// Reads the messages of `program` and where it uses them.
pub(crate) fn extracted(program: &Program) -> Extracted {
    let values = values(program);
    let reader = Reader { program, values: &values };
    let mut out = Extracted::default();
    let mut variables = HashMap::new();
    let mut found: Vec<(Variable, usize, &CallExpr)> = Vec::new();
    for (variable, value) in values.iter().filter(|(_, value)| value.is_constant) {
        if let Expr::Call(call) = plain(value.expr)
            && reader.calls_function(value.file, call, DEFINE)
        {
            found.push((*variable, value.file, call));
        }
    }
    found.sort_by_key(|((file, name), ..)| (*file, name.lo));
    for (variable, file, call) in found {
        let Some((base, translations)) = known(reader, file, call) else { continue };
        let id = name_of(program, file, out.definitions.len());
        out.ids.insert((file, call.span), id.clone());
        variables.insert(variable, out.definitions.len());
        out.definitions.push(Definition { id, base, translations });
    }
    let mut finder = Finder { reader, variables: &variables, file: 0, seen: HashSet::new(), uses: Vec::new() };
    for (file, module) in own(program) {
        finder.file = file;
        finder.seen.clear();
        walk_module(&mut finder, module);
    }
    out.uses = finder.uses;
    out
}

/// The name of the messages number `at`, of `file`. Another build of the program gives it to no others.
fn name_of(program: &Program, file: usize, at: usize) -> String {
    let module = program.module(file).map_or("", |module| module.name.as_str());
    let [a, b, c, d, ..] = hash(format!("{module}#{at}").as_bytes());
    format!("{:08x}", u32::from_be_bytes([a, b, c, d]))
}

/// The texts of a call of `defineMessages`; none when a part of them is known only when the program runs.
fn known(reader: Reader<'_, '_>, file: usize, call: &CallExpr) -> Option<(Texts, Vec<(String, Texts)>)> {
    let (_, translations) = reader.value(file, &call.args.get(1)?.expr);
    let Expr::Object(translations) = translations else { return None };
    if properties(translations).any(|(locale, tree)| locale.is_none() || tree.is_none()) {
        return None;
    }
    let texts = |tree: Tree| -> Option<Texts> {
        let texts = tree.texts.into_iter().map(|(path, text)| (path, text.message));
        (!tree.is_open).then(|| texts.collect())
    };
    let (base, translations) = reader.trees(file, call)?;
    let translations = translations.into_iter().map(|(locale, _, tree)| Some((locale, texts(tree)?)));
    Some((texts(base)?, translations.collect::<Option<_>>()?))
}

struct Finder<'p, 'v> {
    reader: Reader<'p, 'v>,
    /// The messages of each variable, by their index.
    variables: &'v HashMap<Variable, usize>,
    file: usize,
    /// The places of the file whose use is known.
    seen: HashSet<Span>,
    uses: Vec<Use>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Call(call) => self.call(call),
            Expr::Ident(_) | Expr::Member(_) => self.mention(expr),
            Expr::Object(object) => {
                for property in &object.props {
                    if let PropOrSpread::Prop(property) = property
                        && let Prop::Shorthand(name) = &**property
                    {
                        self.mention(&Expr::Ident(name.clone()));
                    }
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    /// The variable that `expr` names.
    fn variable(&self, expr: &Expr) -> Option<Variable> {
        let symbol = self.reader.named(self.file, plain(expr))?;
        let info = &self.reader.program.symbols[symbol];
        Some((info.file, info.decl))
    }

    fn messages(&self, expr: &Expr) -> Option<usize> {
        self.variables.get(&self.variable(expr)?).copied()
    }

    /// The call of `useT` that a variable that never changes has the value of, with its file.
    fn translator(&self, variable: Variable) -> Option<(usize, &CallExpr)> {
        let value = self.reader.values.get(&variable).filter(|value| value.is_constant)?;
        let Expr::Call(call) = plain(value.expr) else { return None };
        self.reader.calls_function(value.file, call, USE).then_some((value.file, call))
    }

    /// The messages that a call of `useT` of `file` gets.
    fn given(&self, file: usize, call: &CallExpr) -> Option<usize> {
        let symbol = self.reader.named(file, plain(&call.args.first()?.expr))?;
        let info = &self.reader.program.symbols[symbol];
        self.variables.get(&(info.file, info.decl)).copied()
    }

    fn add(&mut self, span: Span, of: Option<usize>, key: Option<String>, is_everywhere: bool) {
        self.uses.push(Use { file: self.file, span, of, key, is_everywhere });
    }

    /// The text that a call asks for, when the program says it.
    fn key(&self, call: &CallExpr) -> Option<String> {
        let first = call.args.first().filter(|first| first.spread.is_none())?;
        known_text(self.reader.program, self.file, &first.expr)
    }

    fn call(&mut self, call: &CallExpr) {
        if self.reader.calls_function(self.file, call, USE) {
            return self.use_of_page(call);
        }
        let Callee::Expr(callee) = &call.callee else { return };
        let callee = plain(callee);
        if let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = callee
            && [TRANSLATE, HAS].contains(&&*name.sym)
            && let Some(of) = self.messages(obj)
        {
            self.seen.insert(plain(obj).span());
            return self.add(call.span, Some(of), self.key(call), true);
        }
        if let Expr::Call(inner) = callee
            && self.reader.calls_function(self.file, inner, USE)
        {
            self.seen.insert(inner.span);
            return self.add(call.span, self.given(self.file, inner), self.key(call), false);
        }
        let translator = self.variable(callee).and_then(|variable| self.translator(variable));
        if let Some(of) = translator.map(|(file, made)| self.given(file, made)) {
            self.seen.insert(callee.span());
            self.add(call.span, of, self.key(call), false);
        }
    }

    /// A call of `useT`. The calls of what it gives say which texts they want, unless it goes where nobody sees them.
    fn use_of_page(&mut self, call: &CallExpr) {
        let of = self.given(self.file, call);
        if of.is_some()
            && let Some(messages) = call.args.first()
        {
            self.seen.insert(plain(&messages.expr).span());
        }
        let is_kept = |value: &super::trees::Value<'_>| {
            value.is_constant && value.file == self.file && plain(value.expr).span() == call.span
        };
        let is_followed = self.seen.contains(&call.span) || self.reader.values.values().any(is_kept);
        self.add(call.span, of.filter(|_| !is_followed), None, false);
    }

    /// Messages, or what gives their texts, that go where nobody sees which texts are asked for.
    fn mention(&mut self, expr: &Expr) {
        let Some(symbol) = self.reader.named(self.file, expr) else { return };
        if let Expr::Member(member) = expr {
            self.seen.insert(member.obj.span());
        }
        if self.seen.contains(&expr.span()) {
            return;
        }
        let info = &self.reader.program.symbols[symbol];
        let variable = (info.file, info.decl);
        if let Some(module) = info.namespace {
            let all: Vec<usize> =
                self.variables.iter().filter(|((file, _), _)| *file == module).map(|(_, of)| *of).collect();
            for of in all {
                self.add(expr.span(), Some(of), None, true);
            }
        } else if let Some(of) = self.variables.get(&variable) {
            self.add(expr.span(), Some(*of), None, true);
        } else if let Some(of) = self.translator(variable).map(|(file, call)| self.given(file, call)) {
            self.add(expr.span(), of, None, false);
        }
    }
}

/// The texts of some messages that an island asks for.
#[derive(Default)]
struct Asked<'e> {
    /// Those in the language of the page, and those in any one.
    keys: [BTreeSet<&'e str>; 2],
    is_all: [bool; 2],
}

impl Asked<'_> {
    fn has(&self, key: &str, is_everywhere: bool) -> bool {
        let at = usize::from(is_everywhere);
        self.is_all[at] || self.keys[at].contains(key)
    }
}

impl Extracted {
    /// The files with the texts that the declarations `reached` use, first the one of the base locale; none when they
    /// use neither messages nor the language of the page.
    pub(crate) fn files(&self, reached: &[(usize, Span)]) -> Option<Vec<TextFile>> {
        let is_reached = |one: &&Use| {
            reached.iter().any(|(file, span)| *file == one.file && span.lo <= one.span.lo && one.span.hi <= span.hi)
        };
        let uses: Vec<&Use> = self.uses.iter().filter(is_reached).collect();
        if uses.is_empty() {
            return None;
        }
        let mut asked: BTreeMap<usize, Asked<'_>> = BTreeMap::new();
        for one in uses {
            let Some(of) = one.of else { continue };
            let (asked, at) = (asked.entry(of).or_default(), usize::from(one.is_everywhere));
            match &one.key {
                Some(key) => {
                    asked.keys[at].insert(key);
                }
                None => asked.is_all[at] = true,
            }
        }
        let of = |at: &usize| self.definitions[*at].translations.iter().map(|(locale, _)| locale.as_str());
        let locales: BTreeSet<&str> = asked.keys().flat_map(of).collect();
        let files = [BASE].into_iter().chain(locales).map(|locale| {
            let said = asked.iter().map(|(at, asked)| {
                let definition = &self.definitions[*at];
                (definition.id.clone(), definition.said(asked, locale))
            });
            let said = said.filter(|(_, languages)| !languages.is_empty()).collect();
            TextFile { locale: locale.to_owned(), said }
        });
        Some(files.collect())
    }
}

impl Definition {
    /// The texts that are asked for on a page in `locale`, by their language.
    fn said(&self, asked: &Asked<'_>, locale: &str) -> BTreeMap<String, Texts> {
        let mut out: BTreeMap<String, Texts> = BTreeMap::new();
        let nearest = nearest(locale, &self.translations);
        let mut add = |locale: &str, key: &str, text: &str| {
            out.entry(locale.to_owned()).or_default().insert(key.to_owned(), text.to_owned());
        };
        let translated = self.translations.iter().flat_map(|(_, texts)| texts.keys());
        let keys: BTreeSet<&String> = self.base.keys().chain(translated).collect();
        for key in keys.iter().filter(|key| asked.has(key, false)) {
            match nearest.and_then(|(locale, texts)| Some((locale, texts.get(*key)?))) {
                Some((locale, text)) => add(locale, key, text),
                None => self.base.get(*key).into_iter().for_each(|text| add(BASE, key, text)),
            }
        }
        let base = (BASE.to_owned(), self.base.clone());
        for (locale, texts) in self.translations.iter().chain([&base]) {
            for (key, text) in texts.iter().filter(|(key, _)| asked.has(key, true)) {
                add(locale, key, text);
            }
        }
        // A language that lacks the text is still the nearest one to its page.
        if asked.is_all[1] || !asked.keys[1].is_empty() {
            self.translations.iter().for_each(|(locale, _)| _ = out.entry(locale.clone()).or_default());
        }
        out
    }
}

/// The translation that RFC 4647 lookup finds for `locale`, as `lookup` of `std/i18n/negotiate.ts` does.
fn nearest<'t>(locale: &str, translations: &'t [(String, Texts)]) -> Option<&'t (String, Texts)> {
    let mut range = locale;
    loop {
        if let Some(found) = translations.iter().find(|(one, _)| one.eq_ignore_ascii_case(range)) {
            return Some(found);
        }
        range = &range[..range.rfind('-')?];
        if range.rfind('-').is_some_and(|at| range.len() - at == 2) {
            range = &range[..range.len() - 2];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_without_texts_has_those_of_the_nearest_one() {
        let translations = ["es", "zh-Hant", "en-GB"].map(|locale| (locale.to_owned(), Texts::new()));
        let found = |locale| nearest(locale, &translations).map(|(locale, _)| locale.as_str());
        assert_eq!(["es", "es-MX", "ES-mx"].map(found), [Some("es"); 3]);
        assert_eq!(found("zh-Hant-x-any"), Some("zh-Hant"));
        assert_eq!(["", "en", "fr-CA"].map(found), [None; 3]);
    }
}
