//! What each module declares: its functions, classes, types and variables, with their members, and the documentation
//! written before each one.

use rt_lint::names::str_text;
use rtc_swc::ast::{
    Class, ClassMember, Constructor, Decl, DefaultDecl, Expr, ForHead, Function, Ident, Lit, MethodKind, Module,
    ModuleDecl, ModuleItem, ObjectPatProp, ParamOrTsParamProp, Pat, PropName, Stmt, TsEnumMemberId, TsInterfaceDecl,
    TsParamPropParam, TsTypeElement, UsingDecl, VarDecl, VarDeclKind, VarDeclOrExpr,
};
use rtc_syntax::walk::{self, Visit};

use crate::names::Place;

/// What a declaration is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// A function.
    Function,
    /// A class.
    Class,
    /// An interface.
    Interface,
    /// A name for a type.
    Alias,
    /// An enumeration.
    Enum,
    /// A name of an enumeration.
    EnumMember,
    /// A `const`.
    Const,
    /// A `let`.
    Let,
    /// A `var`.
    Var,
    /// A parameter.
    Parameter,
    /// A property, a field or an accessor.
    Property,
    /// A method.
    Method,
    /// A constructor.
    Constructor,
}

impl What {
    /// How the text about a name begins.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Class => "class",
            Self::Interface => "interface",
            Self::Alias => "type",
            Self::Enum => "enum",
            Self::EnumMember => "(enum member)",
            Self::Const => "const",
            Self::Let => "let",
            Self::Var => "var",
            Self::Parameter => "(parameter)",
            Self::Property => "(property)",
            Self::Method => "(method)",
            Self::Constructor => "constructor",
        }
    }

    /// Its `SymbolKind` in the protocol.
    #[must_use]
    pub const fn symbol(self) -> i64 {
        match self {
            // The protocol has no kind for an alias, which the official server gives as a class.
            Self::Class | Self::Alias => 5,
            Self::Method => 6,
            Self::Property => 7,
            Self::Constructor => 9,
            Self::Enum => 10,
            Self::Interface => 11,
            Self::Function => 12,
            Self::Let | Self::Var | Self::Parameter => 13,
            Self::Const => 14,
            Self::EnumMember => 22,
        }
    }

    /// Whether it is a name of a type and not of a value.
    #[must_use]
    pub const fn is_type(self) -> bool {
        matches!(self, Self::Interface | Self::Alias | Self::Class | Self::Enum)
    }
}

/// A declaration of a module.
#[derive(Clone, Debug)]
pub struct Declaration {
    /// What it is.
    pub what: What,
    /// Its name.
    pub name: String,
    /// Where its name is.
    pub place: Place,
    /// Where all of it is.
    pub whole: Place,
    /// How many functions it is inside of.
    pub depth: usize,
}

/// The declarations of a module, in the order of the text.
#[must_use]
pub fn declarations(source: usize, module: &Module) -> Vec<Declaration> {
    let mut gather = Gather { source, depth: 0, whole: None, out: Vec::new() };
    walk::walk_module(&mut gather, module);
    gather.out.sort_by_key(|d| (d.whole.start, std::cmp::Reverse(d.whole.end), d.place.start));
    gather.out
}

/// The documentation before the byte `start` of a text: what a `/** … */` says there, without its asterisks.
#[must_use]
pub fn documentation(text: &str, start: u32) -> Option<String> {
    let before = text.get(..start as usize)?.trim_end();
    let before = before.strip_suffix("*/")?;
    let comment = &before[before.rfind("/*")?..];
    let lines = comment.strip_prefix("/**")?.lines();
    let lines = lines.map(|line| {
        let line = line.trim();
        line.strip_prefix('*').map_or(line, |line| line.strip_prefix(' ').unwrap_or(line)).trim_end()
    });
    let said = lines.collect::<Vec<_>>().join("\n");
    let said = said.trim();
    (!said.is_empty()).then(|| said.to_owned())
}

struct Gather {
    source: usize,
    depth: usize,
    /// The statement that exports what comes, whose documentation is before `export`.
    whole: Option<Place>,
    out: Vec<Declaration>,
}

impl Gather {
    fn add(&mut self, what: What, name: &str, place: Place, whole: Place) {
        self.out.push(Declaration { what, name: name.to_owned(), place, whole, depth: self.depth });
    }

