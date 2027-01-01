//! A function of the old framework as one of rt: what it takes, and the state of its conversion. It is converted whole or not at
//! all, as those of Express.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, Expr, Function, MemberProp, ObjectPat, ObjectPatProp, Pat, PropName, Stmt, TsTypeAnn,
};
use rtc_syntax::walk::Visit;

use super::names::Names;
use super::values::{is_identifier, quoted};
use crate::edits::{Edits, range, text_of};
use crate::place::Imports;

/// Why a part stays as it was.
pub type Left = &'static str;

pub const WHOLE: Left = "it uses its parameters in a way that `ctx` does not have";
const PARAMETERS: Left = "its parameters are not the ones that the framework gives";
const TAKEN: Left = "it has something called `ctx`";
const ARGUMENTS: Left = "an action of rt takes one argument: put them in an object";
const SLOTS: Left = "the props of a layout keep their names in rt: `children`, and the one of each folder `@name`";

pub const HTTP: &str = "rt:http";
pub const UI: &str = "rt:ui";

/// What a function is for its framework.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A method of a `route.ts`.
    Route,
    /// The middleware.
    Step,
    Page,
    Layout,
    /// The `generateMetadata` of a page.
    Metadata,
    /// A function of a file `"use server"`.
    Action,
    /// The `loader` of a page or of a layout of Remix, which gives their data.
    Loader,
    /// The `getStaticPaths` of a page of Next.js.
    Paths,
    /// The `loader` and the `action` of a route without a page.
    Answer,
    /// The `action` of a page.
    Posted,
    /// Any other code.
    Other,
}

/// The second parameter of a route, or the props of a page.
#[derive(Debug, Default)]
enum Props {
    #[default]
    None,
    /// The name of each one.
    Fields(HashMap<String, String>),
    /// The name of the object with all.
    Whole(String),
}

/// What a `loader` of Remix gives.
#[derive(Clone, Debug)]
pub struct Data {
    /// Its type.
    pub ty: String,
    /// Whether the function gets `ctx`.
    pub reads: bool,
}

/// How a component has the data of its `loader`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gets {
    Nothing,
    /// As its prop `data`.
    Prop,
    /// As that prop, which has the name that its own variable had.
    Variable,
    /// It calls the `loader` and waits.
    Waited,
}

/// The parts of a function that the conversion changes.
pub struct Func<'a> {
    pub params: Vec<&'a Pat>,
    pub returns: Option<&'a TsTypeAnn>,
    pub body: &'a [Stmt],
    /// The value of a function that is only an expression.
    pub value: Option<&'a Expr>,
    pub is_async: bool,
    /// The parameters, with their brackets.
    pub list: Range<usize>,
}

impl<'a> Func<'a> {
    /// The function of a declaration that starts at `start`.
    pub fn declared(text: &str, function: &'a Function, start: usize) -> Option<Self> {
        let params: Vec<&Pat> = function.params.iter().map(|param| &param.pat).collect();
        Some(Self {
            list: list(text, &params, start)?,
            params,
            returns: function.return_type.as_deref(),
            body: &function.body.as_ref()?.stmts,
            value: None,
            is_async: function.is_async,
        })
    }

    pub fn arrow(text: &str, arrow: &'a ArrowExpr) -> Option<Self> {
        let params: Vec<&Pat> = arrow.params.iter().collect();
        let (body, value) = match arrow.body.as_ref() {
            ArrowFunctionBody::FunctionBody(body) => (body.stmts.as_slice(), None),
            ArrowFunctionBody::Expr(value) => (&[] as &[Stmt], Some(value.as_ref())),
        };
        let list = list(text, &params, range(arrow).start)?;
        Some(Self { list, params, returns: arrow.return_type.as_deref(), body, value, is_async: arrow.is_async })
    }
}

/// The place of the parameters of the function that starts at `start`, with their brackets when they have them.
fn list(text: &str, params: &[&Pat], start: usize) -> Option<Range<usize>> {
    let (Some(first), Some(last)) = (params.first(), params.last()) else {
        let open = start + text.get(start..)?.find('(')?;
        return Some(open..open + text.get(open..)?.find(')')? + 1);
    };
    let (first, last) = (range(*first), range(*last));
    let before = text.get(..first.start)?.trim_end();
    if !before.ends_with('(') {
        return Some(first.start..last.end);
    }
    Some(before.len() - 1..last.end + text.get(last.end..)?.find(')')? + 1)
}

