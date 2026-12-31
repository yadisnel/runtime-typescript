//! `lint::unauthorized-action` and `lint::draft-mode-unprotected`: what a request may do, and who checks it. Both follow
//! the calls to the functions of the project.

use std::collections::HashMap;

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Callee, Decl, Expr, Function, ObjectPat, ObjectPatProp, Pat};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{self, Visit};

use super::library::calls;
use crate::functions::{Functions, Name, Piece, pieces};
use crate::module::{Module, bare, key};
use crate::names::member_name;

/// What makes a server function that a client calls.
const SERVER_FUNCTIONS: [&str; 3] = ["query", "action", "stream"];
/// The values of `ctx.state` that come from the session.
const FROM_SESSION: [&str; 2] = ["session", "user"];
/// The functions of the library that tell who asks, or whether a signature is right.
const CHECKS: [(&str, &str); 12] = [
    ("rt:auth", "authorize"),
    ("rt:auth", "can"),
    ("rt:auth", "password.verify"),
    ("rt:auth", "signedCookie.unsign"),
    ("rt:auth", "jwt.verify"),
    ("rt:auth", "totp.verify"),
    ("rt:auth", "magicLink.verify"),
    ("rt:crypto", "hmac.verify"),
    ("rt:crypto", "sign.ed25519.verify"),
    ("rt:crypto", "sign.ecdsa.verify"),
    ("rt:crypto", "sign.rsa.verify"),
    ("rt:crypto", "constantTimeEqual"),
];

/// The server functions and the routes of a project that do not check who asks.
pub fn check(modules: &[Module<'_>], out: &mut Vec<Diagnostic>) {
    let functions = Functions::of(modules);
    for at in 0..modules.len() {
        server_functions(&functions, at, out);
    }
    draft_mode(&functions, out);
}

fn server_functions(functions: &Functions<'_, '_>, at: usize, out: &mut Vec<Diagnostic>) {
    let module = &functions.modules[at];
    for (call, callee) in calls(module) {
        let Some(function) = call.args.first() else { continue };
        if !SERVER_FUNCTIONS.iter().any(|name| module.is_from(callee, "rt:http", name)) {
            continue;
        }
        let mut run = Run::new(functions, at);
        match functions.named(at, &function.expr) {
            Some((name, piece)) => run.follow(name, piece),
            None => run.expr(module.held(&function.expr)),
        }
        if let Some(place) = run.session.filter(|_| !run.authorized) {
            let message = "the server function reads the session and does not call `authorize`";
            out.push(module.finding(Code::LintUnauthorizedAction, message, place, "the session is read here"));
        }
    }
}

fn draft_mode(functions: &Functions<'_, '_>, out: &mut Vec<Diagnostic>) {
    let called = functions.called();
    for (at, module) in functions.modules.iter().enumerate() {
        for top in pieces(module) {
            // A function that another one calls is judged there.
            if top.name.is_some_and(|name| called.contains(&(at, name))) {
                continue;
            }
            let mut run = Run::new(functions, at);
            top.code.walk(&mut run);
            out.extend(run.drafts.into_iter().map(|place| {
                let message = "draft mode is turned on without a check of who asks";
                module.finding(Code::LintDraftModeUnprotected, message, place, "anyone turns it on")
            }));
        }
    }
}

/// What a function did when it ran. The session it reads and its call of `authorize` stay in the [`Run`].
#[derive(Clone, Copy)]
struct Done {
    checked: bool,
    drafts: bool,
}

/// What runs from a piece of a module, in the order of the text.
struct Run<'f, 'm, 'a> {
    functions: &'f Functions<'m, 'a>,
    /// The module of the code that runs now.
    at: usize,
    /// The call of the first module that led here.
    from: Option<Span>,
    /// The functions entered so far.
    inside: Vec<Name<'a>>,
    /// What each function did, by whether someone had checked who asks before it ran. In a recursion, it is what it did
    /// the first time.
    done: HashMap<(Name<'a>, bool), Done>,
    session: Option<Span>,
    authorized: bool,
    checked: bool,
    drafts: Vec<Span>,
}

impl<'f, 'm, 'a> Run<'f, 'm, 'a> {
    fn new(functions: &'f Functions<'m, 'a>, at: usize) -> Self {
        Self {
            functions,
            at,
            from: None,
            inside: Vec::new(),
            done: HashMap::new(),
            session: None,
            authorized: false,
            checked: false,
            drafts: Vec::new(),
        }
    }

    fn follow(&mut self, name: Name<'a>, function: Piece<'a>) {
        if self.inside.contains(&name) {
            return;
        }
        let key = (name, self.checked);
        if let Some(done) = self.done.get(&key) {
            self.checked = done.checked;
            self.drafts.extend(self.from.filter(|_| done.drafts));
            return;
        }
        let drafts = self.drafts.len();
        self.inside.push(name);
        let at = std::mem::replace(&mut self.at, name.0);
        Functions::enter(function, self);
        self.at = at;
        self.inside.pop();
        self.done.insert(key, Done { checked: self.checked, drafts: self.drafts.len() > drafts });
    }

    fn module(&self) -> &'m Module<'a> {
        &self.functions.modules[self.at]
    }

    fn reads_session(&mut self, place: Span) {
        self.session = self.session.or(Some(self.from.unwrap_or(place)));
        self.checked = true;
    }

    /// Runs the code of a function that is written here and may run later, or never.
    fn apart(&mut self, body: impl FnOnce(&mut Self)) {
        let checked = self.checked;
        body(self);
        self.checked = checked;
    }

    fn call(&mut self, call: &'a rtc_swc::ast::CallExpr, callee: &'a Expr) {
        let module = self.module();
        if let Some((from, name)) = module.imported(callee) {
            self.authorized |= (from, name.as_str()) == ("rt:auth", "authorize");
            self.checked |= CHECKS.contains(&(from, name.as_str()));
        }
        self.checked |= checks_passkey(module, callee);
        if reads_session(module, callee) {
            self.reads_session(call.span);
        }
        if turns_drafts_on(module, callee) && !self.checked {
            self.drafts.push(self.from.unwrap_or(call.span));
        }
        if let Some((name, function)) = self.functions.named(self.at, callee) {
            let from = self.from;
            self.from = from.or(Some(call.span));
            self.follow(name, function);
            self.from = from;
        }
    }
}

impl<'a> Visit<'a> for Run<'_, '_, 'a> {
    fn expr(&mut self, expr: &'a Expr) {
        if matches!(expr, Expr::Arrow(_)) {
            return self.apart(|run| walk::walk_expr(run, expr));
        }
        walk::walk_expr(self, expr);
        match expr {
            Expr::Call(call) => {
                if let Callee::Expr(callee) = &call.callee {
                    self.call(call, callee);
                }
            }
            Expr::Member(member)
                if is_state(self.module(), &member.obj)
                    && member_name(&member.prop).is_some_and(|name| FROM_SESSION.contains(&name)) =>
            {
                self.reads_session(member.span);
            }
            _ => {}
        }
    }

    fn function(&mut self, function: &'a Function) {
        self.apart(|run| walk::walk_function(run, function));
    }

    fn decl(&mut self, decl: &'a Decl) {
        walk::walk_decl(self, decl);
        let Decl::Var(var) = decl else { return };
        for declarator in &var.decls {
            if let (Pat::Object(names), Some(init)) = (&declarator.name, &declarator.init)
                && is_state(self.module(), init)
                && takes_session(names)
            {
                self.reads_session(names.span());
            }
        }
    }
}

