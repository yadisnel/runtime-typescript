//! The conversion of a file, part by part.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{ImportSpecifier, ModuleDecl, ModuleItem, Stmt};
use rtc_syntax::walk::Visit as _;

use super::island::{declared_names, is_component, live};
use super::names::{Directive, Names, Style, directive};
use super::pages::{PATHS, is_loader};
use super::parts::{Export, Part, Value, parts};
use super::places::{Place, Role};
use super::server::{Code, Data, Func, Gets, HTTP, Kind, Left, UI};
use super::values::is_framework;
use crate::edits::{Edits, range};
use crate::place::{Imports, import_lines};
use crate::report::Report;
use crate::source::{Read, names};
use crate::tidy::import_left;

const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
/// The name of the function of the middleware, next to the `middleware` of rt.
const STEP: &str = "step";

const MATCHER: Left = "rt has no `config` of a middleware: put it in the `middleware.ts` of the folder of its paths";
const GENERATOR: Left = "a generator is not one of those functions in rt";
const EXPORT: &str = "export ";
const NAMED: Left = "the file has something with the name of what it needs from rt";
const BROWSER: Left = "rt has none of the names of a browser, such as `document` and `window`";
const CLIENT_PAGE: Left = "a page of rt runs in the server: move this component to a file of its own, and use it here";
const SETTING: Left = "rt has no such setting for a route";
const PARAMETERS: Left = "`paths` of rt has no parameters";
const SHELL: Left = "the layout of rt is one component: put this one inside `Layout`";

/// A file that is being converted.
pub struct Converter<'t> {
    pub read: &'t Read<'t>,
    pub names: &'t Names,
    pub place: &'t Place,
    /// The names of the actions that it imports.
    pub actions: HashSet<String>,
    pub edits: Edits,
    imports: Imports,
    /// The names in the parts that are left.
    kept: HashSet<String>,
    /// The components that run in the browser and do not say it.
    live: HashSet<String>,
    /// What the `loader` of Remix gives, when it is converted.
    data: Option<Data>,
    /// The elements in the place of `<Links />` of Remix.
    pub links: Vec<String>,
    /// Whether a component `Layout` of Remix goes around the one of the file.
    has_shell: bool,
}

/// What a setting of a route becomes.
enum Setting {
    Text(String),
    /// Nothing, since rt does it without a word.
    Nothing,
    Left(Left),
}

/// The setting `name` with `value` as one of rt; nothing when it is not a setting of Next.js.
fn setting(name: &str, value: Option<&str>) -> Option<Setting> {
    let text = |text: &str| Setting::Text(text.to_owned());
    Some(match (name, value) {
        ("revalidate", Some("0")) | ("dynamic", Some("force-dynamic" | "auto")) | ("runtime", _) => Setting::Nothing,
        ("revalidate" | "dynamic", Some("false" | "force-static")) => text("export const prerender = true;"),
        ("revalidate", Some(seconds)) if seconds.chars().all(|c| c.is_ascii_digit()) => {
            Setting::Text(format!("export const revalidate = \"{seconds}s\";"))
        }
        (
            "revalidate" | "dynamic" | "dynamicParams" | "fetchCache" | "preferredRegion" | "maxDuration" | "viewport",
            _,
        ) => Setting::Left(SETTING),
        _ => return None,
    })
}

/// Whether nothing in the file has the names that the code of a part needs from rt.
fn is_free(part: &Part<'_>, code: &Code<'_>, taken: &HashSet<String>) -> bool {
    let of_part = declared_names(part.item);
    let mut needed = code.imports.values().flatten().map(|name| name.trim_start_matches("type "));
    needed.all(|name| {
        // Its own name is another one in rt when it has the one of a function of rt.
        let is_own = name == part.name && code.kind == Kind::Step || code.freed.contains(name);
        is_own || !taken.contains(name) && !of_part.contains(name)
    })
}

/// Whether a part is the component that Remix puts around the one of the root.
fn is_shell(part: &Part<'_>) -> bool {
    part.export == Export::Named && part.name == "Layout"
}