    fn ident(&mut self, what: What, ident: &Ident, whole: Place) {
        self.add(what, &ident.sym, Place::of(self.source, ident), whole);
    }

    fn key(&mut self, what: What, key: &PropName, whole: Place) {
        let place = Place::of(self.source, key);
        match key {
            PropName::Ident(name) => self.add(what, &name.sym, place, whole),
            PropName::Str(text) => {
                self.add(what, str_text(text), Place { start: place.start + 1, end: place.end - 1, ..place }, whole);
            }
            _ => {}
        }
    }

    fn names(&mut self, what: What, pat: &Pat, whole: Place) {
        match pat {
            Pat::Ident(ident) => self.ident(what, &ident.id, whole),
            Pat::Assign(assign) => self.names(what, &assign.left, whole),
            Pat::Rest(rest) => self.names(what, &rest.arg, whole),
            Pat::Array(array) => array.elems.iter().flatten().for_each(|pat| self.names(what, pat, whole)),
            Pat::Object(object) => {
                for prop in &object.props {
                    match prop {
                        ObjectPatProp::KeyValue(pair) => self.names(what, &pair.value, whole),
                        ObjectPatProp::Assign(assign) => self.ident(what, &assign.key.id, whole),
                        ObjectPatProp::Rest(rest) => self.names(what, &rest.arg, whole),
                    }
                }
            }
            Pat::Expr(_) | Pat::Invalid(_) => {}
        }
    }

    fn class_members(&mut self, class: &Class) {
        for member in &class.body {
            let whole = Place::of(self.source, member);
            let private = |place: Place| Place { start: place.start + 1, ..place };
            match member {
                ClassMember::Method(method) => {
                    let what = if method.kind == MethodKind::Method { What::Method } else { What::Property };
                    self.key(what, &method.key, whole);
                }
                ClassMember::ClassProp(prop) => self.key(What::Property, &prop.key, whole),
                ClassMember::PrivateMethod(method) => {
                    let what = if method.kind == MethodKind::Method { What::Method } else { What::Property };
                    let place = private(Place::of(self.source, &method.key));
                    self.add(what, &format!("#{}", method.key.name), place, whole);
                }
                ClassMember::PrivateProp(prop) => {
                    let place = private(Place::of(self.source, &prop.key));
                    self.add(What::Property, &format!("#{}", prop.key.name), place, whole);
                }
                ClassMember::Constructor(constructor) => {
                    let place = Place::of(self.source, &constructor.key);
                    self.add(What::Constructor, "constructor", place, whole);
                }
                _ => {}
            }
        }
    }

    fn variables(&mut self, var: &VarDecl, whole: Place) {
        let what = match var.kind {
            VarDeclKind::Const => What::Const,
            VarDeclKind::Let => What::Let,
            VarDeclKind::Var => What::Var,
        };
        let one = var.decls.len() == 1;
        for declarator in &var.decls {
            let own = if one { whole } else { Place::of(self.source, declarator) };
            self.names(what, &declarator.name, own);
        }
    }

    fn using(&mut self, using: &UsingDecl, whole: Place) {
        using.decls.iter().for_each(|declarator| self.names(What::Const, &declarator.name, whole));
    }

    /// The names that a statement declares for its own block: the variables of a loop, what a `catch` takes.
    fn of_block(&mut self, stmt: &Stmt) {
        let head = match stmt {
            Stmt::ForOf(looping) => Some(&looping.left),
            Stmt::ForIn(looping) => Some(&looping.left),
            _ => None,
        };
        let var = match (head, stmt) {
            (Some(ForHead::VarDecl(var)), _) => Some(var),
            (_, Stmt::For(looping)) => match &looping.init {
                Some(VarDeclOrExpr::VarDecl(var)) => Some(var),
                _ => None,
            },
            _ => None,
        };
        let using = match (head, stmt) {
            (Some(ForHead::UsingDecl(using)), _) => Some(using),
            (_, Stmt::For(looping)) => match &looping.init {
                Some(VarDeclOrExpr::UsingDecl(using)) => Some(using),
                _ => None,
            },
            _ => None,
        };
        let caught = match stmt {
            Stmt::Try(attempt) => attempt.handler.as_ref().and_then(|handler| handler.param.as_ref()),
            _ => None,
        };
        // The module declares none of them, wherever the statement is.
        self.depth += 1;
        if let Some(var) = var {
            self.variables(var, Place::of(self.source, var.as_ref()));
        }
        if let Some(using) = using {
            self.using(using, Place::of(self.source, using.as_ref()));
        }
        if let Some(pat) = caught {
            self.names(What::Const, pat, Place::of(self.source, pat));
        }
        self.depth -= 1;
    }

