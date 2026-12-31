//! A handler or a middleware of Express as a function of `ctx` that returns a `Response`. It is converted whole or not at
//! all: one that keeps something of `req` or `res` would not compile, and nothing would say why.

use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, CallExpr, Callee, Decl, Expr, ExprOrSpread, ForHead, Function, FunctionBody, Lit,
    MemberExpr, MemberProp, ObjectPatProp, Pat, PropName, ReturnStmt, Stmt, SwitchStmt, TryStmt, TsEntityName, TsType,
    VarDeclOrExpr, VarDeclarator,
};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_function, walk_stmt};

use crate::edits::{Edits, range, text_of};
use crate::react::pages::is_string;
use crate::react::values::validated;
use crate::source::names;

/// Why a function stays as it was.
pub type Left = &'static str;

const WHOLE: Left = "it uses the request or the response in a way that `Ctx` does not have";
const AFTER: Left = "it does something after its answer";
const SILENT: Left = "one of its paths gives no answer";
const NEXT: Left = "it goes on to the next handler";
const BODY: Left = "the body needs a type, as in `req.body as NewUser`";
const VALUE: Left = "the type of what it sends is not written there";
const QUERY: Left = "it takes several fields of the query at once: read each one with its name";
const TAKEN: Left = "it has something called `ctx`";
const PARAMETERS: Left = "its parameters are not those of a handler";

/// What Express does with a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It answers a route.
    Handler,
    /// It runs before the handlers, which `next()` calls.
    Step,
    /// It answers what the others throw.
    Errors,
}

/// What tells the handlers of `pages/api/` of Next.js from those of Express.
#[derive(Clone, Debug, Default)]
pub struct Dialect {
    /// The names of the parameters of the route that its `query` has too.
    pub params: Vec<String>,
    /// The status of a redirect that does not say it, when it is not the one of rt.
    pub status: Option<&'static str>,
}

/// A function to convert.
#[derive(Clone)]
pub struct Source<'a> {
    params: Vec<&'a Pat>,
    body: Body<'a>,
    is_async: bool,
}

#[derive(Clone, Copy)]
enum Body<'a> {
    Block(&'a FunctionBody),
    Value(&'a Expr),
}

impl<'a> Source<'a> {
    /// The function that an expression is.
    pub fn of(expr: &'a Expr) -> Option<Self> {
        match expr {
            Expr::Arrow(arrow) => Some(Self::arrow(arrow)),
            Expr::Fn(function) => Self::declared(&function.function),
            Expr::Paren(inner) => Self::of(&inner.expr),
            _ => None,
        }
    }

    /// The function that an arrow is.
    pub fn arrow(arrow: &'a ArrowExpr) -> Self {
        let body = match arrow.body.as_ref() {
            ArrowFunctionBody::FunctionBody(body) => Body::Block(body),
            ArrowFunctionBody::Expr(value) => Body::Value(value),
        };
        Self { params: arrow.params.iter().collect(), body, is_async: arrow.is_async }
    }

    /// The function of a declaration.
    pub fn declared(function: &'a Function) -> Option<Self> {
        let body = Body::Block(function.body.as_ref()?);
        Some(Self { params: function.params.iter().map(|p| &p.pat).collect(), body, is_async: function.is_async })
    }

    /// The name of what an error handler answers, when its type is `Error` or one that says nothing.
    pub fn error(&self) -> Option<String> {
        let Pat::Ident(name) = self.params.first()? else { return None };
        let is_error = match name.type_ann.as_ref().map(|written| written.type_ann.as_ref()) {
            None | Some(TsType::TsKeywordType(_)) => true,
            Some(TsType::TsTypeRef(named)) => {
                matches!(&named.type_name, TsEntityName::Ident(own) if &*own.sym == "Error")
            }
            Some(_) => false,
        };
        is_error.then(|| name.sym.to_string())
    }

    /// How many parameters it has, which is how Express tells a middleware from what answers the errors.
    pub fn arity(&self) -> usize {
        self.params.len()
    }
}

/// A function converted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handler {
    /// Its body, with the braces.
    pub body: String,
    /// Whether it waits for something, so it returns a promise.
    pub is_async: bool,
    /// The name of what goes on to the next step.
    pub next: Option<String>,
}