impl<'t> Converter<'t> {
    pub fn new(read: &'t Read<'t>, names: &'t Names, place: &'t Place, actions: HashSet<String>) -> Self {
        let (edits, imports, kept) = (Edits::default(), Imports::new(), HashSet::new());
        let (live, data, links, has_shell) = (HashSet::new(), None, Vec::new(), false);
        Self { read, names, place, actions, edits, imports, kept, live, data, links, has_shell }
    }

    /// Converts the parts of the file.
    pub fn convert(&mut self, report: &mut Report) {
        let mut all = parts(&self.read.ast);
        let style = self.names.style;
        if style != Style::App {
            self.live = live(&all, self.names, self.read.text);
            self.has_shell = style == Style::Remix && self.place.role == Role::Layout && all.iter().any(is_shell);
            // The page has what these give.
            all.sort_by_key(|part| !is_loader(&part.name) && !["loader", "links"].contains(&part.name.as_str()));
        }
        let is_static = all.iter().any(|part| ["revalidate", "dynamic"].contains(&part.name.as_str()));
        let has_matcher = all.iter().any(|part| part.name == "config");
        let taken = self.taken(&all);
        for part in &all {
            let kind = self.kind(part);
            match self.part(part, kind, &taken, has_matcher, is_static) {
                Ok(None) => {}
                Ok(Some(what)) => report.converted(self.read.path, what),
                Err(why) => {
                    self.kept.extend(names(&self.read.text[part.at()]).map(str::to_owned));
                    report.left((self.read.path, self.read.text), part.at(), &part.label(), why);
                }
            }
        }
        self.finish();
    }

    /// Leaves the file as it was.
    pub fn leave(&mut self) {
        self.kept.extend(names(self.read.text).map(str::to_owned));
    }

