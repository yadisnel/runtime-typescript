//! The application of a program: the files of `src/routes/`, or the object with a `fetch` that `src/main.ts`
//! exports by default. A module that no one writes gives it to the server.

use std::collections::HashMap;

use rtc_swc::ast::{ExportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem};
use rtc_swc::common::{BytePos, Span, Spanned as _};
use rtc_syntax::imports::starts_servers;

use crate::binder::{Checker, offset};
use crate::functions::{SERVE, SERVE_SPECIFIER};
use crate::intern::Type;
use crate::strict_calls::SCRIPT;
use crate::{Diagnostic, File};

/// The name of the module, whose function [`HANDLE`] the server calls for each request.
pub const APPLICATION: &str = "rt:application.ts";
/// The function of [`APPLICATION`]: it answers the request that the server has just given.
pub const HANDLE: &str = "handle";

/// The module that a program begins at, as the checker names it.
const MAIN: &str = "main.ts";
/// What [`TEXT`] calls `src/main.ts`.
const MAIN_SPECIFIER: &str = "rt:main";
/// The folders of the modules that the application imports, and of the one that calls it.
const FOLDERS: [&str; 3] = ["rt:web/", "rt:ui/", "rt:http/"];
/// What the names of the modules of the library begin with.
const LIBRARY: &str = "rt:";
/// The property of the default export that makes it an application.
const FETCH: &str = "fetch";
const DEFAULT: &str = "default";
/// The code of a program with route files and an application in `src/main.ts`.
const TWO_APPLICATIONS: &str = "route::two-applications";
/// The code of a handler whose parameters are not those of its pattern.
const PARAMETER: &str = "route::parameter";
/// What the name of the parameter of a catch-all begins with.
const REST: char = '*';

/// The text of [`APPLICATION`] in a program without route files.
pub(crate) const TEXT: &str = "import application from \"rt:main\";
import { serve } from \"rt:web/serve\";

export function handle(): Promise<void> {
  return serve(application);
}
";

/// The text of [`APPLICATION`] in a program whose servers are those that its code starts: `std/http/serve.ts` has their
/// applications.
const TEXT_IN_CODE: &str = "import { serve } from \"rt:web/serve\";

export function handle(): Promise<void> {
  return serve({ fetch: () => new Response(null, { status: 404 }) });
}
";

/// The router of a project with files under `src/routes/` (`contracts/router.md`), which is its application.
#[derive(Clone, Debug, Default)]
pub struct Router {
    /// The text of [`APPLICATION`].
    pub text: String,
    /// The index in the program of the module that each specifier of a file leads to.
    pub modules: HashMap<String, usize>,
    /// Where each part that names an export comes from. One may be inside another.
    pub origins: Vec<Origin>,
}

/// The part of a [`Router`] that imports or calls what a file exports, and the export.
#[derive(Clone, Debug)]
pub struct Origin {
    /// Its bytes in the text.
    pub call: std::ops::Range<u32>,
    /// The code of an error of the part.
    pub code: &'static str,
    /// What the error says of the export, such as "`GET` is no handler of a route".
    pub what: String,
    /// The index in the program of the module that has it.
    pub file: usize,
    /// The first byte of its name there.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
    /// The parameters of the pattern of a call that makes them of texts; that of a catch-all begins with `*`.
    pub parameters: Option<Vec<String>>,
}

/// The default export of `src/main.ts`.
#[derive(Clone, Copy, Debug)]
struct Main {
    file: usize,
    at: Span,
}

/// The application that a program may be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Application<'r> {
    /// The index of [`APPLICATION`].
    pub file: usize,
    main: Option<Main>,
    router: Option<&'r Router>,
    /// Whether the code of the program starts servers.
    has_servers: bool,
}

