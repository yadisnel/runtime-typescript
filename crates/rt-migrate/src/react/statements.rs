//! The statements of the old framework that change as a whole: those that end a function with an answer, and the variables with the
//! query, the body and the cookies.

use rtc_swc::ast::{Decl, Expr, ObjectPat, ObjectPatProp, Pat, PropName, ReturnStmt, Stmt, VarDecl, VarDeclKind};
use rtc_syntax::walk::walk_stmt;

use super::server::{Code, HTTP, Kind, WHOLE};
use super::values::{COOKIES, NOT_FOUND, PERMANENT, REDIRECT, arguments, awaited, peeled};
use crate::edits::range;

impl Code<'_> {
    /// Converts a statement.
    pub fn statement(&mut self, stmt: &Stmt) {
        if self.is_known(stmt) || self.names_router(stmt) {
            return self.edits.remove(self.text, range(stmt));
        }
        let ended = match stmt {
            Stmt::Expr(own) => self.ending(&own.expr),
            Stmt::Return(ReturnStmt { arg: Some(value), .. }) => {
                self.ending(value).or_else(|| self.posted(value)).or_else(|| self.data_of(value))
            }
            Stmt::Throw(own) => self.thrown(&own.arg),
            Stmt::Decl(Decl::Var(var)) => self.search(var).or_else(|| self.variables(var)),
            _ => None,
        };
        match ended {
            Some(text) => self.edits.replace(range(stmt), text),
            None => walk_stmt(self, stmt),
        }
    }

    /// The statement for a call of `notFound` or of `redirect`, which throw in Next.js.
    fn ending(&mut self, expr: &Expr) -> Option<String> {
        let (name, call) = self.called(peeled(expr))?;
        let given = arguments(call)?;
        match (name.as_str(), given.as_slice()) {
            (NOT_FOUND, []) => {
                self.import(HTTP, "HttpError");
                Some("throw new HttpError(404, \"Not Found\");".to_owned())
            }
            (REDIRECT | PERMANENT, [to, ..]) if self.answers() => {
                let status = if name == REDIRECT { "307" } else { "308" };
                Some(format!("return {};", self.redirected(to, status)))
            }
            _ => None,
        }
    }

    /// Whether a `return` here gives the answer of the request.
    pub fn answers(&self) -> bool {
        self.depth == 0 && matches!(self.kind, Kind::Route | Kind::Step | Kind::Loader | Kind::Answer | Kind::Posted)
    }

    /// The declaration of a variable with something of the request; nothing when only its parts may change.
    fn variables(&mut self, var: &VarDecl) -> Option<String> {
        let [declarator] = var.decls.as_slice() else { return None };
        let value = declarator.init.as_deref()?;
        let word = if var.kind == VarDeclKind::Const { "const" } else { "let" };
        let annotation = match &declarator.name {
            Pat::Object(object) if self.is_prop(awaited(value), "searchParams") || self.has_query(value) => {
                return self.queries(object, word);
            }
            Pat::Object(object) => object.type_ann.as_deref(),
            Pat::Ident(name) => {
                if self.called(awaited(value)).is_some_and(|(own, _)| own == COOKIES) {
                    self.stores.insert(name.sym.to_string());
                }
                name.type_ann.as_deref()
            }
            _ => None,
        };
        let annotation = annotation?;
        let body = self.body_as(value, &annotation.type_ann)?;
        let name = self.text.get(range(&declarator.name).start..range(annotation).start)?;
        Some(format!("{word} {} = {body};", name.trim_end_matches([':', ' '])))
    }

    /// A variable for each field of the query that the pattern `object` names.
    fn queries(&mut self, object: &ObjectPat, word: &str) -> Option<String> {
        let mut out = Vec::new();
        for prop in &object.props {
            let (field, name, default) = match prop {
                ObjectPatProp::Assign(own) => (own.key.sym.to_string(), own.key.sym.to_string(), own.value.as_deref()),
                ObjectPatProp::KeyValue(own) => match (&own.key, own.value.as_ref()) {
                    (PropName::Ident(key), Pat::Ident(name)) => (key.sym.to_string(), name.sym.to_string(), None),
                    _ => return self.odd_query(),
                },
                ObjectPatProp::Rest(_) => return self.odd_query(),
            };
            if let Some(own) = self.asked(&field) {
                out.push(format!("{word} {name} = {own};"));
                continue;
            }
            let default = default.map_or_else(|| "undefined".to_owned(), |default| self.rendered(default));
            out.push(format!("{word} {name} = {} ?? {default};", self.query(&field)));
        }
        let before = self.text.get(..range(object).start)?;
        let line = before.rfind('\n').map_or(0, |end| end + 1);
        let indent: String = before[line..].chars().take_while(|c| c.is_whitespace()).collect();
        Some(out.join(&format!("\n{indent}")))
    }

    fn odd_query(&mut self) -> Option<String> {
        self.stop(WHOLE);
        None
    }
}