/// The conversion of a part of a file.
pub struct Code<'t> {
    pub text: &'t str,
    pub names: &'t Names,
    /// The names of the actions that the file imports.
    pub actions: &'t HashSet<String>,
    pub kind: Kind,
    request: Option<String>,
    props: Props,
    /// The name of the `FormData` of an action.
    pub form: Option<String>,
    /// The fields that it reads from it.
    pub fields: BTreeSet<String>,
    /// The variables that hold the cookies.
    pub stores: HashSet<String>,
    /// The values of the state of an island, which are functions in rt.
    pub state: HashSet<String>,
    /// The variables that hold the router of the browser.
    pub routers: HashSet<String>,
    pub uses_ctx: bool,
    /// What the `loader` of the file gives, when it is converted.
    pub data: Option<Data>,
    pub gets: Gets,
    /// The elements in the place of `<Links />`.
    pub links: Vec<String>,
    /// Whether it says a name that only a browser has, if nothing in the file declares it.
    pub browser: Option<String>,
    /// The names whose declaration is not there any more.
    pub freed: HashSet<String>,
    /// The type of the parameters of the route.
    pub route: Option<String>,
    /// The props of a page of the Pages Router, which are its data: how it names them, and their type.
    pub given: Option<(String, String)>,
    /// How long a page of `getStaticProps` is right.
    pub seconds: Option<String>,
    /// Whether `getStaticPaths` says there the parameters of each address.
    pub lists: bool,
    /// How many `Head` of `next/head` are around.
    pub heads: usize,
    pub waits: bool,
    /// How many functions are around, inside the one that is converted.
    pub depth: usize,
    pub edits: Edits,
    pub imports: Imports,
    pub left: Option<Left>,
}

impl<'t> Code<'t> {
    pub fn new(text: &'t str, names: &'t Names, actions: &'t HashSet<String>, kind: Kind) -> Self {
        Self {
            text,
            names,
            actions,
            kind,
            request: None,
            props: Props::None,
            form: None,
            fields: BTreeSet::new(),
            stores: HashSet::new(),
            state: HashSet::new(),
            routers: HashSet::new(),
            uses_ctx: false,
            data: None,
            gets: Gets::Nothing,
            links: Vec::new(),
            browser: None,
            freed: HashSet::new(),
            route: None,
            given: None,
            seconds: None,
            lists: false,
            heads: 0,
            waits: false,
            depth: 0,
            edits: Edits::default(),
            imports: Imports::new(),
            left: None,
        }
    }

    pub fn stop(&mut self, why: Left) {
        self.left.get_or_insert(why);
    }

    pub fn import(&mut self, module: &str, name: &str) {
        self.imports.entry(module.to_owned()).or_default().insert(name.to_owned());
    }

    /// A text of `ctx`, which only some functions get.
    pub fn ctx(&mut self, text: &str) -> String {
        if self.kind == Kind::Other {
            self.stop("it reads the request, which only a route, a page and an action get: give it `ctx`");
        }
        self.uses_ctx = true;
        text.to_owned()
    }

    /// An expression with its changes made.
    pub fn rendered(&mut self, expr: &Expr) -> String {
        let around = std::mem::take(&mut self.edits);
        self.expr(expr);
        let own = std::mem::replace(&mut self.edits, around);
        own.made(self.text, range(expr)).unwrap_or_else(|| {
            self.stop(WHOLE);
            String::new()
        })
    }

