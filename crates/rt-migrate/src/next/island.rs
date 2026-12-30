//! A component of React that runs in the browser as an island of rt, whose function runs once: its state is a signal, and
//! what reads the state is a function.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{ArrayPat, CallExpr, Expr, JSXElement, ModuleItem, Pat, Stmt, VarDecl, VarDeclarator};
use rtc_syntax::walk::{Visit, walk_expr, walk_pat, walk_stmt};

use super::server::{Code, Func, Left, UI, WHOLE};
use super::values::{OTHER, arguments, peeled};
use crate::edits::{range, text_of};
use crate::source::names;

const EARLY: Left = "it returns earlier for some value of its state, and a component of rt runs once";
const REPEATED: Left = "something else in it has the name of a part of its state";
pub const ROUTER: Left = "of the router of the browser, rt has `navigate` only";

/// How many times the patterns of a function declare each name.
#[derive(Default)]
struct Declared(HashMap<String, usize>);

impl<'a> Visit<'a> for Declared {
    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Ident(name) = pat {
            *self.0.entry(name.sym.to_string()).or_default() += 1;
        }
        walk_pat(self, pat);
    }
}

/// Whether some statement returns from the function that it is in.
#[derive(Default)]
struct Returns(bool);

impl<'a> Visit<'a> for Returns {
    fn stmt(&mut self, stmt: &'a Stmt) {
        self.0 |= matches!(stmt, Stmt::Return(_));
        walk_stmt(self, stmt);
    }

    /// The functions inside return from themselves.
    fn expr(&mut self, _: &'a Expr) {}
}

/// Whether an expression has an element.
#[derive(Default)]
struct Elements(bool);

impl<'a> Visit<'a> for Elements {
    fn expr(&mut self, expr: &'a Expr) {
        self.0 |= matches!(expr, Expr::JSXFragment(_));
        walk_expr(self, expr);
    }

    fn jsx(&mut self, _: &'a JSXElement) {
        self.0 = true;
    }
}

/// The names that the code of a part declares.
pub fn declared_names(item: &ModuleItem) -> HashSet<String> {
    let mut declared = Declared::default();
    declared.item(item);
    declared.0.into_keys().collect()
}

/// Whether a function gives elements, as a component does.
pub fn is_component(func: &Func<'_>) -> bool {
    let mut found = Elements::default();
    func.body.iter().for_each(|stmt| found.stmt(stmt));
    func.value.iter().for_each(|value| found.expr(value));
    found.0
}

impl Code<'_> {
    /// Converts the body of a component.
    pub fn component(&mut self, func: &Func<'_>) {
        for (at, stmt) in func.body.iter().enumerate() {
            let is_last = at + 1 == func.body.len();
            if !is_last && self.is_early(stmt) {
                self.stop(EARLY);
            }
            if !self.hook(stmt) {
                self.stmt(stmt);
            }
        }
        func.value.iter().for_each(|value| self.expr(value));
        self.signature(func, None);
        let mut declared = Declared::default();
        func.params.iter().for_each(|param| declared.pat(param));
        func.body.iter().for_each(|stmt| declared.stmt(stmt));
        if self.state.iter().any(|name| declared.0.get(name).is_some_and(|count| *count > 1)) {
            self.stop(REPEATED);
        }
    }

    fn reads_state(&self, text: &str) -> bool {
        names(text).any(|name| self.state.contains(name))
    }

    /// Whether a statement ends the component for some value of its state.
    fn is_early(&self, stmt: &Stmt) -> bool {
        let mut found = Returns::default();
        found.stmt(stmt);
        found.0 && self.reads_state(text_of(self.text, stmt))
    }