/// Whether a pattern takes `session` or `user`.
fn takes_session(names: &ObjectPat) -> bool {
    names.props.iter().any(|prop| match prop {
        ObjectPatProp::KeyValue(pair) => key(&pair.key).is_some_and(|name| FROM_SESSION.contains(&name)),
        ObjectPatProp::Assign(name) => FROM_SESSION.contains(&&*name.key.sym),
        ObjectPatProp::Rest(_) => false,
    })
}

/// Whether an expression is the member `name` of a `Ctx`.
fn is_of_ctx(module: &Module<'_>, expr: &Expr, name: &str) -> bool {
    let Expr::Member(member) = module.held(expr) else { return false };
    let ty = module.type_name(&member.obj);
    member_name(&member.prop) == Some(name) && ty.split('<').next() == Some("Ctx")
}

fn is_state(module: &Module<'_>, expr: &Expr) -> bool {
    is_of_ctx(module, expr, "state")
}

/// Whether the value of an expression comes from a call of `name` of `from`.
fn is_made_by(module: &Module<'_>, expr: &Expr, from: &str, name: &str) -> bool {
    let Expr::Call(call) = module.held(expr) else { return false };
    matches!(&call.callee, Callee::Expr(callee) if module.is_from(callee, from, name))
}

/// Whether a call reads the session: `sessions.read(ctx)`, `ctx.auth.require()` and `guard.require(ctx)`.
fn reads_session(module: &Module<'_>, callee: &Expr) -> bool {
    let Expr::Member(member) = bare(callee) else { return false };
    match member_name(&member.prop) {
        Some("read") => {
            let ty = module.type_name(&member.obj);
            ty.split('<').next() == Some("SessionManager") || is_made_by(module, &member.obj, "rt:auth", "session")
        }
        Some("require") => is_of_ctx(module, &member.obj, "auth") || is_made_by(module, &member.obj, "rt:auth", "auth"),
        _ => false,
    }
}

/// Whether a call checks the answer of a passkey: `passkeys.verifyAuthentication(ctx, answer, credential)`.
fn checks_passkey(module: &Module<'_>, callee: &Expr) -> bool {
    let Expr::Member(member) = bare(callee) else { return false };
    member_name(&member.prop) == Some("verifyAuthentication")
        && (module.type_name(&member.obj) == "Passkeys" || is_made_by(module, &member.obj, "rt:auth", "passkey.server"))
}

fn turns_drafts_on(module: &Module<'_>, callee: &Expr) -> bool {
    let Expr::Member(member) = bare(callee) else { return false };
    member_name(&member.prop) == Some("enable") && is_made_by(module, &member.obj, "rt:cache", "draftMode")
}
