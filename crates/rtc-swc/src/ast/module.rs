use crate::atoms::Atom;
use crate::common::Span;

use crate::ast::{module_decl::ModuleDecl, stmt::Stmt};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Program {
    Module(Module),

    Script(Script),
}

impl Program {}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Module {
    pub span: Span,

    pub body: Vec<ModuleItem>,

    pub shebang: Option<Atom>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Script {
    pub span: Span,

    pub body: Vec<Stmt>,

    pub shebang: Option<Atom>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModuleItem {
    ModuleDecl(ModuleDecl),

    Stmt(Stmt),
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