    pub fn is_request(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Ident(name) if self.request.as_deref() == Some(&*name.sym))
    }

    pub fn is_form(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Ident(name) if self.form.as_deref() == Some(&*name.sym))
    }

    /// Whether `expr` is the prop `field`, such as `params`.
    pub fn is_prop(&self, expr: &Expr, field: &str) -> bool {
        match (&self.props, expr) {
            (Props::Fields(fields), Expr::Ident(name)) => fields.get(field).is_some_and(|own| **own == *name.sym),
            (Props::Whole(object), Expr::Member(member)) => {
                matches!(member.obj.as_ref(), Expr::Ident(name) if **object == *name.sym)
                    && matches!(&member.prop, MemberProp::Ident(name) if &*name.sym == field)
            }
            _ => false,
        }
    }

    /// The name that the prop `field` has in the function.
    pub fn prop_name(&self, field: &str) -> Option<&str> {
        if let Props::Fields(fields) = &self.props { fields.get(field).map(String::as_str) } else { None }
    }

    /// Whether `expr` is all the props together.
    pub fn is_props(&self, expr: &Expr) -> bool {
        matches!((&self.props, expr), (Props::Whole(object), Expr::Ident(name)) if **object == *name.sym)
    }

    /// Converts a function whose route has parameters of the type `params`. Its parameters change with its body.
    pub fn convert(&mut self, func: &Func<'_>, params: Option<&str>) {
        self.waits = func.is_async;
        self.route = params.map(str::to_owned);
        self.read(func);
        if self.left.is_some() {
            return;
        }
        let mut names = crate::source::names(self.text.get(func.list.start..end(func)).unwrap_or_default());
        // The context of a page of Next.js has that name by custom, and each use of it changes.
        let is_own = matches!(&self.props, Props::Whole(name) if name == "ctx");
        if self.kind != Kind::Other && !is_own && names.any(|name| name == "ctx") {
            return self.stop(TAKEN);
        }
        func.body.iter().for_each(|stmt| self.stmt(stmt));
        if let Some(value) = func.value {
            self.whole_value(value);
        }
        self.check_data(func);
        self.signature(func, params);
    }

    /// Notes the names of the parameters.
    pub fn read(&mut self, func: &Func<'_>) {
        match (self.kind, func.params.as_slice()) {
            (Kind::Other, _) | (_, []) => {}
            (Kind::Page, _) if self.is_of_pages() => {}
            (Kind::Loader | Kind::Layout, [context]) if self.is_of_pages() => self.read_context(context),
            (Kind::Route, [request]) | (Kind::Step, [request] | [request, _]) => self.read_request(request),
            (Kind::Route, [request, context]) => {
                self.read_request(request);
                self.read_props(context, &["params"]);
            }
            (Kind::Page | Kind::Metadata, [props]) => self.read_props(props, &["params", "searchParams"]),
            (Kind::Layout, [props]) => self.read_props(props, &["children", "params"]),
            (Kind::Action, [input]) => self.read_input(input),
            (Kind::Loader | Kind::Answer | Kind::Posted, [args]) => self.read_args(args),
            (Kind::Action, _) => self.stop(ARGUMENTS),
            _ => self.stop(PARAMETERS),
        }
    }

    fn read_request(&mut self, param: &Pat) {
        match param {
            Pat::Ident(name) => self.request = Some(name.sym.to_string()),
            _ => self.stop(PARAMETERS),
        }
    }

    pub fn read_props(&mut self, param: &Pat, known: &[&str]) {
        self.props = match param {
            Pat::Ident(name) if self.kind != Kind::Layout => Props::Whole(name.sym.to_string()),
            Pat::Object(object) => match fields(object) {
                Some(fields) if fields.keys().all(|field| known.contains(&field.as_str())) => Props::Fields(fields),
                Some(fields) if self.kind == Kind::Layout && !self.is_of_pages() => {
                    let is_right = |(field, name): (&String, &String)| known.contains(&field.as_str()) || field == name;
                    if !fields.iter().all(is_right) {
                        return self.stop(SLOTS);
                    }
                    Props::Fields(fields)
                }
                _ => return self.stop(PARAMETERS),
            },
            _ => return self.stop(PARAMETERS),
        };
    }

    /// The parameter of a `loader` or of an `action` of Remix.
    fn read_args(&mut self, param: &Pat) {
        let own = if let Pat::Object(object) = param { fields(object) } else { None };
        match own {
            Some(own) if own.keys().all(|field| ["request", "params"].contains(&field.as_str())) => {
                self.request = own.get("request").cloned();
                self.props = Props::Fields(own);
            }
            _ => self.stop(PARAMETERS),
        }
    }

    fn read_input(&mut self, param: &Pat) {
        let Pat::Ident(name) = param else { return };
        let is_form = name.type_ann.as_ref().is_some_and(|own| text_of(self.text, &own.type_ann) == "FormData");
        self.form = is_form.then(|| name.sym.to_string());
    }

    /// Writes the parameters of rt, and what the function returns when it does not say it.
    pub fn signature(&mut self, func: &Func<'_>, params: Option<&str>) {
        let of_ctx = params.map_or_else(|| "Ctx".to_owned(), |params| format!("Ctx<{params}>"));
        let list = match (self.kind, self.uses_ctx) {
            (Kind::Other, _) => {
                func.params.iter().for_each(|param| self.pat(param));
                return self.returned(func);
            }
            (Kind::Step, true) => "(ctx: Ctx, next: () => Promise<Response>)".to_owned(),
            (Kind::Step, false) => "(_: Ctx, next: () => Promise<Response>)".to_owned(),
            (Kind::Page, uses) if uses || self.given.is_some() || self.gets != Gets::Nothing => {
                self.page(uses.then_some(of_ctx.as_str()))
            }
            (Kind::Layout, uses) => self.layout(uses.then_some(of_ctx.as_str())),
            (Kind::Action, uses) => self.action(func, if uses { "ctx" } else { "_" }),
            (_, true) => format!("(ctx: {of_ctx})"),
            (_, false) => "()".to_owned(),
        };
        if self.uses_ctx || matches!(self.kind, Kind::Step | Kind::Action) {
            self.import(HTTP, "type Ctx");
        }
        if matches!(self.kind, Kind::Page | Kind::Layout) {
            self.import(UI, "type JSX");
        }
        let returns = match (self.kind, func.returns) {
            (Kind::Page | Kind::Layout, None) => self.promised(func, "JSX.Element"),
            (Kind::Route | Kind::Step, None) => self.promised(func, "Response"),
            (Kind::Paths, _) => self.promised(func, &format!("{}[]", params.unwrap_or("object"))),
            _ => String::new(),
        };
        self.edits.replace(func.list.clone(), format!("{list}{returns}"));
        match func.returns {
            Some(own) if self.is_of_pages() && matches!(self.kind, Kind::Loader | Kind::Paths) => {
                self.edits.replace(range(own), "");
            }
            _ => self.returned(func),
        }
    }

    /// The props of a page: its data, and `ctx` with the type `of_ctx`, those that it uses.
    fn page(&self, of_ctx: Option<&str>) -> String {
        let data = match &self.given {
            Some((pattern, ty)) if pattern == "data" => Some(("data".to_owned(), ty.as_str())),
            Some((pattern, ty)) => Some((format!("data: {pattern}"), ty.as_str())),
            None => self
                .data
                .as_ref()
                .filter(|_| self.gets != Gets::Nothing)
                .map(|data| ("data".to_owned(), data.ty.as_str())),
        };
        let types = [data.as_ref().map(|(_, ty)| format!("data: {ty}")), of_ctx.map(|ty| format!("ctx: {ty}"))];
        let types: Vec<String> = types.into_iter().flatten().collect();
        let names: Vec<String> =
            data.map(|(name, _)| name).into_iter().chain(of_ctx.map(|_| "ctx".to_owned())).collect();
        format!("({{ {} }}: {{ {} }})", names.join(", "), types.join("; "))
    }

    /// The props of a layout: `children`, its slots, and `ctx` with the type `of_ctx` when it uses it.
    fn layout(&self, of_ctx: Option<&str>) -> String {
        let mut names = vec!["children"];
        if let (Props::Fields(fields), false) = (&self.props, self.is_of_pages()) {
            names.extend(fields.keys().map(String::as_str).filter(|name| !["children", "params"].contains(name)));
        }
        names[1..].sort_unstable();
        let mut types: Vec<String> = names.iter().map(|name| format!("{name}: JSX.Element")).collect();
        if let Some(of_ctx) = of_ctx {
            names.push("ctx");
            types.push(format!("ctx: {of_ctx}"));
        }
        format!("({{ {} }}: {{ {} }})", names.join(", "), types.join("; "))
    }

    /// The type written after the parameters.
    fn promised(&self, func: &Func<'_>, ty: &str) -> String {
        let is_async = func.is_async || self.gets == Gets::Waited || self.kind == Kind::Step;
        if is_async { format!(": Promise<{ty}>") } else { format!(": {ty}") }
    }

    fn returned(&mut self, func: &Func<'_>) {
        if let Some(returns) = func.returns {
            self.ts_type(&returns.type_ann);
        }
    }

    /// The parameters of an action.
    fn action(&mut self, func: &Func<'_>, ctx: &str) -> String {
        let input = match func.params.first() {
            None => String::new(),
            Some(_) if self.form.is_some() => {
                let named = |field: &String| if is_identifier(field) { field.clone() } else { quoted(field) };
                let fields: Vec<String> = self.fields.iter().map(|field| format!("{}: string", named(field))).collect();
                format!(", input: {{ {} }}", fields.join("; "))
            }
            Some(param) => {
                let around = std::mem::take(&mut self.edits);
                self.pat(param);
                let own = std::mem::replace(&mut self.edits, around);
                format!(", {}", own.made(self.text, range(*param)).unwrap_or_default())
            }
        };
        format!("({ctx}: Ctx{input})")
    }
}

/// Where the body of a function ends.
fn end(func: &Func<'_>) -> usize {
    let last = func.body.last().map(|stmt| range(stmt).end);
    last.or_else(|| func.value.map(|value| range(value).end)).unwrap_or(func.list.end)
}

/// The name that each property has in a pattern; nothing when one is not only a name.
fn fields(object: &ObjectPat) -> Option<HashMap<String, String>> {
    let of = |prop: &ObjectPatProp| match prop {
        ObjectPatProp::Assign(own) if own.value.is_none() => Some((own.key.sym.to_string(), own.key.sym.to_string())),
        ObjectPatProp::KeyValue(own) => match (&own.key, own.value.as_ref()) {
            (PropName::Ident(key), Pat::Ident(name)) => Some((key.sym.to_string(), name.sym.to_string())),
            _ => None,
        },
        _ => None,
    };
    object.props.iter().map(of).collect()
}