/// Finds the application among the first modules of a program, which are those that are written: its `router`, or the
/// default export of `src/main.ts`, or the servers that its code starts. [`APPLICATION`] is to be the module `file`.
pub(crate) fn find<'r>(
    files: &[File<'_>],
    modules: &[Option<Module>],
    file: usize,
    router: Option<&'r Router>,
) -> Option<Application<'r>> {
    // Without the web standards there is no `Response` to answer with.
    files.iter().find(|file| file.name == SERVE)?;
    // A script or a program of tests may import `src/main.ts`, and it serves nothing.
    if files.iter().any(|file| file.name.starts_with(SCRIPT)) {
        return None;
    }
    let main = files.iter().position(|file| file.name == MAIN).and_then(|file| {
        let at = modules[file].as_ref()?.body.iter().find_map(default_export)?;
        Some(Main { file, at })
    });
    let own = files.iter().zip(modules).filter(|(file, _)| !file.name.starts_with(LIBRARY));
    let has_servers = own.filter_map(|(_, module)| module.as_ref()).any(starts_servers);
    let is_there = main.is_some() || router.is_some() || has_servers;
    is_there.then_some(Application { file, main, router, has_servers })
}

fn default_export(item: &ModuleItem) -> Option<Span> {
    let ModuleItem::ModuleDecl(decl) = item else { return None };
    match decl {
        ModuleDecl::ExportDefaultExpr(export) => Some(export.expr.span()),
        ModuleDecl::ExportDefaultDecl(export) => Some(export.span),
        ModuleDecl::ExportNamed(named) => named.specifiers.iter().find_map(|specifier| {
            let ExportSpecifier::Named(specifier) = specifier else { return None };
            let name = specifier.exported.as_ref().unwrap_or(&specifier.orig);
            matches!(name, ModuleExportName::Ident(name) if name.sym == *DEFAULT).then_some(specifier.span)
        }),
        _ => None,
    }
}

impl<'r> Application<'r> {
    /// The text of the module.
    pub fn text(&self) -> &'r str {
        let usual = if self.is_in_code() { TEXT_IN_CODE } else { TEXT };
        self.router.map_or(usual, |router| &router.text)
    }

    /// The modules that its imports lead to. The one of the server functions, `functions`, is between it and the server.
    pub fn imports(&self, files: &[File<'_>], functions: Option<usize>) -> HashMap<String, usize> {
        let is_of_std = |name: &str| FOLDERS.iter().any(|folder| name.starts_with(folder));
        let web = files.iter().enumerate().filter(|(_, file)| is_of_std(file.name));
        let web = web.filter_map(|(at, file)| Some((file.name.strip_suffix(".ts")?.to_owned(), at)));
        let main = self.main.map(|main| (MAIN_SPECIFIER.to_owned(), main.file));
        let routes = self.router.into_iter().flat_map(|router| router.modules.clone());
        let between = functions.map(|at| (SERVE_SPECIFIER.to_owned(), at));
        web.chain(main).chain(routes).chain(between).collect()
    }

    /// Whether the program has only the servers that its code starts.
    pub fn is_in_code(&self) -> bool {
        self.main.is_none() && self.router.is_none()
    }

    /// What the server calls: the file that [`Self::main`] gives, and whether it is only what the code starts.
    pub fn called(&self) -> (Option<usize>, bool) {
        (self.main(), self.is_in_code())
    }

    /// The file of `src/main.ts`, when its default export is what the server calls.
    pub fn main(&self) -> Option<usize> {
        self.main.filter(|_| self.router.is_none()).map(|main| main.file)
    }

    /// Whether the server has something to call: a router, a default export of `src/main.ts` with a `fetch`, or what the
    /// code gives to its servers. A program with the first two has an error.
    pub fn is_served(&self, checker: &mut Checker) -> bool {
        let exported = self.main.filter(|main| main.serves(checker));
        if let Some(main) = exported.filter(|_| self.router.is_some()) {
            let message = "the files of `src/routes/` are already the application of this program".to_owned();
            let at = (main.file, offset(main.at.lo), offset(main.at.hi));
            checker.diagnostics.push(diagnostic(TWO_APPLICATIONS, message, at));
        }
        if let Some(router) = self.router {
            router.check_parameters(self.file, checker);
        }
        // A default export that is no application is then an error, or the requests of the servers would go nowhere.
        exported.is_some() || self.router.is_some() || self.has_servers
    }

    /// Puts at what the program exports the errors of the module, which nobody has written: that the server cannot call
    /// its `fetch`, or the handler of a route.
    pub fn report(&self, diagnostics: &mut [Diagnostic]) {
        for error in diagnostics.iter_mut().filter(|error| error.file == self.file) {
            if let Some(router) = self.router {
                router.report(error);
            } else if let Some(main) = self.main {
                (error.file, error.start, error.end) = (main.file, offset(main.at.lo), offset(main.at.hi));
            }
        }
    }
}

