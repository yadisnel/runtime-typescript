//! The expressions of the old framework as those of rt: the request, the parameters of the route, the cookies, the answers and the
//! calls of the packages of the framework.

use rtc_swc::ast::{
    CallExpr, Callee, Expr, Function, JSXElement, Lit, MemberProp, NewExpr, ObjectLit, OptChainBase, Prop,
    PropOrSpread, Stmt, TsType, TsTypeRef, UnaryOp,
};
use rtc_syntax::walk::{Visit, walk_expr, walk_function, walk_type};

use super::island::ROUTER;
use super::server::{Code, HTTP, Kind, Left, UI, WHOLE};
use crate::edits::{range, text_of};

const BODY: Left = "the body needs a type, as in `(await request.json()) as NewUser`";
pub const OTHER: Left = "it uses something of React or of its framework that rt does not have";
const ACTION: Left = "call an action with `useAction` in an island, and with `call(ctx, input)` in the server";
const HOOK: Left = "it calls a hook of the project, which in rt is a function that makes signals";
const PAGE: Left = "a page of rt does not redirect: do it in its `loader`";
const COOKIE: Left = "a cookie of rt is its text: read it with `ctx.cookies.get(name)`";
const AGE: Left = "a cookie of rt has `expires` in the place of `maxAge`";

const PROFILE: Left = "a profile of the program has another form in rt";
/// The words that say how long a result is kept, in Next.js and in rt, and what of a path becomes old.
const PROFILES: [&str; 6] = ["seconds", "minutes", "hours", "days", "weeks", "max"];
const PARTS: [&str; 2] = ["page", "layout"];

/// The names of a browser that a component uses most, which rt does not have.
const OF_BROWSER: [&str; 10] = [
    "alert",
    "confirm",
    "document",
    "history",
    "localStorage",
    "location",
    "navigator",
    "prompt",
    "sessionStorage",
    "window",
];

const ANSWER: &str = "next/server.NextResponse";
const JSON_ANSWER: &str = "next/server.NextResponse.json";
const REDIRECT_ANSWER: &str = "next/server.NextResponse.redirect";
const NEXT_ANSWER: &str = "next/server.NextResponse.next";
pub const NOT_FOUND: &str = "next/navigation.notFound";
pub const REDIRECT: &str = "next/navigation.redirect";
pub const PERMANENT: &str = "next/navigation.permanentRedirect";
pub const COOKIES: &str = "next/headers.cookies";
const HEADERS: &str = "next/headers.headers";
const CONFIG: &str = "rt:config";
const CACHE: &str = "rt:cache";

/// `expr` without the brackets around it.
pub fn peeled(expr: &Expr) -> &Expr {
    if let Expr::Paren(inner) = expr { peeled(&inner.expr) } else { expr }
}

/// What `expr` waits for, or itself.
pub fn awaited(expr: &Expr) -> &Expr {
    if let Expr::Await(wait) = peeled(expr) { peeled(&wait.arg) } else { peeled(expr) }
}

/// The arguments of a call; nothing when one is a spread.
pub fn arguments(call: &CallExpr) -> Option<Vec<&Expr>> {
    call.args.iter().map(|arg| arg.spread.is_none().then_some(arg.expr.as_ref())).collect()
}

/// The object and the name of the member that an expression reads, also behind `?.`.
pub fn member(expr: &Expr) -> Option<(&Expr, String)> {
    let own = match expr {
        Expr::Member(own) => own,
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(own) => own,
            OptChainBase::Call(_) => return None,
        },
        _ => return None,
    };
    let name = match &own.prop {
        MemberProp::Ident(name) => name.sym.to_string(),
        MemberProp::Computed(name) => match name.expr.as_ref() {
            Expr::Lit(Lit::Str(text)) => text.value.to_string_lossy().into_owned(),
            _ => return None,
        },
        MemberProp::PrivateName(_) => return None,
    };
    Some((&own.obj, name))
}

/// The value that a call of `name` of `rt:validate` checks, and the type that it has to be of.
pub fn validated<'e>(call: &'e CallExpr, name: &str) -> Option<(&'e Expr, &'e TsType)> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let is_it = matches!(callee.as_ref(), Expr::Ident(own) if &*own.sym == name);
    let ty = call.type_args.as_deref().filter(|_| is_it)?.params.first()?;
    if let [given] = arguments(call)?.as_slice() { Some((*given, ty.as_ref())) } else { None }
}

