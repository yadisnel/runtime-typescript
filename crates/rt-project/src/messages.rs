//! The messages of `rt:i18n` (049 FR-002): `i18n::syntax` for a text that is no message, `i18n::missing-key` for a text that
//! a translation lacks, and `i18n::placeholder` for a placeholder that the base locale or a call does not have.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use rt_std_text::message::{Placeholder, Takes, placeholders};
use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{
    CallExpr, Callee, Expr, MemberExpr, MemberProp, ObjectLit, Pat, Prop, PropName, PropOrSpread, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::text_names::{Field, Misfit, Names, field, is_no_number};

/// The folder of the module: the name that a program imports is an export of `mod.ts`.
const MODULE: &str = "rt:i18n/";
const DEFINE: &str = "defineMessages";
const TRANSLATE: &str = "t";
const USE: &str = "useT";

/// What the messages of the project have wrong, in the order of the program.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let own = || program.modules.iter().filter(|module| !module.name.starts_with("rt:"));
    let mut values = Values { file: 0, found: HashMap::new() };
    for module in own() {
        values.file = module.file;
        walk_module(&mut values, &module.ast);
    }
    let mut finder =
        Finder { names: Names { program, file: 0 }, values: &values.found, out: Vec::new(), calls: Vec::new() };
    for module in own() {
        finder.names.file = module.file;
        walk_module(&mut finder, &module.ast);
    }
    let Finder { mut out, calls, .. } = finder;
    for call in calls {
        out.extend(call.problems(checked));
    }
    out
}

/// The values of the variables of the project, by the place of their name.
struct Values<'a> {
    file: usize,
    found: HashMap<(usize, Span), (usize, &'a Expr)>,
}

impl<'a> Visit<'a> for Values<'a> {
    fn decl(&mut self, decl: &'a rtc_swc::ast::Decl) {
        if let rtc_swc::ast::Decl::Var(list) = decl {
            for VarDeclarator { name, init, .. } in &list.decls {
                if let (Pat::Ident(name), Some(init)) = (name, init) {
                    self.found.insert((self.file, name.id.span), (self.file, init));
                }
            }
        }
        walk_decl(self, decl);
    }
}

/// A text of a tree of messages, with its place.
struct Text {
    file: usize,
    span: Span,
    message: String,
}

/// The texts of a tree by their path.
#[derive(Default)]
struct Tree {
    texts: BTreeMap<String, Text>,
    /// Whether it has a part that is known only when the program runs.
    is_open: bool,
}

/// The tree of the base locale, and that of each translation with its locale and its place.
type Trees = (Tree, Vec<(String, Misfit, Tree)>);

/// A call that gives the text of a key that is known.
struct Translation {
    place: Misfit,
    wanted: BTreeSet<Placeholder>,
    /// The type of the variables, when the call gives them.
    given: Option<TypeId>,
}

impl Translation {
    fn problems(&self, checked: &mut Checked) -> Vec<Misfit> {
        let types = &mut checked.program.types;
        let mut out = Vec::new();
        for Placeholder { name, takes } in &self.wanted {
            let message = match field(types, self.given, name) {
                Field::Missing => {
                    Some(format!("the message has the placeholder `{name}`, and the call does not give it"))
                }
                Field::Of(ty) if *takes == Takes::Number => {
                    let is_other = types.members(ty).into_iter().all(|member| is_no_number(types, member));
                    is_other.then(|| {
                        format!("`{name}` is a number in the message, and here it is of type `{}`", types.display(ty))
                    })
                }
                Field::Unknown | Field::Of(_) => None,
            };
            out.extend(message.map(|message| Misfit { message, ..self.place.clone() }));
        }
        out
    }
}

struct Finder<'p, 'v> {
    names: Names<'p>,
    values: &'v HashMap<(usize, Span), (usize, &'p Expr)>,
    out: Vec<Misfit>,
    calls: Vec<Translation>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            if self.calls_function(self.names.file, call, DEFINE) {
                self.definition(call);
            } else if let Some(translation) = self.translation(call) {
                self.calls.push(translation);
            }
        }
        walk_expr(self, expr);
    }
}

