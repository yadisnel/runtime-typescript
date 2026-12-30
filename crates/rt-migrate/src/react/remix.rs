//! What only Remix has: the functions that its packages give, and the parts of a route besides its component.

use rtc_swc::ast::{Expr, Lit, ObjectLit, ObjectPatProp, Pat, Prop, PropName, PropOrSpread, Stmt, VarDecl};

use super::convert::Converter;
use super::island::times_declared;
use super::names::Style;
use super::parts::{Export, Part};
use super::places::Role;
use super::server::{Code, Func, Gets, HTTP, Kind, Left, WHOLE};
use super::values::{arguments, member, peeled};
use crate::edits::{range, text_of};
use crate::place::Imports;

const PACKAGES: &str = "@remix-run/";

const DATA: Left = "only the page and the layout of the `loader` get its data: give them to this component as a prop";
const NO_DATA: Left = "its `loader` is not converted";
const NAMED: Left = "it has something else called `data`";
const HEAD: Left = "the `loader` of a page gives only its data in rt, without a status or headers";
const RETURNED: Left = "it is the function of the route that returns a redirect in rt";
const THROWN: Left = "rt throws an `HttpError` with a status and a text";
const POSTED: Left = "what an action gives to its page goes through `formAction` in rt";
const METHODS: Left = "it is for several methods: write a function with the name of each one";
const AROUND: Left = "a layout of rt has no `loader` that answers with a redirect: do it in a `middleware.ts`";
const META: Left = "`metadata` of rt has a field for each thing, and no list of elements";
const META_DATA: Left =
    "`generateMetadata` of rt gets only `ctx`: read there what it needs, or write a `<Title>` in the page";
const LINKS: Left = "rt has no `links`: import the style sheets, and write the other ones in the head of the layout";
const SETTING: Left = "rt has no such function of a route";
const ERROR: Left = "write an `_error.tsx`, which gets the error and `ctx`";

/// The fields of `openGraph` that have the name of their element.
const OF_GRAPH: [&str; 3] = ["title", "description", "url"];

/// What a name of a package of Remix is there, as `json` for `@remix-run/node.json`.
fn own(name: &str) -> Option<&str> {
    name.strip_prefix(PACKAGES)?.split_once('.').map(|(_, own)| own)
}

/// The text of the reason that a status has when nobody gives one.
fn reason(status: &str) -> &'static str {
    match status {
        "400" => "Bad Request",
        "401" => "Unauthorized",
        "403" => "Forbidden",
        "404" => "Not Found",
        "409" => "Conflict",
        "429" => "Too Many Requests",
        "500" => "Internal Server Error",
        _ => "",
    }
}

/// The properties of an object with plain names; nothing when it has another thing.
fn properties(expr: &Expr) -> Option<Vec<(String, &Expr)>> {
    let Expr::Object(ObjectLit { props, .. }) = peeled(expr) else { return None };
    props.iter().map(property).collect()
}

fn property(prop: &PropOrSpread) -> Option<(String, &Expr)> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    let Prop::KeyValue(own) = prop.as_ref() else { return None };
    let name = match &own.key {
        PropName::Ident(name) => name.sym.to_string(),
        PropName::Str(name) => name.value.to_string_lossy().into_owned(),
        _ => return None,
    };
    Some((name, own.value.as_ref()))
}

/// The objects in the list that a function only returns.
fn listed<'a>(func: &Func<'a>) -> Option<Vec<&'a Expr>> {
    let value = match (func.value, func.body) {
        (Some(value), _) => value,
        (None, [Stmt::Return(own)]) => own.arg.as_deref()?,
        _ => return None,
    };
    let Expr::Array(list) = peeled(value) else { return None };
    list.elems.iter().map(|item| item.as_ref().filter(|item| item.spread.is_none()).map(|item| &*item.expr)).collect()
}

fn literal(expr: &Expr) -> Option<String> {
    if let Expr::Lit(Lit::Str(text)) = peeled(expr) { Some(text.value.to_string_lossy().into_owned()) } else { None }
}

