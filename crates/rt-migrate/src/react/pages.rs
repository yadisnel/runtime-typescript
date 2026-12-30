//! What only the Pages Router of Next.js has: the functions that read the data of a page, the context that they get, the
//! component around every page, the document and the handlers of `pages/api/`.

use rtc_swc::ast::{
    Decl, Expr, JSXAttrOrSpread, JSXElement, JSXElementChild, JSXElementName, Lit, ModuleDecl, ModuleItem, ObjectLit,
    Pat, Prop, PropName, PropOrSpread, Stmt, TsKeywordTypeKind, TsType, TsTypeAnn,
};
use rtc_syntax::walk::Visit as _;

use super::convert::Converter;
use super::names::Style;
use super::parts::{Export, Part, Value};
use super::places::Role;
use super::server::{Code, Func, HTTP, Kind, Left, UI, WHOLE};
use super::values::{member, method, peeled};
use crate::edits::{range, text_of};
use crate::express::handler::{self, Dialect, Source};
use crate::place::Imports;
use crate::source::names;

const PROPS: Left = "the props of a page are what its `loader` gives, and this one has none that is converted";
const INITIAL: Left = "rt has no `getInitialProps`: write a `loader`";
const RETURNED: Left = "a `loader` returns its data: write there the object with `props`, `redirect` or `notFound`";
pub const PATHS: Left = "`paths` of rt gives the parameters of each address: write there the object with `params`";
const AROUND: Left = "each page of rt has its own data, so what goes around them gets only `children`";
const SETTING: Left = "rt has no such setting for a route";
const HANDLER: Left = "it is not a function with a request and a response";

const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
/// What `getServerSideProps` and `getStaticProps` get that rt has too.
const OF_CONTEXT: [&str; 5] = ["params", "query", "req", "res", "resolvedUrl"];
const OF_APP: [&str; 2] = ["Component", "pageProps"];
/// What Next.js writes in the head of every document.
const HEAD: &str = "<meta charset=\"utf-8\" /><meta name=\"viewport\" content=\"width=device-width\" />";
const ROUTER: &str = "next/router.useRouter";
/// The address of the request without its host.
const ADDRESS: &str = "`${ctx.url.pathname}${ctx.url.search}`";

/// Whether a part reads the data of a page.
pub fn is_loader(name: &str) -> bool {
    ["getServerSideProps", "getStaticProps"].contains(&name)
}

/// `expr` without what only says its type.
fn plain(expr: &Expr) -> &Expr {
    match peeled(expr) {
        Expr::TsNonNull(own) => plain(&own.expr),
        Expr::TsAs(own) => plain(&own.expr),
        own => own,
    }
}

/// The properties of an object with plain names; nothing when it has another thing.
fn fields(expr: &Expr) -> Option<Vec<(String, Expr)>> {
    let Expr::Object(ObjectLit { props, .. }) = peeled(expr) else { return None };
    let of = |prop: &PropOrSpread| {
        let PropOrSpread::Prop(prop) = prop else { return None };
        match prop.as_ref() {
            Prop::Shorthand(name) => Some((name.sym.to_string(), Expr::Ident(name.clone()))),
            Prop::KeyValue(own) => match &own.key {
                PropName::Ident(name) => Some((name.sym.to_string(), own.value.as_ref().clone())),
                _ => None,
            },
            _ => None,
        }
    };
    props.iter().map(of).collect()
}

fn is_true(expr: &Expr) -> bool {
    matches!(peeled(expr), Expr::Lit(Lit::Bool(own)) if own.value)
}

/// The only argument of the function `name` of `JSON`, when `expr` calls it.
fn of_json<'e>(expr: &'e Expr, name: &str) -> Option<&'e Expr> {
    let (object, own, given) = method(peeled(expr))?;
    let is_json = matches!(object, Expr::Ident(own) if &*own.sym == "JSON");
    if let ([value], true) = (given.as_slice(), is_json && own == name) { Some(value) } else { None }
}