    fn interface(&mut self, interface: &TsInterfaceDecl, whole: Place) {
        self.ident(What::Interface, &interface.id, whole);
    }
}

impl<'a> Visit<'a> for Gather {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(decl) = item {
            let whole = Place::of(self.source, item);
            match decl {
                ModuleDecl::ExportDecl(_) => self.whole = Some(whole),
                ModuleDecl::ExportDefaultDecl(export) => match &export.decl {
                    DefaultDecl::Class(class) => {
                        class.ident.iter().for_each(|ident| self.ident(What::Class, ident, whole));
                    }
                    DefaultDecl::Fn(function) => {
                        function.ident.iter().for_each(|ident| self.ident(What::Function, ident, whole));
                    }
                    DefaultDecl::TsInterfaceDecl(interface) => self.interface(interface, whole),
                },
                _ => {}
            }
        }
        walk::walk_item(self, item);
        self.whole = None;
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        self.of_block(stmt);
        walk::walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        let whole = self.whole.take().unwrap_or_else(|| Place::of(self.source, decl));
        match decl {
            Decl::Fn(function) => self.ident(What::Function, &function.ident, whole),
            Decl::Class(class) => self.ident(What::Class, &class.ident, whole),
            Decl::TsInterface(interface) => self.interface(interface, whole),
            Decl::TsTypeAlias(alias) => self.ident(What::Alias, &alias.id, whole),
            Decl::TsEnum(e) => {
                self.ident(What::Enum, &e.id, whole);
                for member in &e.members {
                    if let TsEnumMemberId::Ident(ident) = &member.id {
                        self.ident(What::EnumMember, ident, Place::of(self.source, member));
                    }
                }
            }
            Decl::Var(var) => self.variables(var, whole),
            Decl::Using(using) => self.using(using, whole),
            Decl::TsModule(_) => {}
        }
        walk::walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Arrow(arrow) = expr {
            self.depth += 1;
            arrow.params.iter().for_each(|pat| self.names(What::Parameter, pat, Place::of(self.source, pat)));
            walk::walk_expr(self, expr);
            self.depth -= 1;
        } else {
            walk::walk_expr(self, expr);
        }
    }

    fn function(&mut self, function: &'a Function) {
        self.depth += 1;
        for param in &function.params {
            self.names(What::Parameter, &param.pat, Place::of(self.source, &param.pat));
        }
        walk::walk_function(self, function);
        self.depth -= 1;
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        for param in &constructor.params {
            match param {
                ParamOrTsParamProp::Param(param) => {
                    self.depth += 1;
                    self.names(What::Parameter, &param.pat, Place::of(self.source, &param.pat));
                    self.depth -= 1;
                }
                ParamOrTsParamProp::TsParamProp(prop) => {
                    let whole = Place::of(self.source, prop);
                    match &prop.param {
                        TsParamPropParam::Ident(ident) => self.ident(What::Property, &ident.id, whole),
                        TsParamPropParam::Assign(assign) => self.names(What::Property, &assign.left, whole),
                    }
                }
            }
        }
        self.depth += 1;
        walk::walk_constructor(self, constructor);
        self.depth -= 1;
    }

    fn class(&mut self, class: &'a Class) {
        self.class_members(class);
        walk::walk_class(self, class);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        let whole = Place::of(self.source, member);
        let (what, key) = match member {
            TsTypeElement::TsPropertySignature(prop) if !prop.computed => (What::Property, &prop.key),
            TsTypeElement::TsGetterSignature(getter) if !getter.computed => (What::Property, &getter.key),
            TsTypeElement::TsMethodSignature(method) if !method.computed => (What::Method, &method.key),
            _ => return walk::walk_type_element(self, member),
        };
        match key.as_ref() {
            Expr::Ident(ident) => self.ident(what, ident, whole),
            Expr::Lit(Lit::Str(text)) => {
                let place = Place::of(self.source, text);
                self.add(what, str_text(text), Place { start: place.start + 1, end: place.end - 1, ..place }, whole);
            }
            _ => {}
        }
        walk::walk_type_element(self, member);
    }
}