/// Converts a function of the file `text`.
///
/// # Errors
///
/// Why it stays as it was.
pub fn convert(text: &str, source: &Source<'_>, kind: Kind, dialect: &Dialect) -> Result<Handler, Left> {
    let name = |param: &&Pat| if let Pat::Ident(name) = param { Some(name.sym.to_string()) } else { None };
    let given = source.params.iter().map(name).collect::<Option<Vec<_>>>().ok_or(PARAMETERS)?;
    let (req, res, next) = match (given.as_slice(), kind) {
        ([req, res], Kind::Handler) => (req.clone(), res.clone(), None),
        ([req, res, next], Kind::Handler | Kind::Step) | ([_, req, res, next], Kind::Errors) => {
            (req.clone(), res.clone(), Some(next.clone()))
        }
        _ => return Err(PARAMETERS),
    };
    let whole = match source.body {
        Body::Block(block) => text_of(text, block),
        Body::Value(value) => text_of(text, value),
    };
    if names(whole).any(|word| word == "ctx") {
        return Err(TAKEN);
    }
    let (edits, waits) = (Edits::default(), source.is_async);
    let mut converter = Converter { text, dialect, req, res, next, kind, waits, depth: 0, edits, left: None };
    let body = converter.body(source.body);
    if let Some(left) = converter.left {
        return Err(left);
    }
    let body = body.ok_or(SILENT)?;
    // A name that no edit has reached, such as the one of `{ req }`.
    let is_there = |name: &String| names(&body).any(|word| word == name);
    if is_there(&converter.req) || is_there(&converter.res) {
        return Err(WHOLE);
    }
    Ok(Handler { body, is_async: converter.waits, next: converter.next })
}

struct Converter<'t> {
    text: &'t str,
    dialect: &'t Dialect,
    req: String,
    res: String,
    next: Option<String>,
    kind: Kind,
    /// Whether the function is `async`.
    waits: bool,
    /// How many functions are around, inside the one that is converted.
    depth: usize,
    edits: Edits,
    left: Option<Left>,
}

/// The arguments of a call, when none of them is spread.
fn arguments(call: &CallExpr) -> Option<Vec<&Expr>> {
    call.args.iter().map(|ExprOrSpread { spread, expr }| spread.is_none().then_some(expr.as_ref())).collect()
}

fn is_name(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Ident(own) if &*own.sym == name)
}

/// The object and the method of `object.method(…)`.
fn method(call: &CallExpr) -> Option<(&Expr, &str)> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = callee.as_ref() else { return None };
    Some((obj, &name.sym))
}

/// The value that a chain of members and calls starts with.
fn root(expr: &Expr) -> &Expr {
    match expr {
        Expr::Member(member) => root(&member.obj),
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => root(callee),
            _ => expr,
        },
        Expr::Paren(inner) => root(&inner.expr),
        _ => expr,
    }
}

