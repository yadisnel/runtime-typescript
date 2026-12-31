//! The trees of texts that the calls of `defineMessages` get, as the program writes them.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{
    CallExpr, Callee, Decl, Expr, MemberExpr, MemberProp, Module, ObjectLit, Pat, Prop, PropName, PropOrSpread,
    VarDeclKind, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_decl, walk_module};
use rtc_types::ir::{Program, SymbolId};

use crate::text_names::{Misfit, Names};

/// The folder of the module: the name that a program imports is an export of `mod.ts`.
const MODULE: &str = "rt:i18n/";
pub(super) const DEFINE: &str = "defineMessages";
pub(super) const TRANSLATE: &str = "t";
pub(super) const USE: &str = "useT";

/// The value of a variable of the project.
#[derive(Clone, Copy)]
pub(super) struct Value<'a> {
    pub file: usize,
    pub expr: &'a Expr,
    /// Whether the variable never has another one.
    pub is_constant: bool,
}

/// The values of the variables of the project, by the place of their name.
pub(super) type Values<'a> = HashMap<(usize, Span), Value<'a>>;

struct Collector<'a> {
    file: usize,
    found: Values<'a>,
}

impl<'a> Visit<'a> for Collector<'a> {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(list) = decl {
            for VarDeclarator { name, init, .. } in &list.decls {
                if let (Pat::Ident(name), Some(init)) = (name, init) {
                    let value = Value { file: self.file, expr: init, is_constant: list.kind == VarDeclKind::Const };
                    self.found.insert((self.file, name.id.span), value);
                }
            }
        }
        walk_decl(self, decl);
    }
}

/// The modules of `program` that are not of the library, each with its file.
pub(super) fn own(program: &Program) -> impl Iterator<Item = (usize, &Module)> {
    program.modules.iter().filter(|module| !module.name.starts_with("rt:")).map(|module| (module.file, &module.ast))
}

pub(super) fn values(program: &Program) -> Values<'_> {
    let mut collector = Collector { file: 0, found: HashMap::new() };
    for (file, module) in own(program) {
        collector.file = file;
        walk_module(&mut collector, module);
    }
    collector.found
}

/// A text of a tree of messages, with its place.
pub(super) struct Text {
    pub file: usize,
    pub span: Span,
    pub message: String,
}

/// The texts of a tree by their path.
#[derive(Default)]
pub(super) struct Tree {
    pub texts: BTreeMap<String, Text>,
    /// Whether it has a part that is known only when the program runs.
    pub is_open: bool,
}

/// The tree of the base locale, and that of each translation with its locale and its place.
pub(super) type Trees = (Tree, Vec<(String, Misfit, Tree)>);

/// Reads what the program writes of its messages.
#[derive(Clone, Copy)]
pub(super) struct Reader<'p, 'v> {
    pub program: &'p Program,
    pub values: &'v Values<'p>,
}

impl<'p> Reader<'p, '_> {
    /// The symbol that `expr`, of `file`, names.
    pub(super) fn named(&self, file: usize, expr: &Expr) -> Option<SymbolId> {
        (Names { program: self.program, file }).named(expr)
    }

    /// Whether `call`, of `file`, is one of the function `name` of the module.
    pub(super) fn calls_function(&self, file: usize, call: &CallExpr, name: &str) -> bool {
        let Callee::Expr(callee) = &call.callee else { return false };
        let Some(symbol) = self.named(file, callee) else { return false };
        let info = &self.program.symbols[symbol];
        info.name == name && self.program.module(info.file).is_some_and(|module| module.name.starts_with(MODULE))
    }

    /// The value of `expr`, of `file`: the one of the variable that it names, or itself.
    pub(super) fn value<'e>(&self, file: usize, expr: &'e Expr) -> (usize, &'e Expr)
    where
        'p: 'e,
    {
        let expr = plain(expr);
        let info = self.named(file, expr).map(|symbol| &self.program.symbols[symbol]);
        match info.and_then(|info| self.values.get(&(info.file, info.decl))) {
            Some(value) if value.is_constant => (value.file, plain(value.expr)),
            _ => (file, expr),
        }
    }

    fn tree(&self, file: usize, expr: &Expr) -> Tree {
        let mut tree = Tree::default();
        self.add(&mut tree, "", (file, expr));
        tree
    }

    fn add(&self, tree: &mut Tree, path: &str, (file, expr): (usize, &Expr)) {
        if let Some(text) = known_text(self.program, file, expr) {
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
            _ => match known_text(self.program, file, value) {
                Some(text) => {
                    tree.texts.insert(path.to_owned(), Text { file, span: value.span(), message: text });
                }
                None => tree.is_open = true,
            },
        }
    }

    /// The trees of the base locale and of each translation of a call of `defineMessages`, those with their locale and
    /// the place of the tree.
    pub(super) fn trees(&self, file: usize, call: &CallExpr) -> Option<Trees> {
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

    /// The call of `defineMessages` that `expr`, of `file`, is the value of.
    pub(super) fn messages<'e>(&self, file: usize, expr: &'e Expr) -> Option<(usize, &'e CallExpr)>
    where
        'p: 'e,
    {
        let (file, value) = self.value(file, expr);
        let Expr::Call(call) = value else { return None };
        self.calls_function(file, call, DEFINE).then_some((file, call))
    }

    /// The messages that a call of `callee` gives a text of: `messages.t`, or what `useT(messages)` gave.
    pub(super) fn translated<'e>(&self, file: usize, callee: &'e Expr) -> Option<(usize, &'e CallExpr)>
    where
        'p: 'e,
    {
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
}

/// `expr` without the parentheses and the types around it.
pub(super) fn plain(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => plain(&inner.expr),
        Expr::TsAs(inner) => plain(&inner.expr),
        Expr::TsConstAssertion(inner) => plain(&inner.expr),
        Expr::TsSatisfies(inner) => plain(&inner.expr),
        _ => expr,
    }
}

/// The names and the values of an object literal; none for what is not known.
pub(super) fn properties(object: &ObjectLit) -> impl Iterator<Item = (Option<String>, Option<Cow<'_, Expr>>)> {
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