    /// The names that the file has for something that is not of the framework.
    fn taken(&self, all: &[Part<'_>]) -> HashSet<String> {
        let own = all.iter().map(|part| part.name.clone());
        own.chain(self.names.own().map(str::to_owned)).filter(|name| !name.is_empty()).collect()
    }

    fn kind(&self, part: &Part<'_>) -> Kind {
        let is_exported = part.export != Export::No;
        match self.place.role {
            Role::Layout if self.has_shell && is_shell(part) => Kind::Layout,
            Role::Page if is_exported && self.names.style == Style::Pages && is_loader(&part.name) => Kind::Loader,
            Role::Page if is_exported && self.names.style == Style::Pages && part.name == "getStaticPaths" => {
                Kind::Paths
            }
            Role::Page if part.is_default => Kind::Page,
            Role::Layout if part.is_default => Kind::Layout,
            Role::Page | Role::Layout if is_exported && part.name == "loader" => Kind::Loader,
            Role::Page if is_exported && part.name == "action" => Kind::Posted,
            Role::Route if is_exported && ["loader", "action"].contains(&part.name.as_str()) => Kind::Answer,
            Role::Page | Role::Layout if is_exported && part.name == "generateMetadata" => Kind::Metadata,
            Role::Route if is_exported && METHODS.contains(&part.name.as_str()) => Kind::Route,
            Role::Middleware if part.is_default || is_exported && part.name == "middleware" => Kind::Step,
            _ if is_exported && self.names.directive == Some(Directive::Server) => Kind::Action,
            _ => Kind::Other,
        }
    }

    /// Converts a part, and gives what the report says of it when it changes.
    fn part(
        &mut self,
        part: &Part<'_>,
        kind: Kind,
        taken: &HashSet<String>,
        has_matcher: bool,
        is_static: bool,
    ) -> Result<Option<String>, Left> {
        let is_of_routes = matches!(self.place.role, Role::Page | Role::Layout | Role::Route);
        if is_of_routes && self.names.style != Style::App {
            let is_remix = self.names.style == Style::Remix;
            if let Some(what) = if is_remix { self.of_route(part)? } else { self.of_pages(part)? } {
                return Ok(Some(what));
            }
            if self.has_shell && part.is_default {
                return self.inside(part).map(Some);
            }
        }
        if is_of_routes && part.export == Export::Named && part.function(self.read.text).is_none() {
            match setting(&part.name, part.setting(self.read.text).as_deref()) {
                Some(Setting::Left(why)) => return Err(why),
                Some(made) => return Ok(Some(self.set(part, made))),
                None => {}
            }
        }
        if kind == Kind::Step && has_matcher || self.place.role == Role::Middleware && part.name == "config" {
            return Err(MATCHER);
        }
        let mut code = Code::new(self.read.text, self.names, &self.actions, kind);
        (code.data, code.links) = (self.data.clone(), self.links.clone());
        let what = if let Some(func) = part.function(self.read.text) {
            self.function(part, &func, &mut code, is_static)?
        } else {
            code.item(part.item);
            None
        };
        if let Some(why) = code.left {
            return Err(why);
        }
        let is_own = |name: &String| taken.contains(name) || declared_names(part.item).contains(name);
        if code.browser.as_ref().is_some_and(|name| !is_own(name)) {
            return Err(BROWSER);
        }
        if !is_free(part, &code, taken) {
            return Err(NAMED);
        }
        if kind == Kind::Loader {
            self.data = Some(Data { ty: self.loaded(part)?, reads: code.uses_ctx });
        }
        let is_changed = !code.edits.is_empty();
        self.join(code.edits, code.imports);
        let said = |what: &str| format!("{}, {what}", part.label());
        Ok(what
            .map(|what| if what.starts_with("the ") { what } else { said(&what) })
            .or_else(|| is_changed.then(|| said("with what rt gives"))))
    }

    fn join(&mut self, edits: Edits, imports: Imports) {
        self.edits.join(edits);
        for (module, names) in imports {
            self.imports.entry(module).or_default().extend(names);
        }
    }

    /// Writes `text` in the place of `part`.
    pub fn write(&mut self, part: &Part<'_>, text: String, imports: Imports) {
        let mut edits = Edits::default();
        edits.replace(part.at(), text);
        self.join(edits, imports);
    }

    /// Takes out the component of the root of Remix that only has the page, when another one goes around it.
    fn inside(&mut self, part: &Part<'_>) -> Result<String, Left> {
        let func = part.function(self.read.text).ok_or(SHELL)?;
        let mut code = Code::new(self.read.text, self.names, &self.actions, Kind::Layout);
        let value = match (func.value, func.body) {
            (Some(value), _) => value,
            (None, [Stmt::Return(own)]) => own.arg.as_deref().ok_or(SHELL)?,
            _ => return Err(SHELL),
        };
        if code.rendered(value) != "children" || code.left.is_some() {
            return Err(SHELL);
        }
        self.edits.remove(self.read.text, part.at());
        Ok(format!("{}, which is the `children` of the layout", part.label()))
    }

    /// Writes a setting in the place of `part`.
    fn set(&mut self, part: &Part<'_>, made: Setting) -> String {
        if let Setting::Text(text) = made {
            self.edits.replace(part.at(), text);
            return format!("`{}`, as rt says it", part.name);
        }
        self.edits.remove(self.read.text, part.at());
        format!("`{}`, which rt does without code", part.name)
    }

    /// Converts a function, and gives what it is now.
    fn function(
        &self,
        part: &Part<'_>,
        func: &Func<'_>,
        code: &mut Code<'_>,
        is_static: bool,
    ) -> Result<Option<String>, Left> {
        let params = self.place.params.as_deref();
        let is_live = self.live.contains(&part.name);
        let is_client = self.names.directive == Some(Directive::Client) || is_live;
        if is_client && is_component(func) {
            let is_inside = is_live && self.place.role != Role::Other && part.export == Export::No;
            if code.kind != Kind::Other || is_inside {
                return Err(CLIENT_PAGE);
            }
            code.component(func);
            if part.export == Export::No && !part.is_default {
                return Ok(None);
            }
            wrapped(part, func, code, "island")?;
            code.import(UI, "island");
            return Ok(Some("an island".to_owned()));
        }
        if part.name == "generateStaticParams" && part.export == Export::Named {
            return paths(part, func, code, is_static).map(Some);
        }
        if code.kind == Kind::Other {
            code.waits = func.is_async;
            code.item(part.item);
            return Ok(None);
        }
        if code.kind == Kind::Page && self.names.style == Style::Pages {
            code.read_own(func, part.annotation);
        }
        code.convert(func, params);
        if part.name == "action" && matches!(code.kind, Kind::Answer | Kind::Posted) {
            code.check_method(func);
        }
        if code.gets == Gets::Waited && !func.is_async {
            waits(self.read.text, part, func, code);
        }
        if let (Some(whole), Value::Arrow(own)) = (&part.checked, &part.value) {
            let own = range(*own);
            code.edits.replace(whole.start..own.start, "");
            code.edits.replace(own.end..whole.end, "");
        }
        if let Some(annotation) = part.annotation {
            code.edits.replace(range(annotation), "");
        }
        self.named(part, func, code).map(Some)
    }

    /// Writes the name and what goes around a function whose code is converted, and gives what it is now.
    fn named(&self, part: &Part<'_>, func: &Func<'_>, code: &mut Code<'_>) -> Result<String, Left> {
        let to = |what: &str| format!("{what}, to `{}`", self.place.path);
        Ok(match code.kind {
            Kind::Action => {
                wrapped(part, func, code, "action")?;
                code.import(HTTP, "action");
                "an action".to_owned()
            }
            Kind::Step => {
                self.step(part, func, code);
                to("the middleware")
            }
            Kind::Page => to("the page"),
            Kind::Layout => {
                if is_shell(part) {
                    let start = part.at().start;
                    let end = if let Value::Arrow(own) = part.value { range(own).start } else { start + EXPORT.len() };
                    code.edits.replace(start..end, format!("{EXPORT}default "));
                }
                to("the layout")
            }
            Kind::Loader if is_loader(&part.name) => read_by(part, code),
            Kind::Paths if !code.lists => return Err(PATHS),
            Kind::Paths => {
                code.edits.replace(part.named.clone().unwrap_or_default(), "paths");
                "which is `paths`".to_owned()
            }
            Kind::Loader => {
                if self.place.role == Role::Layout {
                    // Only the layout calls it.
                    code.edits.replace(part.at().start..part.at().start + EXPORT.len(), "");
                }
                "which gives the data".to_owned()
            }
            Kind::Answer | Kind::Posted => {
                let name = if part.name == "loader" { "GET" } else { "POST" };
                code.edits.replace(part.named.clone().unwrap_or_default(), name);
                format!("which is `{name}` of `{}`", self.place.path)
            }
            Kind::Route => format!("to `{}`", self.place.path),
            Kind::Metadata | Kind::Other => "which gets `ctx`".to_owned(),
        })
    }

    /// Writes the function of the middleware, and what the file exports.
    fn step(&self, part: &Part<'_>, func: &Func<'_>, code: &mut Code<'_>) {
        let at = part.at();
        // It returns the promise of `next()`, or an answer.
        match part.value {
            Value::Arrow(own) => {
                let word = if func.is_async { "" } else { "async " };
                code.edits.replace(at.start..range(own).start, format!("const {STEP} = {word}"));
            }
            _ => code.edits.replace(at.start..func.list.start, format!("async function {STEP}")),
        }
        code.edits.replace(at.end..at.end, format!("\n\nexport default middleware({STEP});"));
        code.import(HTTP, "middleware");
        // The name is of a line that the function does not need any more.
        for item in &self.read.ast.body {
            if part.export != Export::Default
                && part.is_default
                && matches!(item, ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(_)))
            {
                code.edits.remove(self.read.text, range(item));
            }
        }
    }