/// The object, the method and the arguments of a call of a method.
pub fn method(expr: &Expr) -> Option<(&Expr, String, Vec<&Expr>)> {
    let Expr::Call(call) = expr else { return None };
    let Callee::Expr(callee) = &call.callee else { return None };
    let (object, name) = member(callee)?;
    Some((object, name, arguments(call)?))
}

/// Whether a name may be that of a property without quotes.
pub fn is_identifier(name: &str) -> bool {
    let is_start = |c: char| c.is_alphabetic() || "_$".contains(c);
    name.starts_with(is_start) && name.chars().all(|c| is_start(c) || c.is_numeric())
}

/// A text of the program between quotes.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Whether a name of a package is one of the framework.
pub fn is_framework(name: &str) -> bool {
    let is_of = |rest: &str| rest.is_empty() || rest.starts_with(['/', '.', '-']);
    ["next", "react", "@remix-run"].iter().any(|own| name.strip_prefix(own).is_some_and(is_of))
}

impl Code<'_> {
    /// What an expression calls in a package, and the call.
    pub fn called<'e>(&self, expr: &'e Expr) -> Option<(String, &'e CallExpr)> {
        let Expr::Call(call) = expr else { return None };
        let Callee::Expr(callee) = &call.callee else { return None };
        Some((self.names.of_expr(callee)?, call))
    }

    fn calls(&self, expr: &Expr, name: &str) -> bool {
        self.called(expr).is_some_and(|(own, _)| own == name)
    }

    /// The expression that takes the place of `expr`; nothing when only its parts may change.
    fn value(&mut self, expr: &Expr) -> Option<String> {
        if let Some(text) = self.of_context(expr) {
            return Some(text);
        }
        match expr {
            Expr::Object(_) => self.address(expr),
            Expr::Paren(inner) => {
                let text = self.value(&inner.expr)?;
                Some(if text.contains(' ') && !text.starts_with('(') { format!("({text})") } else { text })
            }
            Expr::Ident(name) => self.name(expr, &name.sym),
            Expr::Await(wait) => self.waited(peeled(&wait.arg)),
            Expr::TsAs(cast) => self.cast(&cast.expr, &cast.type_ann),
            Expr::TsTypeAssertion(cast) => self.cast(&cast.expr, &cast.type_ann),
            Expr::Member(_) | Expr::OptChain(_) => self.read_member(expr),
            Expr::Call(own) => self
                .checked(own)
                .or_else(|| self.act(expr))
                .or_else(|| self.of_remix(expr))
                .or_else(|| self.goes(expr))
                .or_else(|| self.answer(expr))
                .or_else(|| self.method(expr))
                .or_else(|| self.package(expr)),
            Expr::New(new) => self.made(new),
            Expr::Unary(own) if own.op == UnaryOp::Bang => {
                // Only the cookies have a value with this end.
                let text = self.value(&own.arg)?;
                let bare = text.trim_start_matches('(').strip_suffix(" !== undefined)");
                Some(bare.map_or_else(|| format!("!{text}"), |bare| format!("{bare} === undefined")))
            }
            _ => None,
        }
    }

    fn name(&mut self, expr: &Expr, name: &str) -> Option<String> {
        if self.state.contains(name) {
            return Some(format!("{name}()"));
        }
        if OF_BROWSER.contains(&name) {
            self.browser.get_or_insert_with(|| name.to_owned());
        }
        if self.is_request(expr) {
            return Some(self.ctx("ctx.req"));
        }
        if self.is_prop(expr, "params") {
            return Some(self.ctx("ctx.params"));
        }
        if self.is_prop(expr, "children") {
            return Some("children".to_owned());
        }
        if self.is_router(expr) {
            self.stop(ROUTER);
        } else if self.actions.contains(name) {
            self.stop(ACTION);
        } else if self.names.package(name).is_some_and(is_framework) {
            self.stop(OTHER);
        } else if name.strip_prefix("use").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase())) {
            self.stop(HOOK);
        } else if self.is_whole_context(expr)
            || self.is_prop(expr, "searchParams")
            || self.is_props(expr)
            || self.is_form(expr)
        {
            self.stop(WHOLE);
        }
        None
    }

    /// `await inner`.
    fn waited(&mut self, inner: &Expr) -> Option<String> {
        if self.is_prop(inner, "params") {
            return Some(self.ctx("ctx.params"));
        }
        if self.calls(inner, HEADERS) {
            return Some(self.ctx("ctx.headers"));
        }
        if self.calls(inner, COOKIES) {
            return Some(self.ctx("ctx.cookies"));
        }
        if self.is_body(inner) {
            self.stop(BODY);
        }
        None
    }

    /// `text` in the place of `expr`, between brackets when it has none there.
    pub fn apart(&self, expr: &Expr, text: String) -> String {
        let at = range(expr);
        let is_inside = self.text[..at.start].ends_with('(') && self.text[at.end..].starts_with(')');
        if is_inside { text } else { format!("({text})") }
    }

    /// Whether `expr` is `request.json()`.
    fn is_body(&self, expr: &Expr) -> bool {
        method(expr).is_some_and(|(object, name, _)| name == "json" && self.is_request(object))
    }

    /// The body of the request as a `ty`; nothing when `expr` does not wait for it.
    pub fn body_as(&mut self, expr: &Expr, ty: &TsType) -> Option<String> {
        if !matches!(peeled(expr), Expr::Await(_)) || !self.is_body(awaited(expr)) {
            return None;
        }
        let ty = text_of(self.text, ty).to_owned();
        Some(self.ctx(&format!("await ctx.body<{ty}>()")))
    }

    /// `validate<T>(await request.json())`, which `ctx.body` does. The errors of `tryValidate` are for the program.
    fn checked(&mut self, call: &CallExpr) -> Option<String> {
        if let Some((given, ty)) = validated(call, "validate") {
            return self.body_as(given, ty);
        }
        let (given, ty) = ["tryValidate", "is"].iter().find_map(|name| validated(call, name))?;
        self.body_as(given, ty)?;
        let before = self.text.get(range(call).start..range(given).start)?.to_owned();
        Some(format!("{before}await ctx.body<unknown>())"))
    }

    fn cast(&mut self, expr: &Expr, ty: &TsType) -> Option<String> {
        if let Some(body) = self.body_as(expr, ty) {
            return Some(body);
        }
        // The input has its types already.
        let (object, _, _) = method(peeled(expr))?;
        if self.is_form(object) { self.value(peeled(expr)) } else { None }
    }

    /// The field `name` of the query, which is `null` when it is not there.
    pub fn query(&mut self, name: &str) -> String {
        self.ctx(&format!("ctx.url.searchParams.get({})", quoted(name)))
    }

    /// The cookies that an expression is: `cookies()`, or a variable that has them.
    fn cookies(&mut self, expr: &Expr) -> Option<String> {
        let own = awaited(expr);
        if let Expr::Ident(name) = own
            && self.stores.contains(&*name.sym)
        {
            return Some(name.sym.to_string());
        }
        let of_request = member(own).is_some_and(|(object, name)| name == "cookies" && self.is_request(object));
        (of_request || self.calls(own, COOKIES)).then(|| self.ctx("ctx.cookies"))
    }

    /// The text of the cookie whose object `expr` reads.
    fn cookie(&mut self, expr: &Expr) -> Option<String> {
        let own = if let Expr::TsNonNull(own) = peeled(expr) { &own.expr } else { peeled(expr) };
        let (object, name, given) = method(own)?;
        let [key] = given.as_slice() else { return None };
        let cookies = self.cookies(object).filter(|_| name == "get")?;
        Some(format!("{cookies}.get({})", self.rendered(key)))
    }

    fn read_member(&mut self, expr: &Expr) -> Option<String> {
        if self.names.of_expr(expr).is_some_and(|name| is_framework(&name)) {
            self.stop(OTHER);
            return None;
        }
        let (object, name) = member(expr)?;
        // Remix has a name for the rest of an address that rt lets the program give.
        if name == "*" && self.is_prop(object, "params") {
            return Some(self.ctx("ctx.params.splat.join(\"/\")"));
        }
        if self.is_prop(expr, "params") {
            return Some(self.ctx("ctx.params"));
        }
        if self.is_prop(expr, "searchParams") {
            self.stop(WHOLE);
            return None;
        }
        if self.is_prop(awaited(object), "searchParams") {
            let own = format!("{} ?? undefined", self.query(&name));
            return Some(self.apart(expr, own));
        }
        if name == "value"
            && let Some(cookie) = self.cookie(object)
        {
            return Some(cookie);
        }
        let is_env =
            |(own, name): (&Expr, String)| name == "env" && matches!(own, Expr::Ident(own) if &*own.sym == "process");
        if member(object).is_some_and(is_env) {
            self.import(CONFIG, "env");
            return Some(format!("env.get({})", quoted(&name)));
        }
        if !self.is_request(object) {
            return None;
        }
        let own = match name.as_str() {
            "nextUrl" => "ctx.url",
            "headers" => "ctx.headers",
            "method" => "ctx.method",
            "cookies" => "ctx.cookies",
            _ => return None,
        };
        Some(self.ctx(own))
    }

    /// A call of an action of the project in the server.
    fn act(&mut self, expr: &Expr) -> Option<String> {
        let Expr::Call(call) = expr else { return None };
        let Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Ident(name) = peeled(callee) else { return None };
        if !self.actions.contains(&*name.sym) || self.kind == Kind::Other {
            return None;
        }
        let input = match arguments(call)?.as_slice() {
            [] => "undefined".to_owned(),
            [input] => self.rendered(input),
            _ => return None,
        };
        let ctx = self.ctx("ctx");
        Some(format!("{}.call({ctx}, {input})", name.sym))
    }

    /// A call of `NextResponse`.
    fn answer(&mut self, expr: &Expr) -> Option<String> {
        let (name, call) = self.called(expr)?;
        let given = arguments(call)?;
        match (name.as_str(), given.as_slice()) {
            (JSON_ANSWER, [_, ..]) => {
                let given: Vec<String> = given.into_iter().map(|own| self.rendered(own)).collect();
                // Only what gets `ctx` has its answers; the class makes the same one.
                let own = if self.kind == Kind::Other { "Response".to_owned() } else { self.ctx("ctx") };
                Some(format!("{own}.json({})", given.join(", ")))
            }
            (REDIRECT_ANSWER, [to]) => Some(self.redirected(to, "307")),
            (REDIRECT_ANSWER, [to, status]) if matches!(status, Expr::Lit(Lit::Num(_))) => {
                Some(self.redirected(to, text_of(self.text, *status)))
            }
            (NEXT_ANSWER, []) if self.kind == Kind::Step => Some("next()".to_owned()),
            _ => None,
        }
    }

    /// `ctx.redirect`, which takes an address without its host.
    pub fn redirected(&mut self, to: &Expr, status: &str) -> String {
        let to = match peeled(to) {
            Expr::New(NewExpr { callee, args: Some(args), .. })
                if matches!(callee.as_ref(), Expr::Ident(name) if &*name.sym == "URL") && args.len() == 2 =>
            {
                args[0].expr.as_ref()
            }
            own => own,
        };
        let to = self.rendered(to);
        self.ctx(&format!("ctx.redirect({to}, {status})"))
    }

    /// A call of a method of the cookies or of the `FormData`.
    fn method(&mut self, expr: &Expr) -> Option<String> {
        let (object, name, given) = method(expr)?;
        if self.is_form(object) {
            if let ("get", [Expr::Lit(Lit::Str(field))]) = (name.as_str(), given.as_slice()) {
                let field = field.value.to_string_lossy().into_owned();
                self.fields.insert(field.clone());
                let own = if is_identifier(&field) { format!(".{field}") } else { format!("[{}]", quoted(&field)) };
                return Some(format!("input{own}"));
            }
            self.stop(WHOLE);
            return None;
        }
        if self.is_router(object) {
            return self.navigated(&name, &given);
        }
        let cookies = self.cookies(object)?;
        match (name.as_str(), given.as_slice()) {
            ("has", [key]) => {
                let there = format!("{cookies}.get({}) !== undefined", self.rendered(key));
                Some(self.apart(expr, there))
            }
            ("delete", [key]) => Some(format!("{cookies}.delete({})", self.rendered(key))),
            ("set", [_, _] | [_, _, _]) => {
                if given.iter().any(|own| text_of(self.text, *own).contains("maxAge")) {
                    self.stop(AGE);
                }
                let given: Vec<String> = given.into_iter().map(|own| self.rendered(own)).collect();
                Some(format!("{cookies}.set({})", given.join(", ")))
            }
            _ => {
                self.stop(COOKIE);
                None
            }
        }
    }

    /// A call of a function of the framework.
    fn package(&mut self, expr: &Expr) -> Option<String> {
        let (name, call) = self.called(expr)?;
        let given = arguments(call)?;
        match (name.as_str(), given.as_slice()) {
            ("next/cache.revalidateTag" | "next/cache.revalidatePath", [value, how @ ..]) if self.waits => {
                let own = name.rsplit_once('.').map_or(name.as_str(), |(_, own)| own);
                let known: &[&str] = if own == "revalidateTag" { &PROFILES } else { &PARTS };
                let is_known = |how: &&Expr| {
                    let Expr::Lit(Lit::Str(text)) = how else { return false };
                    text.value.as_str().is_some_and(|own| known.contains(&own))
                };
                if !how.iter().all(is_known) {
                    self.stop(PROFILE);
                    return None;
                }
                self.import(CACHE, own);
                let given: Vec<String> = [*value].iter().chain(how).map(|own| self.rendered(own)).collect();
                Some(format!("await {own}({})", given.join(", ")))
            }
            (REDIRECT, [to]) if self.kind == Kind::Action => {
                self.import(HTTP, "redirect");
                Some(format!("redirect({})", self.rendered(to)))
            }
            (REDIRECT | PERMANENT, _) if self.kind == Kind::Page => {
                self.stop(PAGE);
                None
            }
            (HEADERS, []) => Some(self.ctx("ctx.headers")),
            (COOKIES, []) => Some(self.ctx("ctx.cookies")),
            _ => None,
        }
    }

    /// `new NextResponse(…)`.
    fn made(&mut self, new: &NewExpr) -> Option<String> {
        if let (Expr::Ident(class), Some([address])) = (new.callee.as_ref(), new.args.as_deref())
            && &*class.sym == "URL"
            && member(&address.expr).is_some_and(|(object, name)| name == "url" && self.is_request(object))
        {
            return Some(self.ctx("ctx.url"));
        }
        if self.names.of_expr(&new.callee)? != ANSWER {
            return None;
        }
        let given: Vec<String> = new.args.iter().flatten().map(|own| self.rendered(&own.expr)).collect();
        Some(format!("new Response({})", given.join(", ")))
    }

    /// The properties of an object that are only a name, whose value may be another one now.
    fn short(&mut self, object: &ObjectLit) {
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Prop::Shorthand(name) = prop.as_ref() else { continue };
            if let Some(value) = self.value(&Expr::Ident(name.clone())) {
                self.edits.replace(range(name), format!("{}: {value}", name.sym));
            }
        }
    }

    /// The type of rt for one of the framework.
    fn type_of(&mut self, own: &TsTypeRef) -> Option<&'static str> {
        let name = self.names.of_type(&own.type_name);
        match name.as_str() {
            ANSWER => Some("Response"),
            "next/server.NextRequest" => Some("Request"),
            "react.ReactNode" | "react.ReactElement" | "react.JSX.Element" | "JSX.Element" | "React.ReactNode" => {
                self.import(UI, "type JSX");
                Some("JSX.Element")
            }
            "next.Metadata" => {
                self.import(HTTP, "type Metadata");
                Some("Metadata")
            }
            name => {
                if is_framework(name) {
                    self.stop(OTHER);
                }
                None
            }
        }
    }
}

impl<'a> Visit<'a> for Code<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Some(text) = self.value(expr) {
            self.edits.replace(range(expr), text);
            return;
        }
        if let Expr::JSXFragment(own) = expr {
            return self.fragment(own);
        }
        if let Expr::Object(object) = expr {
            self.short(object);
        }
        let inside = usize::from(matches!(expr, Expr::Arrow(_)));
        self.depth += inside;
        walk_expr(self, expr);
        self.depth -= inside;
    }

    fn function(&mut self, function: &'a Function) {
        self.depth += 1;
        walk_function(self, function);
        self.depth -= 1;
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        self.statement(stmt);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeRef(own) = ty
            && let Some(text) = self.type_of(own)
        {
            self.edits.replace(range(own), text);
            return;
        }
        walk_type(self, ty);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if !self.of_document(element, false) {
            self.element(element);
        }
    }
}
