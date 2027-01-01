//! What each route and each middleware of an Express project becomes, going from the application through the routers
//! that it mounts.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use rtc_swc::ast::{ArrowFunctionBody, CallExpr, Callee, Expr, Lit, Prop, PropName, PropOrSpread, Stmt};

use super::handler::{Dialect, Handler, Kind, Left, Source, convert};
use super::modules::{Facts, Use, declared};
use super::paths::{folder, joined, route};
use crate::edits::{Edits, range, text_of};
use crate::place::{Imports, specifier};
use crate::react::values::method;
use crate::report::Report;
use crate::source::{Read, names};

const HTTP: &str = "rt:http";
/// `Response` in what is written here, until the import of the one of Express is gone.
pub const RESPONSE: &str = "Response$rt";
const AT_START: Left = "it runs code when it listens: put it in `src/main.ts`, which runs at the start";
const ADDRESS: Left = "its address goes in `[server] hostname` of `rt.toml`";
const BODIES: Left = "`[limits] body` of `rt.toml` is the size of a body, and the other options are not in rt";
const SIGNED: Left = "rt does not sign the cookies of a request";
const MOUNTED: Left = "`req.path` and `req.url` start after the path of its router, and `ctx.url` has the whole one";
/// What `req.path` and `req.url` are in a converted function.
const PATH: &str = "ctx.url.pathname";

/// A file of `src/routes/`.
#[derive(Default)]
pub struct Route {
    pub params: Option<String>,
    pub imports: Imports,
    /// What answers each method.
    pub methods: BTreeMap<&'static str, String>,
}

/// A `middleware.ts`: its imports and its steps.
#[derive(Default)]
pub struct Steps {
    pub imports: Imports,
    pub steps: Vec<String>,
}

/// What a route or a step needs of a function.
#[derive(Clone)]
struct Wanted {
    kind: Kind,
    params: Option<String>,
    /// Whether its router is under a path, which Express takes out of the one of the request.
    is_mounted: bool,
}

impl Wanted {
    fn new(kind: Kind, prefix: &str) -> Self {
        Self { kind, params: None, is_mounted: !prefix.trim_matches('/').is_empty() }
    }
}

/// A function that is converted.
#[derive(Clone)]
struct Converted {
    file: usize,
    name: String,
    is_async: bool,
    wanted: Wanted,
    /// Whether it reads the path of the request.
    reads_path: bool,
}

impl Converted {
    /// The same function for another place.
    fn placed(self, wanted: &Wanted) -> Result<Self, Left> {
        if self.wanted.kind != wanted.kind || self.wanted.params != wanted.params {
            Err("its function answers routes with other parameters")
        } else if wanted.is_mounted && self.reads_path {
            Err(MOUNTED)
        } else {
            Ok(self)
        }
    }
}

/// What a statement becomes.
#[derive(Default)]
struct Statement {
    end: usize,
    functions: Vec<String>,
    is_left: bool,
}

pub struct Plan<'a> {
    modules: &'a [Read<'a>],
    facts: &'a [Facts<'a>],
    pub routes: BTreeMap<String, Route>,
    pub steps: BTreeMap<String, Steps>,
    /// The changes of each module.
    pub edits: Vec<Edits>,
    /// Which modules have a function of rt.
    pub with_ctx: BTreeSet<usize>,
    /// The variables that only said the port, by their modules.
    pub ports: Vec<(usize, String)>,
    pub port: Option<u16>,
    pub report: Report,
    functions: HashMap<(usize, String), Result<Converted, Left>>,
    /// The names of the functions made in each module.
    names: BTreeSet<(usize, String)>,
    statements: BTreeMap<(usize, usize), Statement>,
    /// The name of the parameter of each folder.
    params: HashMap<String, String>,
    /// The routers on the way to the one that is read.
    around: Vec<(usize, String)>,
}

/// The methods of a router that answer one of HTTP.
fn method_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "get" => "GET",
        "post" => "POST",
        "put" => "PUT",
        "patch" => "PATCH",
        "delete" => "DELETE",
        "head" => "HEAD",
        "options" => "OPTIONS",
        _ => return None,
    })
}