/// What `JSON.parse(JSON.stringify(value))` copies, which the data of rt do not need.
fn copied(expr: &Expr) -> &Expr {
    of_json(expr, "parse").and_then(|inner| of_json(inner, "stringify")).unwrap_or(expr)
}

/// A member of an object by its name.
fn read(object: &str, name: &str) -> String {
    let is_plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if is_plain { format!("{object}.{name}") } else { format!("{object}[\"{name}\"]") }
}

impl Code<'_> {
    pub fn is_of_pages(&self) -> bool {
        self.names.style == Style::Pages
    }

    /// Notes the names of the context of a function that reads the data of a page, and those of `_app`.
    pub fn read_context(&mut self, param: &Pat) {
        if self.kind == Kind::Layout { self.read_props(param, &OF_APP) } else { self.read_props(param, &OF_CONTEXT) }
    }

    /// Whether `expr` is something of the context that has no place in `ctx` as a whole.
    pub fn is_whole_context(&self, expr: &Expr) -> bool {
        self.is_of_pages() && OF_CONTEXT.iter().chain(&OF_APP).any(|field| self.is_prop(expr, field))
    }

    /// Whether the route has a parameter with that name.
    fn has_param(&self, name: &str) -> bool {
        self.route.as_deref().is_some_and(|route| names(route).any(|own| own == name))
    }

    /// Whether `expr` is the `query` of the context or of the router.
    fn is_query(&self, expr: &Expr) -> bool {
        let of_router = member(expr).is_some_and(|(object, name)| name == "query" && self.is_router(object));
        self.is_prop(expr, "query") || of_router
    }

    /// The text for what `expr` reads of the context, without the types that the program says for it.
    pub fn of_context(&mut self, expr: &Expr) -> Option<String> {
        if !self.is_of_pages() {
            return None;
        }
        if let Some((object, name, given)) = method(expr) {
            let ([key, value], "setHeader", true) = (given.as_slice(), name.as_str(), self.is_prop(object, "res"))
            else {
                return None;
            };
            let given = format!("{}, {}", self.rendered(key), self.rendered(value));
            return Some(self.ctx(&format!("ctx.header({given})")));
        }
        let own = plain(expr);
        if self.is_prop(own, "params") {
            return Some(self.ctx("ctx.params"));
        }
        if self.is_prop(own, "resolvedUrl") {
            return Some(self.ctx(ADDRESS));
        }
        let (object, name) = member(own)?;
        let object = plain(object);
        if self.is_prop(object, "params") {
            return Some(self.ctx(&read("ctx.params", &name)));
        }
        if self.is_query(object) {
            return Some(self.field_of_query(expr, &name));
        }
        if self.is_prop(object, "req") || self.is_router(object) {
            return match name.as_str() {
                "url" | "asPath" => Some(self.ctx(ADDRESS)),
                "method" => Some(self.ctx("ctx.method")),
                _ => None,
            };
        }
        self.of_request(expr, object, &name)
    }

    /// The header or the cookie `name` that `expr` reads from the member `object` of the request.
    fn of_request(&mut self, expr: &Expr, object: &Expr, name: &str) -> Option<String> {
        let (request, of) = member(object)?;
        if !self.is_prop(plain(request), "req") {
            return None;
        }
        match of.as_str() {
            "cookies" => Some(self.ctx(&format!("ctx.cookies.get(\"{name}\")"))),
            "headers" => {
                let text = self.ctx(&format!("ctx.headers.get(\"{name}\") ?? undefined"));
                Some(self.apart(expr, text))
            }
            _ => None,
        }
    }

    /// The field `name` of the query, where Next.js also puts the parameters of the route.
    fn field_of_query(&mut self, expr: &Expr, name: &str) -> String {
        if self.has_param(name) {
            return self.ctx(&read("ctx.params", name));
        }
        let is_text = matches!(peeled(expr), Expr::TsAs(own) if is_string(&own.type_ann));
        let text = format!("{} ?? {}", self.query(name), if is_text { "\"\"" } else { "undefined" });
        self.apart(expr, text)
    }

    /// The parameter `name` of the route, which a pattern reads from the query.
    pub fn asked(&mut self, name: &str) -> Option<String> {
        (self.is_of_pages() && self.has_param(name)).then(|| self.ctx(&read("ctx.params", name)))
    }

    /// Whether the value of a variable is the query of the context.
    pub fn has_query(&self, value: &Expr) -> bool {
        self.is_of_pages() && self.is_query(plain(value))
    }

    /// Whether a statement only names the router, which a page of rt has in `ctx`.
    pub fn names_router(&mut self, stmt: &Stmt) -> bool {
        let Stmt::Decl(Decl::Var(var)) = stmt else { return false };
        let [declarator] = var.decls.as_slice() else { return false };
        let (Pat::Ident(name), Some(value)) = (&declarator.name, declarator.init.as_deref()) else { return false };
        let is_router = self.called(peeled(value)).is_some_and(|(own, _)| own == ROUTER) && self.kind == Kind::Page;
        if is_router {
            self.routers.insert(name.sym.to_string());
        }
        is_router
    }

    /// The statement for what a function of the data of a page returns.
    pub fn data_of(&mut self, value: &Expr) -> Option<String> {
        if !self.is_of_pages() || self.depth > 0 {
            return None;
        }
        let (made, why) = match self.kind {
            Kind::Loader => (self.props_of(value), RETURNED),
            Kind::Paths => (self.paths_of(value), PATHS),
            _ => return None,
        };
        if made.is_none() {
            self.stop(why);
        }
        made
    }

    fn props_of(&mut self, value: &Expr) -> Option<String> {
        let mut made = None;
        for (name, value) in &fields(value)? {
            match (name.as_str(), peeled(value)) {
                ("props", own) => made = Some(format!("return {};", self.rendered(copied(own)))),
                ("notFound", own) if is_true(own) => {
                    self.import(HTTP, "HttpError");
                    made = Some("throw new HttpError(404, \"Not Found\");".to_owned());
                }
                ("redirect", own) => made = Some(self.sent_to(own)?),
                ("revalidate", Expr::Lit(Lit::Num(own))) => {
                    self.seconds = Some(text_of(self.text, own).to_owned());
                }
                ("revalidate", Expr::Lit(Lit::Bool(own))) if !own.value => {}
                _ => return None,
            }
        }
        made
    }

    /// `redirect: { destination, permanent }`.
    fn sent_to(&mut self, value: &Expr) -> Option<String> {
        let given = fields(value)?;
        let of = |field: &str| given.iter().find(|(name, _)| name == field).map(|(_, value)| value);
        let status = match (of("statusCode"), of("permanent")) {
            (Some(status), _) => text_of(self.text, status).to_owned(),
            (None, Some(own)) if is_true(own) => "308".to_owned(),
            (None, _) => "307".to_owned(),
        };
        Some(format!("return {};", self.redirected(of("destination")?, &status)))
    }

    /// The list that `getStaticPaths` returns inside its object.
    fn paths_of(&mut self, value: &Expr) -> Option<String> {
        let given = fields(value)?;
        let (_, paths) = given.iter().find(|(name, _)| name == "paths")?;
        self.lists |= matches!(peeled(paths), Expr::Array(list) if list.elems.is_empty());
        Some(format!("return {};", self.rendered(paths)))
    }

    /// `{ params: value }`, where rt has only the value.
    pub fn address(&mut self, expr: &Expr) -> Option<String> {
        if self.kind != Kind::Paths {
            return None;
        }
        let given = fields(expr)?;
        let ([(name, value)], Expr::Object(_)) = (given.as_slice(), expr) else { return None };
        if name != "params" {
            return None;
        }
        self.lists = true;
        Some(self.rendered(value))
    }

    /// Converts the value of a function that is only an expression.
    pub fn whole_value(&mut self, value: &Expr) {
        let is_data = self.is_of_pages() && matches!(self.kind, Kind::Loader | Kind::Paths);
        if !is_data {
            return self.expr(value);
        }
        let made = self.data_of(value).unwrap_or_default();
        let Some(own) = made.strip_prefix("return ").and_then(|text| text.strip_suffix(';')) else {
            return self.stop(RETURNED);
        };
        let own = if own.starts_with('{') { format!("({own})") } else { own.to_owned() };
        self.edits.replace(range(value), own);
    }

    /// Notes the props of a page, which are its data in rt. `annotation` is the type of its variable.
    pub fn read_own(&mut self, func: &Func<'_>, annotation: Option<&TsTypeAnn>) {
        let param = match func.params.as_slice() {
            [] => return,
            [param] => *param,
            _ => return self.stop(WHOLE),
        };
        let own = match param {
            Pat::Ident(own) => own.type_ann.as_deref(),
            Pat::Object(own) => own.type_ann.as_deref(),
            _ => return self.stop(WHOLE),
        };
        let Some(data) = self.data.as_ref().map(|data| data.ty.clone()) else { return self.stop(PROPS) };
        let at = range(param);
        let end = own.map_or(at.end, |own| range(own).start);
        let pattern = self.text.get(at.start..end).unwrap_or_default().trim_end().to_owned();
        let ty = own.or(annotation).and_then(|own| self.type_of_props(&own.type_ann)).unwrap_or(data);
        self.given = Some((pattern, ty));
    }

    /// The type of the props that a type says; nothing when it is the one of the data.
    fn type_of_props(&self, ty: &TsType) -> Option<String> {
        if let TsType::TsTypeRef(own) = ty {
            match self.names.of_type(&own.type_name).as_str() {
                "next.InferGetServerSidePropsType" | "next.InferGetStaticPropsType" => return None,
                "next.NextPage" => {
                    let first = own.type_params.as_deref().and_then(|own| own.params.first());
                    return first.and_then(|first| self.type_of_props(first));
                }
                _ => {}
            }
        }
        Some(text_of(self.text, ty).to_owned())
    }

    /// Converts an element that says where Next.js puts the page or a part of the document.
    pub fn of_next(&mut self, element: &JSXElement, is_child: bool) -> bool {
        let JSXElementName::Ident(name) = &element.opening.name else { return false };
        let at = range(element);
        let children = if is_child { "{children}" } else { "children" };
        if self.prop_name("Component").is_some_and(|own| *own == *name.sym) {
            let is_page = match element.opening.attrs.as_slice() {
                [JSXAttrOrSpread::SpreadElement(own)] => self.is_prop(&own.expr, "pageProps"),
                _ => false,
            };
            if !is_page {
                self.stop(AROUND);
            }
            self.edits.replace(at, children);
            return true;
        }
        match self.names.package(&name.sym) {
            Some("next/document.Main") => self.edits.replace(at, children),
            Some("next/document.NextScript") if is_child => self.edits.remove(self.text, at),
            Some("next/document.Head") if element.opening.self_closing => {
                self.edits.replace(at, format!("<head>{HEAD}</head>"));
            }
            Some("next/document.Head") => {
                self.edits.replace(range(&element.opening), format!("<head>{HEAD}"));
                element.children.iter().for_each(|child| self.child(child));
                if let Some(closing) = &element.closing {
                    self.edits.replace(range(closing), "</head>");
                }
            }
            Some("next/head") => self.head(element, is_child),
            _ => return false,
        }
        true
    }

    /// `Head` of a page, whose title and `meta` rt has as components.
    fn head(&mut self, element: &JSXElement, is_child: bool) {
        let mut has_other = false;
        self.heads += 1;
        for child in &element.children {
            has_other |= match child {
                JSXElementChild::JSXText(_) => false,
                JSXElementChild::JSXElement(own) => !["title", "meta"].contains(&text_of(self.text, &own.opening.name)),
                _ => true,
            };
            self.child(child);
        }
        self.heads -= 1;
        if has_other {
            return self.import(UI, "Head");
        }
        let ends = [Some(range(&element.opening)), element.closing.as_ref().map(range)];
        for (at, tag) in ends.into_iter().zip(["<>", "</>"]) {
            match at {
                Some(at) if is_child => self.edits.remove(self.text, at),
                Some(at) => self.edits.replace(at, tag),
                None => {}
            }
        }
    }
}