impl Code<'_> {
    /// A call of a function of Remix.
    pub fn of_remix(&mut self, expr: &Expr) -> Option<String> {
        let (name, call) = self.called(expr)?;
        let given = arguments(call)?;
        let is_shown = matches!(self.kind, Kind::Page | Kind::Layout);
        match (own(&name)?, given.as_slice()) {
            ("useLoaderData", []) => self.loaded(),
            ("useParams", []) if is_shown => Some(self.ctx("ctx.params")),
            ("useLocation", []) if is_shown => Some(self.ctx("ctx.url")),
            ("json" | "data", [value]) => self.given(expr, value, None),
            ("json" | "data", [value, init]) => self.given(expr, value, Some(init)),
            ("redirect" | "redirectDocument", [to, rest @ ..]) if rest.len() < 2 && self.answers() => {
                self.sent(to, rest.first().copied())
            }
            ("redirect" | "redirectDocument", _) => {
                self.stop(RETURNED);
                None
            }
            _ => None,
        }
    }

    /// The data of the `loader`, which a page has as a prop and a layout asks for.
    fn loaded(&mut self) -> Option<String> {
        if !matches!(self.kind, Kind::Page | Kind::Layout) {
            self.stop(DATA);
        } else if self.data.is_none() {
            self.stop(NO_DATA);
        } else if self.kind == Kind::Page {
            // Its variable goes first.
            self.gets = if self.gets == Gets::Nothing { Gets::Prop } else { self.gets };
            return Some("data".to_owned());
        } else {
            self.gets = Gets::Waited;
            let given = if self.data.as_ref().is_some_and(|data| data.reads) { self.ctx("ctx") } else { String::new() };
            return Some(format!("await loader({given})"));
        }
        None
    }

    /// Stops when the function has something else with the name of its prop.
    pub fn check_data(&mut self, func: &Func<'_>) {
        let known = match self.gets {
            Gets::Prop => 0,
            Gets::Variable => 1,
            Gets::Nothing | Gets::Waited => return,
        };
        if times_declared(func, "data") > known {
            self.stop(NAMED);
        }
    }

    /// Whether a statement says what rt knows already: the name of the data of a page, and that a parameter is there.
    pub fn is_known(&mut self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Expr(checked) => self.called(peeled(&checked.expr)).is_some_and(|(name, call)| {
                let first = arguments(call).and_then(|given| given.first().copied());
                let of = first.and_then(|first| member(peeled(first)));
                name == "tiny-invariant" && of.is_some_and(|(object, _)| self.is_prop(object, "params"))
            }),
            Stmt::Decl(rtc_swc::ast::Decl::Var(var)) if self.kind == Kind::Page => {
                let [declarator] = var.decls.as_slice() else { return false };
                let is_data = matches!(&declarator.name, Pat::Ident(name) if &*name.sym == "data");
                let calls = |value: &Expr| {
                    self.called(peeled(value)).is_some_and(|(name, _)| own(&name) == Some("useLoaderData"))
                };
                if !is_data || !declarator.init.as_deref().is_some_and(calls) {
                    return false;
                }
                let is_there = self.loaded().is_some();
                self.gets = if is_there { Gets::Variable } else { Gets::Nothing };
                is_there
            }
            _ => false,
        }
    }

    /// `json(value, init)`, which is an answer or the data of a page.
    fn given(&mut self, expr: &Expr, value: &Expr, init: Option<&Expr>) -> Option<String> {
        if self.kind == Kind::Loader {
            if init.is_some() {
                self.stop(HEAD);
                return None;
            }
            let text = self.rendered(value);
            let is_body = self.text[..range(expr).start].trim_end().ends_with("=>");
            return Some(if is_body && text.starts_with('{') { format!("({text})") } else { text });
        }
        let own = if self.kind == Kind::Other { "Response".to_owned() } else { self.ctx("ctx") };
        let value = self.rendered(value);
        let init = match init.map(peeled) {
            None => String::new(),
            Some(Expr::Lit(Lit::Num(status))) => format!(", {{ status: {} }}", text_of(self.text, status)),
            Some(init) => format!(", {}", self.rendered(init)),
        };
        Some(format!("{own}.json({value}{init})"))
    }

    /// `redirect(to, init)`.
    fn sent(&mut self, to: &Expr, init: Option<&Expr>) -> Option<String> {
        let status = match init.map(peeled) {
            None => None,
            Some(own @ Expr::Lit(Lit::Num(_))) => Some(text_of(self.text, own)),
            Some(own) => match properties(own).as_deref() {
                Some([(name, value)]) if name == "status" => Some(text_of(self.text, *value)),
                _ => {
                    self.stop(WHOLE);
                    return None;
                }
            },
        };
        let to = self.rendered(to);
        let status = status.map(|status| format!(", {status}")).unwrap_or_default();
        Some(self.ctx(&format!("ctx.redirect({to}{status})")))
    }

    /// What an action with a page returns. Only a redirect goes to the browser; the data are for the page.
    pub fn posted(&mut self, value: &Expr) -> Option<String> {
        if self.kind != Kind::Posted || self.depth > 0 {
            return None;
        }
        match peeled(value) {
            Expr::New(_) => None,
            Expr::Lit(Lit::Null(_)) => Some(format!("return {};", self.ctx("ctx.redirect(ctx.url, 303)"))),
            own if self.called(own).is_some_and(|(name, _)| self::own(&name) == Some("redirect")) => None,
            _ => {
                self.stop(POSTED);
                None
            }
        }
    }

    /// `throw value`, where Remix takes an answer.
    pub fn thrown(&mut self, value: &Expr) -> Option<String> {
        let value = peeled(value);
        let (given, is_text) = match value {
            Expr::New(new) if matches!(new.callee.as_ref(), Expr::Ident(name) if &*name.sym == "Response") => {
                let given: Option<Vec<&Expr>> =
                    new.args.iter().flatten().map(|arg| arg.spread.is_none().then_some(arg.expr.as_ref())).collect();
                (given?, true)
            }
            _ => {
                let (name, call) = self.called(value)?;
                match own(&name)? {
                    "json" | "data" => (arguments(call)?, false),
                    "redirect" | "redirectDocument" if self.answers() => {
                        return Some(format!("return {};", self.of_remix(value)?));
                    }
                    _ => return None,
                }
            }
        };
        let made = self.error(&given, is_text);
        if made.is_none() {
            self.stop(THROWN);
        }
        made
    }

    /// The `HttpError` for an answer with those arguments.
    fn error(&mut self, given: &[&Expr], is_text: bool) -> Option<String> {
        let (body, init) = match given {
            [body, init] => (peeled(body), peeled(init)),
            _ => return None,
        };
        let (status, said) = match init {
            Expr::Lit(Lit::Num(_)) if !is_text => (text_of(self.text, init), None),
            _ => {
                let fields = properties(init)?;
                if fields.iter().any(|(name, _)| !["status", "statusText"].contains(&name.as_str())) {
                    return None;
                }
                let of = |field: &str| fields.iter().find(|(name, _)| name == field).map(|(_, value)| *value);
                (text_of(self.text, of("status")?), of("statusText"))
            }
        };
        let message = match body {
            Expr::Lit(Lit::Str(_)) | Expr::Tpl(_) => self.rendered(body),
            Expr::Lit(Lit::Null(_)) => {
                said.map_or_else(|| format!("\"{}\"", reason(status)), |said| self.rendered(said))
            }
            _ => return None,
        };
        self.import(HTTP, "HttpError");
        Some(format!("throw new HttpError({status}, {message});"))
    }

    /// `const [query] = useSearchParams()`.
    pub fn search(&mut self, var: &VarDecl) -> Option<String> {
        let [declarator] = var.decls.as_slice() else { return None };
        let (name, _) = self.called(peeled(declarator.init.as_deref()?))?;
        if own(&name) != Some("useSearchParams") || !matches!(self.kind, Kind::Page | Kind::Layout) {
            return None;
        }
        let Pat::Array(pair) = &declarator.name else { return None };
        let [Some(Pat::Ident(own))] = pair.elems.as_slice() else { return None };
        Some(format!("const {} = {};", own.sym, self.ctx("ctx.url.searchParams")))
    }

    /// The fields of `metadata` for the list of elements that a `meta` gives.
    fn fields_of(&mut self, func: &Func<'_>) -> Result<Vec<String>, Left> {
        let (mut fields, mut graph) = (Vec::new(), Vec::new());
        for one in listed(func).ok_or(META)? {
            let given = properties(one).ok_or(META)?;
            let field = |name: &str| given.iter().find(|(own, _)| own == name).map(|(_, value)| *value);
            let kind = field("name").or_else(|| field("property")).map(|kind| literal(kind).ok_or(META)).transpose()?;
            match (kind.as_deref(), field("title"), field("content")) {
                (None, Some(title), None) if given.len() == 1 => {
                    fields.push(format!("title: {}", self.rendered(title)));
                }
                (Some("description"), None, Some(text)) => fields.push(format!("description: {}", self.rendered(text))),
                (Some(name), None, Some(text)) => {
                    let name = name.strip_prefix("og:").filter(|name| OF_GRAPH.contains(name)).ok_or(META)?;
                    graph.push(format!("{name}: {}", self.rendered(text)));
                }
                _ => return Err(META),
            }
        }
        if let Some(why) = self.left {
            return Err(why);
        }
        if !graph.is_empty() {
            fields.push(format!("openGraph: {{ {} }}", graph.join(", ")));
        }
        Ok(fields)
    }

    /// Whether an `action` looks at the method of the request, since it is called for each one of them.
    pub fn check_method(&mut self, func: &Func<'_>) {
        let body = func.body.first().zip(func.body.last());
        let text = body.and_then(|(first, last)| self.text.get(range(first).start..range(last).end));
        let mut names = crate::source::names(text.unwrap_or_default());
        if names.any(|name| name == "method") {
            self.stop(METHODS);
        }
    }
}