fn text_literal(expr: &Expr) -> Option<String> {
    if let Expr::Lit(Lit::Str(text)) = expr { Some(text.value.to_string_lossy().into_owned()) } else { None }
}

/// `getUsersId` for `GET /users/:id`.
fn name_of(method: &str, path: &str) -> String {
    let parts = path.split(|c: char| !c.is_ascii_alphanumeric()).filter(|part| !part.is_empty());
    let capital = |part: &str| part[..1].to_ascii_uppercase() + &part[1..];
    let rest: String = parts.map(capital).collect();
    format!("{}{}", method.to_ascii_lowercase(), if rest.is_empty() { "Root" } else { &rest })
}

/// Whether a program does nothing when it listens but to say so in the console.
fn only_says(expr: &Expr) -> bool {
    let is_said = |expr: &Expr| {
        method(expr).is_some_and(|(object, _, _)| matches!(object, Expr::Ident(name) if &*name.sym == "console"))
    };
    let all = |stmts: &[Stmt]| stmts.iter().all(|stmt| matches!(stmt, Stmt::Expr(own) if is_said(&own.expr)));
    match expr {
        Expr::Arrow(own) => match own.body.as_ref() {
            ArrowFunctionBody::FunctionBody(body) => all(&body.stmts),
            ArrowFunctionBody::Expr(value) => is_said(value),
        },
        Expr::Fn(own) => own.function.body.as_ref().is_some_and(|body| all(&body.stmts)),
        _ => false,
    }
}

/// Whether the options of a parser of bodies are those that rt does not need.
fn is_usual(args: &[&Expr]) -> bool {
    let is_extended = |prop: &PropOrSpread| {
        matches!(prop, PropOrSpread::Prop(prop) if matches!(prop.as_ref(), Prop::KeyValue(pair)
            if matches!(&pair.key, PropName::Ident(name) if &*name.sym == "extended")))
    };
    args.iter().all(|arg| matches!(arg, Expr::Object(options) if options.props.iter().all(is_extended)))
}

/// A step that a package gives: what it is in rt, or nothing when rt needs none.
fn packaged(package: &str, args: &[&Expr], text: &str) -> Result<Option<String>, Left> {
    match (package, args) {
        ("express.json" | "express.urlencoded" | "body-parser.json" | "body-parser.urlencoded", own) => {
            if is_usual(own) { Ok(None) } else { Err(BODIES) }
        }
        ("helmet" | "cookie-parser", []) => Ok(None),
        ("cookie-parser", _) => Err(SIGNED),
        ("cors", []) => Ok(Some("cors()".to_owned())),
        ("cors", [Expr::Object(options)]) => {
            let is_same = |prop: &PropOrSpread| {
                let PropOrSpread::Prop(prop) = prop else { return false };
                let Prop::KeyValue(pair) = prop.as_ref() else { return false };
                let PropName::Ident(name) = &pair.key else { return false };
                matches!(
                    (&*name.sym, pair.value.as_ref()),
                    ("origin", Expr::Lit(Lit::Str(_)))
                        | ("origin" | "methods", Expr::Array(_))
                        | ("credentials", Expr::Lit(Lit::Bool(_)))
                )
            };
            if !options.props.iter().all(is_same) {
                return Err("`cors` of rt has other options");
            }
            Ok(Some(format!("cors({})", text_of(text, options))))
        }
        ("express.static", _) => Err("rt serves the files of `public/`"),
        _ => Err("rt has no conversion for its package"),
    }
}