impl Main {
    fn serves(&self, checker: &mut Checker) -> bool {
        let exported = checker.export_types(self.file).into_iter().find(|(name, _)| name == DEFAULT);
        exported.is_some_and(|(_, ty)| checker.property(ty, FETCH).is_some())
    }
}

fn diagnostic(code: &'static str, message: String, (file, start, end): (usize, u32, u32)) -> Diagnostic {
    Diagnostic { file, start, end, code, message, label: String::new(), official: 0 }
}

/// What is wrong with the parameter `name`, which is a list or not, of a function whose patterns have `parameters`. The
/// one of a function that has to do without it in some pattern `is_needed` when its type does not say so.
#[must_use]
pub fn wrong_parameter(name: &str, is_list: bool, is_needed: bool, parameters: &[&[String]]) -> Option<String> {
    let has = |own: &[String]| own.iter().any(|own| own == name);
    if parameters.iter().copied().any(has) {
        (is_needed && !parameters.iter().copied().all(has)).then(|| {
            format!("not every route that it is for has the parameter `{name}`, so it is optional, such as `{name}?: string`")
        })
    } else if !parameters.iter().copied().flatten().any(|own| own.strip_prefix(REST) == Some(name)) {
        Some(format!("the pattern of the route has no parameter `{name}`"))
    } else {
        (!is_list).then(|| {
            format!("`{name}` takes all the segments that are left, so its type is a list, such as `string[]`")
        })
    }
}

impl Router {
    /// Reports the parameters that a handler takes and its route does not give. A file with two patterns has the
    /// parameters of both, and a layout those of its pages.
    fn check_parameters(&self, file: usize, checker: &mut Checker) {
        for origin in self.origins.iter().filter(|origin| origin.parameters.is_some()) {
            let at = (origin.file, origin.start, origin.end);
            let same = self.origins.iter().filter(|other| (other.file, other.start, other.end) == at);
            let parameters: Vec<&[String]> = same.filter_map(|other| other.parameters.as_deref()).collect();
            let span = Span { lo: BytePos(origin.call.start + 1), hi: BytePos(origin.call.end + 1) };
            let given = checker.ir.arguments_at(file, span).and_then(|given| given.arguments.first().copied());
            let properties = given.and_then(|given| checker.types.object_properties(given)).unwrap_or_default();
            for property in properties {
                let ty = checker.types.expand(property.ty);
                let is_list = matches!(checker.types.get(ty), Type::Array { .. });
                let is_needed = !is_list && !property.optional;
                if let Some(message) = wrong_parameter(&property.name, is_list, is_needed, &parameters) {
                    checker.diagnostics.push(diagnostic(PARAMETER, message, at));
                }
            }
        }
    }

    fn report(&self, error: &mut Diagnostic) {
        let is_in = |origin: &&Origin| origin.call.start <= error.start && error.end <= origin.call.end;
        let Some(origin) = self.origins.iter().filter(is_in).min_by_key(|origin| origin.call.len()) else { return };
        error.message = format!("{}: {}", origin.what, error.message);
        (error.file, error.start, error.end) = (origin.file, origin.start, origin.end);
        (error.code, error.official) = (origin.code, 0);
        error.label.clear();
    }
}