    /// Writes the imports, and takes out the directive.
    fn finish(&mut self) {
        let ast = &self.read.ast;
        let new: HashSet<&str> = self.imports.values().flatten().map(|name| name.trim_start_matches("type ")).collect();
        let needed = |name: &str| self.kept.contains(name) && !new.contains(name);
        let mut edits = Edits::default();
        for item in &ast.body {
            let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { continue };
            if !is_framework(&import.src.value.to_string_lossy()) {
                continue;
            }
            let locals = import.specifiers.iter().map(|own| match own {
                ImportSpecifier::Named(own) => own.local.sym.to_string(),
                ImportSpecifier::Default(own) => own.local.sym.to_string(),
                ImportSpecifier::Namespace(own) => own.local.sym.to_string(),
            });
            let words: HashMap<String, usize> =
                locals.map(|name| (name.clone(), if needed(&name) { 2 } else { 1 })).collect();
            match import_left(import, &words, &HashSet::new(), self.read.text) {
                Some(rest) if rest.is_empty() => edits.remove(self.read.text, range(item)),
                Some(rest) => edits.replace(range(item), rest),
                None => {}
            }
        }
        let start = ast.body.first().map_or(0, |item| range(item).start);
        let mut rest = ast.body.iter();
        if let Some((_, at)) = directive(ast) {
            rest.next();
            let after = &self.read.text[at.end..];
            let end = at.end + (after.len() - after.trim_start().len());
            edits.replace(at.start..end, "");
        }
        if !self.imports.is_empty() {
            let has_more = matches!(rest.next(), Some(ModuleItem::ModuleDecl(ModuleDecl::Import(_))));
            let end = if has_more { "" } else { "\n" };
            edits.replace(start..start, format!("{}{end}", import_lines(&self.imports)));
        }
        self.edits.join(edits);
    }
}