pub fn is_string(ty: &TsType) -> bool {
    matches!(ty, TsType::TsKeywordType(own) if own.kind == TsKeywordTypeKind::TsStringKeyword)
}

impl Converter<'_> {
    /// Converts a part of a file of `pages/` that is no component and no function of its data.
    pub fn of_pages(&mut self, part: &Part<'_>) -> Result<Option<String>, Left> {
        if part.name.is_empty() && names(&self.read.text[part.at()]).any(|name| name == "getInitialProps") {
            return Err(INITIAL);
        }
        if self.place.role != Role::Route {
            return Ok(None);
        }
        if part.export == Export::Named && part.name == "config" {
            return Err(SETTING);
        }
        if part.is_default { self.endpoint(part).map(Some) } else { Ok(None) }
    }

    /// The handler of a file of `pages/api/` as a function for each method that it looks at.
    fn endpoint(&mut self, part: &Part<'_>) -> Result<String, Left> {
        let text = self.read.text;
        let source = match part.value {
            Value::Function(own) => Source::declared(own),
            Value::Arrow(own) => Some(Source::arrow(own)),
            Value::Expr(_) | Value::Other => None,
        };
        let params = self.place.params.as_deref();
        let own: Vec<String> = names(params.unwrap_or_default()).map(str::to_owned).collect();
        let dialect = Dialect { params: own, status: Some("307") };
        let made = handler::convert(text, &source.ok_or(HANDLER)?, handler::Kind::Handler, &dialect)?;
        let methods = methods(&text[part.at()]);
        let uses_ctx = names(&made.body).any(|name| name == "ctx");
        let of_ctx = params.map_or_else(|| "Ctx".to_owned(), |params| format!("Ctx<{params}>"));
        let list = if uses_ctx { format!("(ctx: {of_ctx})") } else { "()".to_owned() };
        let (word, returns) = if made.is_async { ("async ", "Promise<Response>") } else { ("", "Response") };
        let head = |name: &str| format!("{word}function {name}{list}: {returns} {}", made.body);
        let code = if let [method] = methods.as_slice() {
            format!("export {}", head(method))
        } else {
            let name = if part.name.is_empty() { "handler" } else { &part.name };
            let each: Vec<String> = methods.iter().map(|method| format!("export const {method} = {name};")).collect();
            format!("{}\n\n{}", head(name), each.join("\n"))
        };
        let mut imports = Imports::new();
        if uses_ctx {
            imports.entry(HTTP.to_owned()).or_default().insert("type Ctx".to_owned());
        }
        self.write(part, code, imports);
        self.without_default(part);
        let said: Vec<String> = methods.iter().map(|method| format!("`{method}`")).collect();
        Ok(format!("the handler, which is {} of `{}`", said.join(" and "), self.place.path))
    }

    /// Takes out the line that exports by default a part that is somewhere else.
    fn without_default(&mut self, part: &Part<'_>) {
        if part.export == Export::Default {
            return;
        }
        for item in &self.read.ast.body {
            if matches!(item, ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(_))) {
                self.edits.remove(self.read.text, range(item));
            }
        }
    }
}

/// The methods that a handler of `pages/api/` answers: those that it looks at, or the one that has what it reads.
fn methods(code: &str) -> Vec<&'static str> {
    let has = |word: &str| names(code).any(|name| name == word);
    if !has("method") {
        return vec![if has("body") { "POST" } else { "GET" }];
    }
    let is_said = |method: &&'static str| ['"', '\''].iter().any(|q| code.contains(&format!("{q}{method}{q}")));
    let own: Vec<&'static str> = METHODS.into_iter().filter(is_said).collect();
    if own.is_empty() { vec!["GET"] } else { own }
}