impl<'p> Finder<'p, '_> {
    /// Whether `call`, of `file`, is one of the function `name` of the module.
    fn calls_function(&self, file: usize, call: &CallExpr, name: &str) -> bool {
        let program = self.names.program;
        let Callee::Expr(callee) = &call.callee else { return false };
        let Some(symbol) = (Names { program, file }).named(callee) else { return false };
        let info = &program.symbols[symbol];
        info.name == name && program.module(info.file).is_some_and(|module| module.name.starts_with(MODULE))
    }

    /// The value of `expr`, of `file`: the one of the variable that it names, or itself.
    fn value<'e>(&self, file: usize, expr: &'e Expr) -> (usize, &'e Expr)
    where
        'p: 'e,
    {
        let expr = plain(expr);
        let symbol = (Names { program: self.names.program, file }).named(expr);
        let info = symbol.map(|symbol: SymbolId| &self.names.program.symbols[symbol]);
        match info.and_then(|info| self.values.get(&(info.file, info.decl))) {
            Some((file, value)) => (*file, plain(value)),
            None => (file, expr),
        }
    }

    fn tree(&self, file: usize, expr: &Expr) -> Tree {
        let mut tree = Tree::default();
        self.add(&mut tree, "", (file, expr));
        tree
    }

    fn add(&self, tree: &mut Tree, path: &str, (file, expr): (usize, &Expr)) {
        if let Some(text) = known_text(self.names.program, file, expr) {
            tree.texts.insert(path.to_owned(), Text { file, span: expr.span(), message: text });
            return;
        }
        let (file, value) = self.value(file, expr);
        match value {
            Expr::Object(object) => {
                for (name, value) in properties(object) {
                    match (name, value) {
                        (Some(name), Some(value)) => {
                            let path = if path.is_empty() { name } else { format!("{path}.{name}") };
                            self.add(tree, &path, (file, &value));
                        }
                        _ => tree.is_open = true,
                    }
                }
            }
            _ => match known_text(self.names.program, file, value) {
                Some(text) => {
                    tree.texts.insert(path.to_owned(), Text { file, span: value.span(), message: text });
                }
                None => tree.is_open = true,
            },
        }
    }

    /// The trees of the base locale and of each translation of a call of `defineMessages`, those with their locale and the
    /// place of the tree.
    fn trees(&self, file: usize, call: &CallExpr) -> Option<Trees> {
        let [base, translations] = call.args.as_slice() else { return None };
        let base = self.tree(file, &base.expr);
        let mut found = Vec::new();
        let (file, value) = self.value(file, &translations.expr);
        if let Expr::Object(object) = value {
            for (locale, tree) in properties(object) {
                let (Some(locale), Some(tree)) = (locale, tree) else { continue };
                let place = Misfit::at(Code::I18nMissingKey, file, tree.span());
                found.push((locale, place, self.tree(file, &tree)));
            }
        }
        Some((base, found))
    }

    fn definition(&mut self, call: &CallExpr) {
        let Some((base, translations)) = self.trees(self.names.file, call) else { return };
        let wanted = self.read(&base);
        for (locale, place, tree) in &translations {
            let found = self.read(tree);
            for (path, placeholders) in &found {
                let known = wanted.get(path);
                let names: BTreeSet<&str> = known.into_iter().flatten().map(|one| one.name.as_str()).collect();
                let more = placeholders.iter().find(|one| known.is_some() && !names.contains(one.name.as_str()));
                if let Some(more) = more {
                    let text = &tree.texts[path];
                    let message = format!("the message `{path}` of the base locale has no placeholder `{}`", more.name);
                    let at = Misfit::at(Code::I18nPlaceholder, text.file, text.span);
                    self.out.push(Misfit { message, ..at });
                }
            }
            for path in base.texts.keys().filter(|path| !tree.is_open && !tree.texts.contains_key(*path)) {
                let message = format!("the locale `{locale}` has no message `{path}`");
                self.out.push(Misfit { message, ..place.clone() });
            }
        }
    }

    /// The placeholders of each text of `tree` that is a message, and an error for the others.
    fn read(&mut self, tree: &Tree) -> BTreeMap<String, Vec<Placeholder>> {
        let mut found = BTreeMap::new();
        for (path, Text { file, span, message: text }) in &tree.texts {
            match placeholders(text) {
                Ok(all) => {
                    found.insert(path.clone(), all);
                }
                Err(error) => {
                    let at = Misfit::at(Code::I18nSyntax, *file, *span);
                    self.out.push(Misfit { message: error.0, ..at });
                }
            }
        }
        found
    }

    /// The call of `defineMessages` that `expr`, of `file`, is the value of.
    fn messages<'e>(&self, file: usize, expr: &'e Expr) -> Option<(usize, &'e CallExpr)>
    where
        'p: 'e,
    {
        let (file, value) = self.value(file, expr);
        let Expr::Call(call) = value else { return None };
        self.calls_function(file, call, DEFINE).then_some((file, call))
    }

    /// The messages that a call of `callee` gives a text of: `messages.t`, or what `useT(messages)` gave.
    fn translated<'e>(&self, callee: &'e Expr) -> Option<(usize, &'e CallExpr)>
    where
        'p: 'e,
    {
        let file = self.names.file;
        if let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = plain(callee)
            && *name.sym == *TRANSLATE
        {
            return self.messages(file, obj);
        }
        let (file, value) = self.value(file, callee);
        let Expr::Call(call) = value else { return None };
        if !self.calls_function(file, call, USE) {
            return None;
        }
        self.messages(file, &call.args.first()?.expr)
    }

    /// A call that gives a text, whose messages and key are known.
    fn translation(&self, call: &CallExpr) -> Option<Translation> {
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        let (of, messages) = self.translated(callee)?;
        let key = known_text(program, file, &call.args.first()?.expr)?;
        let (base, translations) = self.trees(of, messages)?;
        let trees = translations.iter().map(|(_, _, tree)| tree).chain([&base]);
        let texts = trees.filter_map(|tree| tree.texts.get(&key));
        let wanted = texts.filter_map(|text| placeholders(&text.message).ok()).flatten().collect();
        let given = call.args.get(1);
        let ty = match given {
            Some(given) => Some(program.type_of(file, &given.expr)?),
            None => None,
        };
        let place = given.map_or(call.span, |given| given.expr.span());
        Some(Translation { place: Misfit::at(Code::I18nPlaceholder, file, place), wanted, given: ty })
    }
}

/// `expr` without the parentheses and the types around it.
fn plain(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => plain(&inner.expr),
        Expr::TsAs(inner) => plain(&inner.expr),
        Expr::TsConstAssertion(inner) => plain(&inner.expr),
        Expr::TsSatisfies(inner) => plain(&inner.expr),
        _ => expr,
    }
}

/// The names and the values of an object literal; none for what is not known.
fn properties(object: &ObjectLit) -> impl Iterator<Item = (Option<String>, Option<Cow<'_, Expr>>)> {
    object.props.iter().map(|property| match property {
        PropOrSpread::Prop(property) => match &**property {
            Prop::KeyValue(pair) => {
                let name = match &pair.key {
                    PropName::Ident(name) => Some(name.sym.to_string()),
                    PropName::Str(name) => name.value.as_str().map(str::to_owned),
                    _ => None,
                };
                (name, Some(Cow::Borrowed(&*pair.value)))
            }
            Prop::Shorthand(name) => (Some(name.sym.to_string()), Some(Cow::Owned(Expr::Ident(name.clone())))),
            _ => (None, None),
        },
        PropOrSpread::Spread(_) => (None, None),
    })
}