impl Converter<'_> {
    fn stop(&mut self, why: Left) {
        self.left.get_or_insert(why);
    }

    /// The whole body; nothing when one of its paths gives no answer.
    fn body(&mut self, body: Body<'_>) -> Option<String> {
        match body {
            Body::Block(block) => {
                let ends = self.stmts(&block.stmts, true);
                ends.then(|| self.edits.made(self.text, range(block))).flatten()
            }
            Body::Value(value) => self.answer(value).map(|answer| format!("{{\n  {answer}\n}}")),
        }
    }

    /// An expression with its changes made.
    fn rendered(&mut self, expr: &Expr) -> String {
        let around = std::mem::take(&mut self.edits);
        self.expr(expr);
        let own = std::mem::replace(&mut self.edits, around);
        own.made(self.text, range(expr)).unwrap_or_else(|| {
            self.stop(WHOLE);
            String::new()
        })
    }

    /// The statement that gives the answer that `expr` sends; nothing when it sends none.
    fn answer(&mut self, expr: &Expr) -> Option<String> {
        let Expr::Call(call) = expr else {
            return if let Expr::Paren(inner) = expr { self.answer(&inner.expr) } else { None };
        };
        if let (Callee::Expr(callee), Some(next)) = (&call.callee, self.next.clone())
            && is_name(callee, &next)
        {
            return Some(self.passed_on(call, &next));
        }
        let (object, name) = method(call)?;
        if !is_name(root(object), &self.res) {
            return None;
        }
        let status = match object {
            Expr::Ident(_) => None,
            Expr::Call(inner) => match (method(inner), arguments(inner).as_deref()) {
                (Some((object, "status")), Some([status])) if is_name(object, &self.res) => Some(self.rendered(status)),
                _ => {
                    self.stop(WHOLE);
                    None
                }
            },
            _ => return None,
        };
        let Some(given) = arguments(call) else {
            self.stop(WHOLE);
            return None;
        };
        self.sent(name, &given, status).map(|value| format!("return {value};"))
    }

    /// A call of `next`.
    fn passed_on(&mut self, call: &CallExpr, next: &str) -> String {
        match arguments(call).as_deref() {
            Some([]) if self.kind == Kind::Step => format!("return {next}();"),
            Some([error]) if !matches!(error, Expr::Lit(_)) => format!("throw {};", self.rendered(error)),
            _ => {
                self.stop(NEXT);
                String::new()
            }
        }
    }

    /// The answer of the method `name` of the response, with a status that the program gives.
    fn sent(&mut self, name: &str, given: &[&Expr], status: Option<String>) -> Option<String> {
        let bare = |status: Option<String>| format!("ctx.status({})", status.unwrap_or_else(|| "200".to_owned()));
        let init = status.as_ref().map(|status| format!(", {{ status: {status} }}")).unwrap_or_default();
        let made = match (name, given) {
            ("json", [value]) => format!("ctx.json({}{init})", self.rendered(value)),
            ("send", [value]) => match value {
                // Express says that a text is HTML.
                Expr::Lit(Lit::Str(_)) | Expr::Tpl(_) => format!("ctx.html({}{init})", self.rendered(value)),
                Expr::Object(_) | Expr::Array(_) => format!("ctx.json({}{init})", self.rendered(value)),
                _ => {
                    self.stop(VALUE);
                    return None;
                }
            },
            ("send" | "end", []) => bare(status),
            ("end", [value @ (Expr::Lit(Lit::Str(_)) | Expr::Tpl(_))]) => {
                format!("ctx.text({}{init})", self.rendered(value))
            }
            ("sendStatus", [code]) => bare(Some(self.rendered(code))),
            ("redirect", [url]) => {
                let status = self.dialect.status.map(|status| format!(", {status}")).unwrap_or_default();
                format!("ctx.redirect({}{status})", self.rendered(url))
            }
            ("redirect", [code, url]) => format!("ctx.redirect({}, {})", self.rendered(url), self.rendered(code)),
            ("status" | "set" | "header" | "setHeader" | "cookie", _) => return None,
            _ => {
                self.stop(WHOLE);
                return None;
            }
        };
        Some(made)
    }

    /// What a statement does with the response before its answer: a header or a cookie.
    fn prepared(&mut self, expr: &Expr) -> Option<String> {
        let Expr::Call(call) = expr else { return None };
        let (object, name) = method(call)?;
        if !is_name(object, &self.res) {
            return None;
        }
        let own = match name {
            "set" | "header" | "setHeader" => "ctx.header",
            "cookie" => "ctx.cookies.set",
            _ => return None,
        };
        let given = arguments(call)?;
        let [name, value] = given.as_slice() else { return None };
        // A header with several values has them in one text.
        let end = if matches!(value, Expr::Array(_)) { ".join(\", \")" } else { "" };
        Some(format!("{own}({}, {}{end});", self.rendered(name), self.rendered(value)))
    }

    /// Converts statements that run in order, and says whether they always end in an answer or an error. `is_tail` says
    /// whether nothing runs after them.
    fn stmts(&mut self, stmts: &[Stmt], is_tail: bool) -> bool {
        for (at, stmt) in stmts.iter().enumerate() {
            let rest = &stmts[at + 1..];
            let left =
                if let Some(Stmt::Return(ReturnStmt { arg: None, .. })) = rest.first() { Some(&rest[0]) } else { None };
            if !self.stmt_ends(stmt, left.is_some() || (is_tail && rest.is_empty())) {
                continue;
            }
            if let Some(left) = left {
                self.edits.remove(self.text, range(left));
            }
            if rest.len() > usize::from(left.is_some()) {
                self.stop(AFTER);
            }
            return true;
        }
        false
    }

    /// As [`Self::stmts`], of one.
    fn stmt_ends(&mut self, stmt: &Stmt, is_tail: bool) -> bool {
        match stmt {
            Stmt::Expr(own) => {
                if let Some(answer) = self.answer(&own.expr) {
                    if !is_tail {
                        self.stop(AFTER);
                    }
                    self.edits.replace(range(own), answer);
                    return true;
                }
                match self.prepared(&own.expr) {
                    Some(made) => self.edits.replace(range(own), made),
                    None => self.expr(&own.expr),
                }
                false
            }
            Stmt::Return(own) => {
                match own.arg.as_deref().and_then(|value| self.answer(value)) {
                    Some(answer) => self.edits.replace(range(own), answer),
                    None => self.stop(SILENT),
                }
                true
            }
            Stmt::Throw(own) => {
                self.expr(&own.arg);
                true
            }
            Stmt::Block(block) => self.stmts(&block.stmts, is_tail),
            Stmt::If(own) => {
                self.expr(&own.test);
                let first = self.stmt_ends(&own.cons, is_tail);
                own.alt.as_ref().is_some_and(|other| self.stmt_ends(other, is_tail)) && first
            }
            Stmt::Try(own) => self.try_ends(own, is_tail),
            Stmt::Switch(own) => self.switch_ends(own, is_tail),
            _ => {
                self.repeated(stmt);
                false
            }
        }
    }

    fn try_ends(&mut self, own: &TryStmt, is_tail: bool) -> bool {
        let is_tail = is_tail && own.finalizer.is_none();
        let first = self.stmts(&own.block.stmts, is_tail);
        let second = own.handler.as_ref().is_none_or(|handler| self.stmts(&handler.body.stmts, is_tail));
        if let Some(last) = &own.finalizer {
            self.stmts(&last.stmts, false);
        }
        first && second
    }

    fn switch_ends(&mut self, own: &SwitchStmt, is_tail: bool) -> bool {
        self.expr(&own.discriminant);
        let (mut has_default, mut ends) = (false, true);
        for (at, case) in own.cases.iter().enumerate() {
            match &case.test {
                Some(test) => self.expr(test),
                None => has_default = true,
            }
            let whole = if let [Stmt::Block(block)] = case.cons.as_slice() { &block.stmts } else { &case.cons };
            let (stmts, last) = match whole.split_last() {
                Some((last @ Stmt::Break(_), stmts)) => (stmts, Some(last)),
                _ => (whole.as_slice(), None),
            };
            let is_own = self.stmts(stmts, is_tail && (last.is_some() || at + 1 == own.cases.len()));
            if let (true, Some(last)) = (is_own, last) {
                self.edits.remove(self.text, range(last));
            }
            ends &= is_own || case.cons.is_empty();
        }
        has_default && ends
    }

    /// A loop, whose body does not end the function each time, or a statement without others.
    fn repeated(&mut self, stmt: &Stmt) {
        let body = match stmt {
            Stmt::For(own) => {
                match &own.init {
                    Some(VarDeclOrExpr::VarDecl(own)) => own.decls.iter().for_each(|one| self.declarator(one)),
                    Some(VarDeclOrExpr::Expr(own)) => self.expr(own),
                    // `using` is of its own type, which Express programs do not have in a loop.
                    Some(VarDeclOrExpr::UsingDecl(_)) => return self.stop(WHOLE),
                    None => {}
                }
                own.test.iter().chain(&own.update).for_each(|own| self.expr(own));
                &own.body
            }
            Stmt::ForOf(own) => {
                if let ForHead::Pat(own) = &own.left {
                    self.pat(own);
                }
                self.expr(&own.right);
                &own.body
            }
            Stmt::While(own) => {
                self.expr(&own.test);
                &own.body
            }
            Stmt::DoWhile(own) => {
                self.expr(&own.test);
                &own.body
            }
            _ => return walk_stmt(self, stmt),
        };
        self.stmt_ends(body, false);
    }

    fn declarator(&mut self, own: &VarDeclarator) {
        let Some(init) = own.init.as_deref() else { return };
        self.pat(&own.name);
        if let Expr::TsAs(cast) = init
            && self.is_body(&cast.expr)
        {
            let read = self.read_body(text_of(self.text, &cast.type_ann));
            return self.edits.replace(range(init), read);
        }
        if let Pat::Object(object) = &own.name
            && self.is_query(init)
        {
            let is_param = |prop: &ObjectPatProp| match prop {
                ObjectPatProp::Assign(own) => own.value.is_none() && self.is_param(&own.key.sym),
                ObjectPatProp::KeyValue(own) => matches!(&own.key, PropName::Ident(key) if self.is_param(&key.sym)),
                ObjectPatProp::Rest(_) => false,
            };
            if !object.props.iter().all(is_param) {
                return self.stop(QUERY);
            }
            return self.edits.replace(range(init), "ctx.params");
        }
        if !self.is_body(init) {
            return self.expr(init);
        }
        let annotation = match &own.name {
            Pat::Ident(name) => name.type_ann.as_ref(),
            Pat::Object(object) => object.type_ann.as_ref(),
            _ => None,
        };
        match annotation {
            Some(annotation) => {
                let read = self.read_body(text_of(self.text, &annotation.type_ann));
                self.edits.replace(range(init), read);
            }
            None => self.stop(BODY),
        }
    }

    fn is_param(&self, name: &str) -> bool {
        self.dialect.params.iter().any(|own| own == name)
    }

    /// Whether `expr` is the whole query, with or without a type written for it.
    fn is_query(&self, expr: &Expr) -> bool {
        match expr {
            Expr::TsAs(cast) => self.is_query(&cast.expr),
            Expr::Paren(inner) => self.is_query(&inner.expr),
            Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) => {
                is_name(obj, &self.req) && &*name.sym == "query"
            }
            _ => false,
        }
    }

    fn is_body(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. })
            if is_name(obj, &self.req) && &*name.sym == "body")
    }

    /// Whether a call is `validate<T>(req.body)`.
    fn is_validated(&self, call: &CallExpr) -> bool {
        validated(call, "validate").is_some_and(|(given, _)| self.is_body(given))
    }

    /// The same of `tryValidate`, whose errors are for the program.
    fn is_tried(&self, call: &CallExpr) -> bool {
        ["tryValidate", "is"].iter().any(|name| validated(call, name).is_some_and(|(given, _)| self.is_body(given)))
    }

    /// The body as the type `ty`.
    fn read_body(&mut self, ty: &str) -> String {
        if self.depth > 0 {
            self.stop(BODY);
        }
        self.waits = true;
        format!("await ctx.body<{ty}>()")
    }

    /// A text of the request that `Ctx` has under another name.
    fn request(&self, member: &MemberExpr) -> Option<String> {
        let key = |prop: &MemberProp| match prop {
            MemberProp::Ident(name) => Some(format!("\"{}\"", name.sym)),
            MemberProp::Computed(own) => match own.expr.as_ref() {
                Expr::Lit(Lit::Str(name)) => Some(text_of(self.text, name).to_owned()),
                _ => None,
            },
            MemberProp::PrivateName(_) => None,
        };
        if is_name(&member.obj, &self.req) {
            let MemberProp::Ident(name) = &member.prop else { return None };
            let own = match &*name.sym {
                "params" => "ctx.params",
                "method" => "ctx.method",
                "url" => "`${ctx.url.pathname}${ctx.url.search}`",
                "ip" => "ctx.ip",
                "path" => "ctx.url.pathname",
                "hostname" => "ctx.url.hostname",
                _ => return None,
            };
            return Some(own.to_owned());
        }
        let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = member.obj.as_ref() else {
            return None;
        };
        if !is_name(obj, &self.req) {
            return None;
        }
        let key = key(&member.prop)?;
        match &*name.sym {
            "query" if self.is_param(key.trim_matches(['"', '\''])) => Some(format!("ctx.params[{key}]")),
            "query" => Some(format!("(ctx.url.searchParams.get({key}) ?? undefined)")),
            "headers" => Some(format!("(ctx.headers.get({key}) ?? undefined)")),
            "cookies" => Some(format!("ctx.cookies.get({key})")),
            _ => None,
        }
    }

    /// `req.get("x")`, which reads a header.
    fn header(&mut self, call: &CallExpr) -> Option<String> {
        let (object, name) = method(call)?;
        let given = arguments(call)?;
        let ([key], "get" | "header", true) = (given.as_slice(), name, is_name(object, &self.req)) else {
            return None;
        };
        Some(format!("(ctx.headers.get({}) ?? undefined)", self.rendered(key)))
    }
}