impl Converter<'_> {
    /// Converts a part of a route that is no component and no function of its request.
    pub fn of_route(&mut self, part: &Part<'_>) -> Result<Option<String>, Left> {
        if part.export != Export::Named {
            return Ok(None);
        }
        match part.name.as_str() {
            "meta" => self.meta(part).map(Some),
            "links" => self.linked(part).map(Some),
            "ErrorBoundary" => Err(ERROR),
            "headers" | "shouldRevalidate" | "clientLoader" | "clientAction" | "HydrateFallback" | "handle" => {
                Err(SETTING)
            }
            _ => Ok(None),
        }
    }

    /// The type of what the `loader` of the file gives to its page.
    pub fn loaded(&self, part: &Part<'_>) -> Result<String, Left> {
        let mut words = crate::source::names(&self.read.text[part.at()]);
        let is_answer = |name: &str| {
            name == "Response"
                || name == "redirect" && self.names.style == Style::Pages
                || self.names.package(name).and_then(own) == Some("redirect")
        };
        let data = "Awaited<ReturnType<typeof loader>>";
        match (words.any(is_answer), self.place.role) {
            (true, Role::Layout) => Err(AROUND),
            (true, _) => Ok(format!("Exclude<{data}, Response>")),
            (false, _) => Ok(data.to_owned()),
        }
    }

    /// `meta` as `metadata`, or as `generateMetadata` when it reads the parameters.
    fn meta(&mut self, part: &Part<'_>) -> Result<String, Left> {
        let func = part.function(self.read.text).ok_or(META)?;
        if let [Pat::Object(object)] = func.params.as_slice() {
            let is_params =
                |prop: &ObjectPatProp| matches!(prop, ObjectPatProp::Assign(own) if &*own.key.sym == "params");
            if !object.props.iter().all(is_params) {
                return Err(META_DATA);
            }
        } else if !func.params.is_empty() {
            return Err(META_DATA);
        }
        let mut code = Code::new(self.read.text, self.names, &self.actions, Kind::Metadata);
        code.read(&func);
        let fields = code.fields_of(&func)?;
        let mut imports = Imports::new();
        let of_http = imports.entry(HTTP.to_owned()).or_default();
        of_http.insert("type Metadata".to_owned());
        let params = self.place.params.as_deref().map(|own| format!("<{own}>")).unwrap_or_default();
        let text = if code.uses_ctx {
            of_http.insert("type Ctx".to_owned());
            let fields = fields.join(",\n    ");
            format!(
                "export async function generateMetadata(ctx: Ctx{params}): Promise<Metadata> {{\n  return {{\n    {fields},\n  }};\n}}"
            )
        } else {
            format!("export const metadata: Metadata = {{\n  {},\n}};", fields.join(",\n  "))
        };
        let name = if code.uses_ctx { "generateMetadata" } else { "metadata" };
        self.write(part, text, imports);
        Ok(format!("`meta`, as `{name}`"))
    }

    /// `links`: an import for each style sheet, and the elements in the place of `<Links />`.
    fn linked(&mut self, part: &Part<'_>) -> Result<String, Left> {
        let func = part.function(self.read.text).filter(|func| func.params.is_empty()).ok_or(LINKS)?;
        let (mut sheets, mut links) = (Vec::new(), Vec::new());
        for one in listed(&func).ok_or(LINKS)? {
            let given = properties(one).ok_or(LINKS)?;
            let is_sheet =
                given.iter().any(|(name, value)| name == "rel" && literal(value).as_deref() == Some("stylesheet"));
            let sheet = given.iter().find_map(|(name, value)| match value {
                Expr::Ident(own) if name == "href" => self.names.sheets.get(&*own.sym),
                _ => None,
            });
            let sheet = sheet.filter(|at| self.names.assets.iter().any(|(own, _)| own.start == at.end));
            if let Some(at) = sheet.filter(|_| is_sheet && given.len() == 2) {
                sheets.push(at.clone());
                continue;
            }
            let attribute = |(name, value): &(String, &Expr)| Some(format!(" {name}=\"{}\"", literal(value)?));
            let own: String = given.iter().map(attribute).collect::<Option<String>>().ok_or(LINKS)?;
            links.push(format!("<link{own} />"));
        }
        if !links.is_empty() && !self.has_links() {
            return Err(LINKS);
        }
        for at in sheets {
            self.edits.replace(at, "import ");
        }
        self.edits.remove(self.read.text, part.at());
        self.links = links;
        Ok("`links`, as imports and elements".to_owned())
    }

    /// Whether the file has a `<Links />`.
    fn has_links(&self) -> bool {
        let words = crate::source::names(self.read.text);
        // The first time is in its import.
        words.filter(|name| self.names.package(name).and_then(own) == Some("Links")).nth(1).is_some()
    }
}