impl<'a> Plan<'a> {
    pub fn new(modules: &'a [Read<'a>], facts: &'a [Facts<'a>]) -> Self {
        Self {
            modules,
            facts,
            routes: BTreeMap::new(),
            steps: BTreeMap::new(),
            edits: modules.iter().map(|_| Edits::default()).collect(),
            with_ctx: BTreeSet::new(),
            ports: Vec::new(),
            port: None,
            report: Report::default(),
            functions: HashMap::new(),
            names: BTreeSet::new(),
            statements: BTreeMap::new(),
            params: HashMap::new(),
            around: Vec::new(),
        }
    }

    /// Reads the whole project.
    pub fn read(&mut self) {
        for (file, facts) in self.facts.iter().enumerate() {
            for app in &facts.apps {
                self.router(&(file, app.clone()), "");
            }
        }
        for (file, facts) in self.facts.iter().enumerate() {
            for own in &facts.uses {
                if self.is_router(&declared(self.facts, file, &own.router))
                    && !self.statements.contains_key(&(file, own.at.start))
                {
                    self.left((file, own), "no application mounts its router");
                }
            }
        }
        for ((file, start), Statement { end, functions, is_left }) in std::mem::take(&mut self.statements) {
            let made = functions.join("\n\n");
            let text = self.modules[file].text;
            let at = start..end;
            if is_left && !made.is_empty() {
                self.edits[file].replace(at.clone(), format!("{}\n\n{made}", &text[at]));
            } else if !is_left && made.is_empty() {
                self.edits[file].remove(text, at);
            } else if !is_left {
                self.edits[file].replace(at, made);
            }
        }
    }

    fn is_router(&self, (file, name): &(usize, String)) -> bool {
        self.facts[*file].routers.contains_key(name)
    }

    /// The statement of a use, which `Statement::is_left` says whether it stays.
    fn statement(&mut self, file: usize, at: &Range<usize>) -> &mut Statement {
        let own = self.statements.entry((file, at.start)).or_default();
        own.end = at.end;
        own
    }

    fn left(&mut self, (file, own): (usize, &Use<'_>), why: Left) {
        self.statement(file, &own.at).is_left = true;
        let path = own.route.or(own.args.first().copied()).map(|path| text_of(self.modules[file].text, path));
        let path = path.filter(|path| path.starts_with(['"', '\'']));
        let part = format!("`{}.{}({})`", own.router, own.method, path.unwrap_or("…"));
        self.report.left((self.modules[file].path, self.modules[file].text), own.at.clone(), &part, why);
    }

    /// Reads what the project does with a router whose routes are under `prefix`.
    fn router(&mut self, router: &(usize, String), prefix: &str) {
        if self.around.contains(router) {
            return;
        }
        self.around.push(router.clone());
        let facts = self.facts;
        // Its own file goes first: another one only has the finished router.
        for file in std::iter::once(router.0).chain((0..facts.len()).filter(|file| *file != router.0)) {
            for own in facts[file].uses.iter().filter(|own| declared(facts, file, &own.router) == *router) {
                self.statement(file, &own.at);
                let done = match (method_of(&own.method), own.method.as_str()) {
                    (_, "use") => self.used(file, own, prefix),
                    (_, "listen") => self.listens(file, own),
                    (_, "disable")
                        if own.args.first().and_then(|name| text_literal(name)).as_deref() == Some("x-powered-by") =>
                    {
                        Ok(())
                    }
                    (Some(method), _) => self.route(file, own, method, prefix),
                    _ => Err("rt has no conversion for this method"),
                };
                if let Err(why) = done {
                    self.left((file, own), why);
                }
            }
        }
        self.around.pop();
    }

    /// `listen(port)`.
    fn listens(&mut self, file: usize, own: &Use<'_>) -> Result<(), Left> {
        let (port, others) = own.args.split_first().ok_or("the port is not written in it")?;
        if let Some(other) = others.iter().find(|other| !only_says(other)) {
            let is_function = match other {
                Expr::Ident(name) => self.facts[file].functions.contains_key(&*name.sym),
                _ => Source::of(other).is_some(),
            };
            return Err(if is_function { AT_START } else { ADDRESS });
        }
        let whole = match port {
            Expr::Ident(name) => {
                let name = name.sym.to_string();
                let value = self.facts[file].constants.get(&name).map(|(value, _)| *value);
                self.ports.push((file, name));
                value.ok_or("the port is not written in its file")?
            }
            _ => port,
        };
        let text = text_of(self.modules[file].text, whole);
        let number = names(text).find_map(|word| word.parse().ok()).ok_or("the port is not written in it")?;
        self.port = Some(number);
        self.report.converted(self.modules[file].path, format!("the port {number}, to `rt.toml`"));
        Ok(())
    }

    /// `use(path, …)`: the routers and the steps under a path.
    fn used(&mut self, file: usize, own: &Use<'_>, prefix: &str) -> Result<(), Left> {
        let (path, given) = match own.args.split_first() {
            Some((first, rest)) if text_literal(first).is_some() => (text_literal(first).unwrap_or_default(), rest),
            _ => (String::new(), own.args.as_slice()),
        };
        let under = if path.is_empty() { prefix.to_owned() } else { joined(prefix, &path) };
        for expr in given {
            if let Expr::Ident(name) = expr {
                let router = declared(self.facts, file, &name.sym);
                if self.is_router(&router) {
                    self.router(&router, &under);
                    continue;
                }
            }
            self.step(file, (own, expr), &under)?;
        }
        Ok(())
    }

    /// A step before the routes under `prefix`.
    fn step(&mut self, file: usize, (own, expr): (&Use<'_>, &Expr), prefix: &str) -> Result<(), Left> {
        let folder = folder(prefix).ok_or("no folder has its path")?;
        let place = format!("{folder}/middleware.ts");
        // Express runs it only for the routes after it, and a middleware of rt is around all of its folder.
        let routes = if folder == "src" { "src/routes/".to_owned() } else { format!("{folder}/") };
        let is_late = self.routes.keys().any(|route| route.starts_with(&routes));
        let text = self.modules[file].text;
        if let Expr::Call(CallExpr { callee: Callee::Expr(callee), args, .. }) = expr
            && let Some(package) = self.facts[file].package(callee)
        {
            let args: Vec<&Expr> = args.iter().map(|arg| arg.expr.as_ref()).collect();
            let Some(made) = packaged(&package, &args, text)? else {
                self.report.converted(self.modules[file].path, format!("`{package}`, which rt does without code"));
                return Ok(());
            };
            if is_late {
                return Err("a route goes before it");
            }
            let steps = self.steps.entry(place.clone()).or_default();
            steps.imports.entry(HTTP.to_owned()).or_default().insert("cors".to_owned());
            steps.steps.push(made);
            self.report.converted(self.modules[file].path, format!("`{package}`, to `{place}`"));
            return Ok(());
        }
        match Source::of(expr).map(|source| source.arity()) {
            Some(4) if folder == "src" && self.around.len() == 1 => return self.errors(file, (own, expr), &place),
            Some(4) => return Err("it answers the errors of some routes only"),
            Some(2) => return Err("it answers the paths without a route"),
            _ => {}
        }
        if is_late {
            return Err("a route goes before it");
        }
        // Another router with the same folder has no such step.
        let is_shared = self.around.len() > 1 && folder == "src";
        if is_shared {
            return Err("its folder has the routes of other routers");
        }
        let converted =
            self.function(file, expr, Wanted::new(Kind::Step, prefix), &|| name_of("before", prefix), own)?;
        let from = specifier(&place, &self.facts[converted.file].place);
        let steps = self.steps.entry(place.clone()).or_default();
        steps.imports.entry(HTTP.to_owned()).or_default().insert("middleware".to_owned());
        steps.imports.entry(from).or_default().insert(converted.name.clone());
        steps.steps.push(format!("middleware({})", converted.name));
        self.report.converted(self.modules[file].path, format!("`{}`, to `{place}`", converted.name));
        Ok(())
    }

    /// What answers the errors of the program, around everything else.
    fn errors(&mut self, file: usize, (own, expr): (&Use<'_>, &Expr), place: &str) -> Result<(), Left> {
        let wanted = Wanted::new(Kind::Errors, "");
        let Converted { name, .. } = self.function(file, expr, wanted, &|| "onError".to_owned(), own)?;
        let from = specifier(place, &self.facts[file].place);
        let steps = self.steps.entry(place.to_owned()).or_default();
        steps.imports.entry(HTTP.to_owned()).or_default().insert("middleware".to_owned());
        steps.imports.entry(from).or_default().insert(name.clone());
        steps.steps.insert(0, format!("middleware({name})"));
        self.report.converted(self.modules[file].path, format!("`{name}`, to `{place}`"));
        Ok(())
    }

    /// The handler of a method and a path.
    fn route(&mut self, file: usize, own: &Use<'_>, method: &'static str, prefix: &str) -> Result<(), Left> {
        let (path, given) = match (own.route, own.args.split_first()) {
            (Some(path), _) => (path, own.args.as_slice()),
            (None, Some((path, rest))) => (*path, rest),
            (None, None) => return Err("it has no path"),
        };
        let path = text_literal(path).ok_or("its path is not a text")?;
        let whole = joined(prefix, &path);
        let place = route(&whole).ok_or("no file name has its path")?;
        let (handler, steps) = given.split_last().ok_or("it has no handler")?;
        if self.routes.get(&place.file).is_some_and(|route| route.methods.contains_key(method)) {
            return Err("another handler answers it before");
        }
        self.name_params(&place.file)?;
        let mut made = Vec::new();
        for step in steps {
            let wanted = Wanted::new(Kind::Step, prefix);
            made.push(self.function(file, step, wanted, &|| name_of("before", &whole), own)?);
        }
        let wanted = Wanted { params: place.params.clone(), ..Wanted::new(Kind::Handler, prefix) };
        let handler = self.function(file, handler, wanted, &|| name_of(method, &whole), own)?;
        let to = self.routes.entry(place.file.clone()).or_default();
        to.params.clone_from(&place.params);
        let mut call = format!("{}(ctx)", handler.name);
        for step in made.iter().rev() {
            call = format!("{}(ctx, async () => {call})", step.name);
        }
        for one in made.iter().chain([&handler]) {
            let from = specifier(&place.file, &self.facts[one.file].place);
            to.imports.entry(from).or_default().insert(one.name.clone());
        }
        let is_async = made.first().unwrap_or(&handler).is_async;
        let result = match (is_async, made.is_empty()) {
            (true, _) => "Promise<Response>",
            (false, true) => "Response",
            (false, false) => "Promise<Response> | Response",
        };
        let params = place.params.map(|params| format!("<{params}>")).unwrap_or_default();
        to.methods
            .insert(method, format!("export function {method}(ctx: Ctx{params}): {result} {{\n  return {call};\n}}"));
        self.report.converted(self.modules[file].path, format!("`{method} {whole}`, to `{}`", place.file));
        Ok(())
    }

    /// Says that the folders of a route have its parameters, which have one name in each folder.
    fn name_params(&mut self, file: &str) -> Result<(), Left> {
        let parts: Vec<&str> = file.trim_end_matches(".ts").split('/').collect();
        let own = parts.iter().enumerate().filter(|(_, part)| part.starts_with('['));
        let own: Vec<(String, String)> = own.map(|(at, part)| (parts[..at].join("/"), (*part).to_owned())).collect();
        if own.iter().any(|(folder, name)| self.params.get(folder).is_some_and(|other| other != name)) {
            return Err("another route gives its parameter another name");
        }
        self.params.extend(own);
        Ok(())
    }

    /// The function that `expr` writes or names, converted.
    fn function(
        &mut self,
        file: usize,
        expr: &Expr,
        wanted: Wanted,
        name: &dyn Fn() -> String,
        own: &Use<'_>,
    ) -> Result<Converted, Left> {
        if let Expr::Ident(name) = expr {
            return self.named(declared(self.facts, file, &name.sym), wanted);
        }
        let source = Source::of(expr).ok_or("it is not a function of the project")?;
        // A router with two paths has one function.
        let key = (file, format!("{}:{}", range(expr).start, wanted.params.as_deref().unwrap_or_default()));
        if let Some(done) = self.functions.get(&key) {
            return done.clone()?.placed(&wanted);
        }
        let kind = wanted.kind;
        let done = convert(self.modules[file].text, &source, kind, &Dialect::default()).and_then(|handler| {
            is_possible(&handler, &wanted)?;
            let base = name();
            let others = (2..).map(|count| format!("{base}{count}"));
            let is_free = |name: &String| {
                !self.names.contains(&(file, name.clone())) && !names(self.modules[file].text).any(|word| word == name)
            };
            let name = std::iter::once(base.clone()).chain(others).find(is_free).unwrap_or(base);
            let text = match kind {
                Kind::Errors => caught(&name, &handler, &source.error().ok_or("its error is not an `Error`")?),
                _ => written(&name, &handler, kind, wanted.params.as_deref()),
            };
            self.statement(file, &own.at).functions.push(text);
            let reads_path = handler.body.contains(PATH);
            Ok(Converted { file, name, is_async: handler.is_async, wanted, reads_path })
        });
        if let Ok(converted) = &done {
            self.names.insert((file, converted.name.clone()));
            self.with_ctx.insert(file);
        }
        self.functions.insert(key, done.clone());
        done
    }

    /// The function `name` of a module, converted once for every route that has it.
    fn named(&mut self, key: (usize, String), wanted: Wanted) -> Result<Converted, Left> {
        if let Some(done) = self.functions.get(&key) {
            return done.clone()?.placed(&wanted);
        }
        let kind = wanted.kind;
        let (file, name) = key.clone();
        let named = self.facts[file].functions.get(&name).ok_or("it is not a function of the project")?.clone();
        let done = if self.is_called(&key) {
            Err("other code calls its function too")
        } else {
            convert(self.modules[file].text, &named.source, kind, &Dialect::default()).and_then(|handler| {
                is_possible(&handler, &wanted)?;
                let text = written(&name, &handler, kind, wanted.params.as_deref());
                self.edits[file].replace(named.at.clone(), text);
                self.with_ctx.insert(file);
                let reads_path = handler.body.contains(PATH);
                Ok(Converted { file, name, is_async: handler.is_async, wanted, reads_path })
            })
        };
        self.functions.insert(key, done.clone());
        done
    }

    /// Whether something that is not a router has the function `key`.
    fn is_called(&self, key: &(usize, String)) -> bool {
        self.facts.iter().enumerate().any(|(file, facts)| {
            facts.values.iter().any(|(name, count)| {
                let given = facts.uses.iter().flat_map(|own| &own.args);
                let is_it = |arg: &&&Expr| matches!(arg, Expr::Ident(own) if *own.sym == **name);
                declared(self.facts, file, name) == *key && *count > given.filter(is_it).count()
            })
        })
    }
}

/// A step has no parameters of a route in its type, and the path of `ctx` is the whole one.
fn is_possible(handler: &Handler, wanted: &Wanted) -> Result<(), Left> {
    if wanted.kind == Kind::Step && handler.body.contains("ctx.params") {
        return Err("a middleware of rt does not know the parameters of the routes");
    }
    if wanted.is_mounted && handler.body.contains(PATH) {
        return Err(MOUNTED);
    }
    Ok(())
}

/// The declaration of a converted function.
fn written(name: &str, handler: &Handler, kind: Kind, params: Option<&str>) -> String {
    let Handler { body, is_async, next } = handler;
    let start = async_word(*is_async);
    let ctx = params.map_or_else(|| "Ctx".to_owned(), |params| format!("Ctx<{params}>"));
    let next = next
        .as_ref()
        .filter(|_| kind == Kind::Step)
        .map(|next| format!(", {next}: () => Promise<{RESPONSE}>"))
        .unwrap_or_default();
    let result = match (is_async, kind) {
        (true, _) => format!("Promise<{RESPONSE}>"),
        (false, Kind::Step) => format!("Promise<{RESPONSE}> | {RESPONSE}"),
        (false, _) => RESPONSE.to_owned(),
    };
    format!("export {start}function {name}(ctx: {ctx}{next}): {result} {body}")
}

fn async_word(is_async: bool) -> &'static str {
    if is_async { "async " } else { "" }
}

/// The step that gives to an error handler what the others throw, and the handler.
fn caught(name: &str, handler: &Handler, error: &str) -> String {
    let Handler { body, is_async, .. } = handler;
    let result = if *is_async { format!("Promise<{RESPONSE}>") } else { RESPONSE.to_owned() };
    let own = format!("{}function {name}Answer({error}: Error, ctx: Ctx): {result} {body}", async_word(*is_async));
    let wait = if *is_async { "await " } else { "" };
    let next = format!("next: () => Promise<{RESPONSE}>");
    format!(
        "{own}\n\nexport async function {name}(ctx: Ctx, {next}): Promise<{RESPONSE}> {{\n  try {{\n    return await \
         next();\n  }} catch (error) {{\n    if (!(error instanceof Error)) {{\n      throw error;\n    }}\n    return \
         {wait}{name}Answer(error, ctx);\n  }}\n}}"
    )
}