impl<'a> Visit<'a> for Converter<'_> {
    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Var(own) => own.decls.iter().for_each(|one| self.declarator(one)),
            _ => walk_decl(self, decl),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        let made = match expr {
            Expr::TsAs(cast) if self.is_body(&cast.expr) => {
                let read = self.read_body(text_of(self.text, &cast.type_ann));
                return self.edits.replace(range(expr), format!("({read})"));
            }
            Expr::Call(call) if self.is_validated(call) => {
                let ty =
                    call.type_args.as_deref().map_or("", |own| text_of(self.text, own.params[0].as_ref())).to_owned();
                let read = self.read_body(&ty);
                return self.edits.replace(range(expr), format!("({read})"));
            }
            Expr::Call(call) if self.is_tried(call) => {
                let read = self.read_body("unknown");
                return self.edits.replace(range(call.args[0].expr.as_ref()), read);
            }
            // The text of the query may not be there, and the program says that it is.
            Expr::TsAs(cast) if is_string(&cast.type_ann) => match cast.expr.as_ref() {
                Expr::Member(own) if !self.is_body(&cast.expr) => {
                    self.request(own).map(|text| text.replace("?? undefined", "?? \"\""))
                }
                _ => None,
            },
            Expr::Member(member) => self.request(member),
            Expr::Call(call) => self.header(call),
            Expr::Arrow(_) => {
                self.depth += 1;
                walk_expr(self, expr);
                self.depth -= 1;
                return;
            }
            Expr::Ident(name) if *name.sym == *self.req || *name.sym == *self.res => return self.stop(WHOLE),
            Expr::Ident(name) if self.next.as_deref() == Some(&*name.sym) => return self.stop(NEXT),
            _ => None,
        };
        if self.is_body(expr) {
            return self.stop(BODY);
        }
        match made {
            Some(text) => self.edits.replace(range(expr), text),
            None => walk_expr(self, expr),
        }
    }

    fn function(&mut self, function: &'a Function) {
        self.depth += 1;
        walk_function(self, function);
        self.depth -= 1;
    }
}
