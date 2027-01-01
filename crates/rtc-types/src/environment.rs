//! The declarations of the environment: the global names every rt project has without an import, such as
//! `i64` and `Ctx`. They are a module of their own that belongs to no file of the program, whose names every module
//! sees unless it declares them.

use rtc_swc::ast::{Decl, ModuleItem, Stmt};

use crate::binder::{Checker, Scope};
use crate::modules::ModuleInfo;
use crate::{File, parse};

/// The name of the declarations, the one they have in a project.
const NAME: &str = "rt-env.d.ts";
/// What the declarations add to the library of the official compiler, whose errors have fewer members. Here they are
/// classes with all of them.
const ONLY_OFFICIAL: [&str; 2] = ["Error", "ErrorConstructor"];

/// Whether `item` adds members to one of [`ONLY_OFFICIAL`].
fn is_only_official(item: &ModuleItem) -> bool {
    let ModuleItem::Stmt(Stmt::Decl(Decl::TsInterface(interface))) = item else { return false };
    ONLY_OFFICIAL.contains(&&*interface.id.sym)
}

impl Checker {
    /// Declares the names of `text` for every module of the program; its place is after all of them.
    ///
    /// # Panics
    ///
    /// When `text`, which the toolchain gives, does not parse.
    pub(crate) fn declare_environment(&mut self, text: &str) {
        let mut module = parse(&File { name: NAME, text }).expect("the declarations of the environment parse");
        module.body.retain(|item| !is_only_official(item));
        let index = self.modules.len();
        self.modules.push(ModuleInfo { name: NAME.to_owned(), text: text.to_owned(), ..Default::default() });
        self.enter_module(index);
        self.hoist_module(&module);
        self.declare_natives();
        self.check_module(&module);
        self.leave_module();
        self.declared.environment = Some(index);
        // What is wrong in them has no file of the program to be shown in.
        self.diagnostics.retain(|d| d.file != index);
    }

    /// Whether the module being checked is the one of the declarations of the environment.
    pub(crate) fn is_environment(&self) -> bool {
        self.modules.get(self.file).is_some_and(|module| module.name == NAME)
    }

    /// The scopes a name is looked for in, the innermost first and the environment last.
    pub(crate) fn visible_scopes(&self) -> impl Iterator<Item = &Scope> {
        let environment = self.declared.environment.and_then(|index| self.modules[index].scope.as_ref());
        self.scopes.iter().rev().chain(environment)
    }
}
