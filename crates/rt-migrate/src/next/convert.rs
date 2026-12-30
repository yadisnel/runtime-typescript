//! The conversion of a file of Next.js, part by part.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{ImportSpecifier, ModuleDecl, ModuleItem};
use rtc_syntax::walk::Visit as _;

use super::island::{declared_names, is_component};
use super::names::{Directive, Names, directive};
use super::parts::{Export, Part, Value, parts};
use super::places::{Place, Role};
use super::server::{Code, Func, HTTP, Kind, Left, UI};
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
const NAMED: Left = "the file has something with the name of what it needs from rt";
const CLIENT_PAGE: Left = "a page of rt runs in the server: move this component to a file of its own, and use it here";
const SETTING: Left = "rt has no such setting for a route";
const PARAMETERS: Left = "`paths` of rt has no parameters";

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

impl<'t> Converter<'t> {
    pub fn new(read: &'t Read<'t>, names: &'t Names, place: &'t Place, actions: HashSet<String>) -> Self {
        let (edits, imports, kept) = (Edits::default(), Imports::new(), HashSet::new());
        Self { read, names, place, actions, edits, imports, kept }
    }

    /// Converts the parts of the file.
    pub fn convert(&mut self, report: &mut Report) {
        let all = parts(&self.read.ast);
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
                    report.left(self.read.path, &part.label(), why);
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
            Role::Page if part.is_default => Kind::Page,
            Role::Layout if part.is_default => Kind::Layout,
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
        let what = if let Some(func) = part.function(self.read.text) {
            self.function(part, &func, &mut code, is_static)?
        } else {
            code.item(part.item);
            None
        };
        if let Some(why) = code.left {
            return Err(why);
        }
        let of_part = declared_names(part.item);
        let bare = |name: &String| name.trim_start_matches("type ").to_owned();
        let needed = code.imports.values().flatten().map(bare);
        for name in needed {
            // Its own name is another one in rt when it has the one of a function of rt.
            let is_own = name == part.name && kind == Kind::Step;
            if !is_own && (taken.contains(&name) || of_part.contains(&name)) {
                return Err(NAMED);
            }
        }
        let is_changed = !code.edits.is_empty();
        self.edits.join(code.edits);
        for (module, names) in code.imports {
            self.imports.entry(module).or_default().extend(names);
        }
        let said = |what: &str| format!("{}, {what}", part.label());
        Ok(what
            .map(|what| if what.starts_with("the ") { what } else { said(&what) })
            .or_else(|| is_changed.then(|| said("with what rt gives"))))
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
        let is_client = self.names.directive == Some(Directive::Client);
        let to = |what: &str| Some(format!("{what}, to `{}`", self.place.path));
        if is_client && is_component(func) {
            if code.kind != Kind::Other {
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
            if !func.params.is_empty() {
                return Err(PARAMETERS);
            }
            code.item(part.item);
            let before = if is_static { "" } else { "export const prerender = true;\n\n" };
            code.edits.replace(part.at().start..part.at().start, before);
            code.edits.replace(part.named.clone().unwrap_or_default(), "paths");
            return Ok(Some("which is `paths`".to_owned()));
        }
        if code.kind == Kind::Other {
            code.waits = func.is_async;
            code.item(part.item);
            return Ok(None);
        }
        code.convert(func, params);
        if let Some(annotation) = part.annotation {
            code.edits.replace(range(annotation), "");
        }
        Ok(match code.kind {
            Kind::Action => {
                wrapped(part, func, code, "action")?;
                code.import(HTTP, "action");
                Some("an action".to_owned())
            }
            Kind::Step => {
                self.step(part, func, code);
                to("the middleware")
            }
            Kind::Page => to("the page"),
            Kind::Layout => to("the layout"),
            Kind::Route => Some(format!("to `{}`", self.place.path)),
            Kind::Metadata | Kind::Other => Some("which gets `ctx`".to_owned()),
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
