//! The application of a program (014 FR-001): when `src/main.ts` exports by default an object with a `fetch`, a module
//! that no one writes gives it to the server.

use std::collections::HashMap;

use rtc_swc::ast::{ExportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem};
use rtc_swc::common::{Span, Spanned as _};

use crate::binder::{Checker, offset};
use crate::{Diagnostic, File};

/// The name of the module, whose function [`HANDLE`] the server calls for each request.
pub const APPLICATION: &str = "rt:application.ts";
/// The function of [`APPLICATION`]: it answers the request that the server has just given.
pub const HANDLE: &str = "handle";

/// The module that a program begins at, as the checker names it.
const MAIN: &str = "main.ts";
/// What [`TEXT`] calls `src/main.ts` and the module that answers.
const MAIN_SPECIFIER: &str = "rt:main";
const SERVE_SPECIFIER: &str = "rt:web/serve";
/// The module that [`SERVE_SPECIFIER`] names.
const SERVE: &str = "rt:web/serve.ts";
/// The property of the default export that makes it an application.
const FETCH: &str = "fetch";
const DEFAULT: &str = "default";

/// The text of [`APPLICATION`].
pub(crate) const TEXT: &str = "import application from \"rt:main\";
import { serve } from \"rt:web/serve\";

export function handle(): Promise<void> {
  return serve(application);
}
";

/// The application that a program may be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Application {
    /// The index of [`APPLICATION`].
    pub file: usize,
    /// The index of `src/main.ts`.
    pub main: usize,
    /// Where `src/main.ts` exports it.
    at: Span,
}

/// Finds the default export of `src/main.ts` among the first modules of a program, which are those that are written;
/// [`APPLICATION`] is to be the module `file`.
pub(crate) fn find(files: &[File<'_>], modules: &[Option<Module>], file: usize) -> Option<Application> {
    // Without the web standards there is no `Response` to answer with.
    files.iter().find(|file| file.name == SERVE)?;
    let main = files.iter().position(|file| file.name == MAIN)?;
    let at = modules[main].as_ref()?.body.iter().find_map(default_export)?;
    Some(Application { file, main, at })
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

impl Application {
    /// The modules that the imports of [`TEXT`] lead to.
    pub fn imports(&self, files: &[File<'_>]) -> HashMap<String, usize> {
        let serve = files.iter().position(|file| file.name == SERVE).map(|serve| (SERVE_SPECIFIER.to_owned(), serve));
        serve.into_iter().chain([(MAIN_SPECIFIER.to_owned(), self.main)]).collect()
    }

    /// Whether the default export of `src/main.ts` has a `fetch`: without one, the program serves nothing.
    pub fn is_served(&self, checker: &mut Checker) -> bool {
        let exported = checker.export_types(self.main).into_iter().find(|(name, _)| name == DEFAULT);
        exported.is_some_and(|(_, ty)| checker.property(ty, FETCH).is_some())
    }

    /// Puts at the default export the errors of [`TEXT`], which nobody has written: that the `fetch` is not one that the
    /// server can call.
    pub fn report(&self, diagnostics: &mut [Diagnostic]) {
        for error in diagnostics.iter_mut().filter(|error| error.file == self.file) {
            (error.file, error.start, error.end) = (self.main, offset(self.at.lo), offset(self.at.hi));
        }
    }
}