    /// Converts a statement that calls a hook, or a constant that reads the state.
    fn hook(&mut self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Expr(own) => match self.called(peeled(&own.expr)) {
                Some((name, call)) if name == "react.useEffect" || name == "react.useLayoutEffect" => {
                    let text = self.effect(call);
                    self.edits.replace(range(own), text);
                    true
                }
                _ => false,
            },
            Stmt::Decl(rtc_swc::ast::Decl::Var(var)) => self.variable(stmt, var),
            _ => false,
        }
    }

    fn effect(&mut self, call: &CallExpr) -> String {
        let given = arguments(call).unwrap_or_default();
        let own = match given.as_slice() {
            [_, Expr::Array(list)] if list.elems.is_empty() => "onMount",
            [_, Expr::Array(_)] => "effect",
            // Without a list it runs each time that React renders the component, which rt does not do.
            _ => {
                self.stop(OTHER);
                return String::new();
            }
        };
        self.import(UI, own);
        format!("{own}({});", self.rendered(given[0]))
    }

    fn variable(&mut self, stmt: &Stmt, var: &VarDecl) -> bool {
        let [declarator] = var.decls.as_slice() else { return false };
        let Some(value) = declarator.init.as_deref() else { return false };
        let Some((hook, call)) = self.called(peeled(value)) else { return self.derived(declarator, value) };
        match (hook.as_str(), &declarator.name) {
            ("react.useState", Pat::Array(pair)) => self.signal(pair, call),
            ("react.useMemo", Pat::Ident(name)) => {
                let made = self.first(call);
                self.import(UI, "computed");
                self.state.insert(name.sym.to_string());
                self.edits.replace(range(value), format!("computed({made})"));
            }
            ("react.useCallback", Pat::Ident(_)) => {
                let made = self.first(call);
                self.edits.replace(range(value), made);
            }
            ("next/navigation.useRouter", Pat::Ident(name)) => {
                self.routers.insert(name.sym.to_string());
                self.edits.remove(self.text, range(stmt));
            }
            _ => return self.derived(declarator, value),
        }
        true
    }

    fn first(&mut self, call: &CallExpr) -> String {
        let given = arguments(call).unwrap_or_default();
        if let Some(own) = given.first() {
            return self.rendered(own);
        }
        self.stop(WHOLE);
        String::new()
    }

    /// `const [value, setValue] = useState(initial)`.
    fn signal(&mut self, pair: &ArrayPat, call: &CallExpr) {
        let Some(Some(Pat::Ident(name))) = pair.elems.first() else { return self.stop(OTHER) };
        self.import(UI, "signal");
        let ty = call.type_args.as_deref().and_then(|own| own.params.first()).map(|ty| {
            let around = std::mem::take(&mut self.edits);
            self.ts_type(ty);
            let own = std::mem::replace(&mut self.edits, around);
            own.made(self.text, range(ty.as_ref())).unwrap_or_default()
        });
        let given = arguments(call).unwrap_or_default();
        let text = match (ty, given.first()) {
            (Some(ty), None) => format!("signal<{ty} | undefined>(undefined)"),
            (None, None) => "signal(undefined)".to_owned(),
            (ty, Some(initial)) => {
                let ty = ty.map(|ty| format!("<{ty}>")).unwrap_or_default();
                let value = self.rendered(initial);
                // React calls a function to get the first value.
                let value = if matches!(peeled(initial), Expr::Arrow(_)) { format!("({value})()") } else { value };
                format!("signal{ty}({value})")
            }
        };
        self.edits.replace(range(call), text);
        self.state.insert(name.sym.to_string());
    }

    /// A constant whose value reads the state, which is another function of the state.
    fn derived(&mut self, declarator: &VarDeclarator, value: &Expr) -> bool {
        let is_function = matches!(peeled(value), Expr::Arrow(_) | Expr::Fn(_));
        if is_function || !self.reads_state(text_of(self.text, value)) {
            return false;
        }
        let Pat::Ident(name) = &declarator.name else {
            self.stop(WHOLE);
            return true;
        };
        let made = self.rendered(value);
        let made = if matches!(peeled(value), Expr::Object(_)) { format!("({made})") } else { made };
        self.import(UI, "computed");
        self.edits.replace(range(value), format!("computed(() => {made})"));
        self.state.insert(name.sym.to_string());
        true
    }

    /// The call of a method of the router of the browser.
    pub fn navigated(&mut self, name: &str, given: &[&Expr]) -> Option<String> {
        let options = match name {
            "push" => "",
            "replace" => ", { replace: true }",
            _ => {
                self.stop(ROUTER);
                return None;
            }
        };
        let to = self.rendered(given.first()?);
        self.import(UI, "navigate");
        Some(format!("navigate({to}{options})"))
    }

    pub fn is_router(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Ident(name) if self.routers.contains(&*name.sym))
    }
}