/// Writes the name of a function that reads the data of a page of the Pages Router, and when it does.
fn read_by(part: &Part<'_>, code: &mut Code<'_>) -> String {
    code.edits.replace(part.named.clone().unwrap_or_default(), "loader");
    if part.name == "getStaticProps" {
        let setting = code.seconds.as_ref().map(|seconds| format!("revalidate = \"{seconds}s\""));
        let setting = setting.unwrap_or_else(|| "prerender = true".to_owned());
        let start = part.at().start;
        code.edits.replace(start..start, format!("export const {setting};\n\n"));
    }
    "which is the `loader` of the page".to_owned()
}

/// Converts `generateStaticParams`.
fn paths(part: &Part<'_>, func: &Func<'_>, code: &mut Code<'_>, is_static: bool) -> Result<String, Left> {
    if !func.params.is_empty() {
        return Err(PARAMETERS);
    }
    code.item(part.item);
    let before = if is_static { "" } else { "export const prerender = true;\n\n" };
    code.edits.replace(part.at().start..part.at().start, before);
    code.edits.replace(part.named.clone().unwrap_or_default(), "paths");
    Ok("which is `paths`".to_owned())
}

/// Writes the word of a function that waits before `part`.
fn waits(text: &str, part: &Part<'_>, func: &Func<'_>, code: &mut Code<'_>) {
    let start = part.at().start;
    let at = match part.value {
        Value::Arrow(own) => range(own).start,
        _ => start + text.get(start..func.list.start).and_then(|head| head.find("function")).unwrap_or_default(),
    };
    code.edits.replace(at..at, "async ");
}

/// Writes `part` as the argument of the function `of`.
fn wrapped(part: &Part<'_>, func: &Func<'_>, code: &mut Code<'_>, of: &str) -> Result<(), Left> {
    let head = match part.export {
        Export::Default => "export default ".to_owned(),
        Export::Named => format!("export const {} = ", part.name),
        Export::No => format!("const {} = ", part.name),
    };
    let at = part.at();
    match part.value {
        Value::Function(own) => {
            let body = own.body.as_ref().map(range).filter(|_| !own.is_generator).ok_or(GENERATOR)?;
            let word = if func.is_async { "async " } else { "" };
            code.edits.replace(at.start..func.list.start, format!("{head}{of}({word}"));
            code.edits.replace(body.start..body.start, "=> ");
            code.edits.replace(at.end..at.end, ");");
        }
        Value::Arrow(own) => {
            code.edits.replace(at.start..range(own).start, format!("{head}{of}("));
            code.edits.replace(range(own).end..at.end, ");");
        }
        Value::Expr(_) | Value::Other => return Err(GENERATOR),
    }
    Ok(())
}
