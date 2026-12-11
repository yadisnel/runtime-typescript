use crate::atoms::Atom;
use crate::common::{DUMMY_SP, Span, util::take::Take};

use crate::ast::{module_decl::ModuleDecl, stmt::Stmt};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Program {
    Module(Module),

    Script(Script),
}

impl crate::common::Spanned for Program {
    fn span(&self) -> crate::common::Span {
        match self {
            Program::Module(f0) => crate::common::Spanned::span(f0),
            Program::Script(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Module> for Program {
    fn from(v: Module) -> Self {
        Program::Module(v)
    }
}

impl From<Script> for Program {
    fn from(v: Script) -> Self {
        Program::Script(v)
    }
}

impl Program {
    pub fn is_module(&self) -> bool {
        matches!(self, Program::Module(..))
    }

    pub fn expect_module(self) -> Module {
        match self {
            Program::Module(v) => v,
            _ => panic!("called `expect_module` on another variant of Program"),
        }
    }

    pub fn expect_script(self) -> Script {
        match self {
            Program::Script(v) => v,
            _ => panic!("called `expect_script` on another variant of Program"),
        }
    }
}

impl Take for Program {
    fn dummy() -> Self {
        Program::Script(Script::default())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Module {
    pub span: Span,

    pub body: Vec<ModuleItem>,

    pub shebang: Option<Atom>,
}

impl crate::common::Spanned for Module {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Module {
    fn dummy() -> Self {
        Module {
            span: DUMMY_SP,
            body: Take::dummy(),
            shebang: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Script {
    pub span: Span,

    pub body: Vec<Stmt>,

    pub shebang: Option<Atom>,
}

impl crate::common::Spanned for Script {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Script {
    fn dummy() -> Self {
        Script {
            span: DUMMY_SP,
            body: Take::dummy(),
            shebang: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModuleItem {
    ModuleDecl(ModuleDecl),

    Stmt(Stmt),
}

impl crate::common::Spanned for ModuleItem {
    fn span(&self) -> crate::common::Span {
        match self {
            ModuleItem::ModuleDecl(f0) => crate::common::Spanned::span(f0),
            ModuleItem::Stmt(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ModuleDecl> for ModuleItem {
    fn from(v: ModuleDecl) -> Self {
        ModuleItem::ModuleDecl(v)
    }
}

impl From<Stmt> for ModuleItem {
    fn from(v: Stmt) -> Self {
        ModuleItem::Stmt(v)
    }
}

impl Take for ModuleItem {
    fn dummy() -> Self {
        Self::Stmt(Default::default())
    }
}
