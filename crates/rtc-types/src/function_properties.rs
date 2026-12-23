//! The properties of functions as the rest of the compiler reads them (009 T006): in a program without errors, the
//! statement `f.name = value` of the scope that declares `f` becomes the declaration of a variable, and every other use
//! of `f.name` one of that variable. A property that only ever holds a declared function is that function.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, BindingIdent, Decl, EmptyStmt, Expr, Ident, Lit, MemberExpr, MemberProp,
    ModuleDecl, ModuleItem, Pat, SimpleAssignTarget, Stmt, UpdateExpr, VarDecl, VarDeclKind, VarDeclarator,
};
use rtc_swc::common::{Span, SyntaxContext};
use rtc_syntax::walk_mut::{Change, change_module};

use crate::expando::assigned_member;
use crate::intern::TypeId;
use crate::ir::{ModuleIr, Program, SymbolId, SymbolInfo, SymbolKind};
use crate::walk::{Visit, walk_expr, walk_module};

/// A property of a function: the function, and the name.
type Key = (SymbolId, String);

/// A property that a statement of the scope of its function gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FunctionProperty {
    /// The function.
    pub function: SymbolId,
    pub name: String,
    pub ty: TypeId,
    /// The first assignment that is a statement of the scope.
    pub assignment: Span,
}

/// What stands for a property.
struct Place {
    symbol: SymbolId,
    /// The assignment that declares it; none for a property that is a declared function.
    declared_at: Option<Span>,
    is_constant: bool,
}

/// Changes the properties of the functions of `modules`, those of a program without errors.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    let properties = std::mem::take(&mut program.function_properties);
    if properties.is_empty() {
        return;
    }
    let known = Known::of(program, modules, properties.iter().map(|p| (p.function, p.name.clone())).collect());
    let mut writes = Writes { program, file: 0, known: &known, counts: HashMap::new(), functions: HashMap::new() };
    for module in modules.iter() {
        writes.file = module.file;
        walk_module(&mut writes, &module.ast);
    }
    let Writes { counts, functions, .. } = writes;
    let places = properties.into_iter().map(|property| {
        let key = (property.function, property.name.clone());
        let is_constant = counts.get(&key) == Some(&1);
        let function = functions.get(&key).filter(|_| is_constant);
        let place = match function {
            Some(function) => Place { symbol: *function, declared_at: None, is_constant },
            None => declared(program, &property, is_constant),
        };
        (key, place)
    });
    let places: HashMap<Key, Place> = places.collect();
    for module in modules {
        let mut uses = Uses { program, file: module.file, known: &known, places: &places, files: Vec::new() };
        change_module(&mut module.ast, &mut uses);
        let files = uses.files;
        module.imports.extend(files.into_iter().filter(|file| *file != module.file));
        module.imports.sort_unstable();
        module.imports.dedup();
    }
}

/// The variable of a property, a new symbol of the program.
fn declared(program: &mut Program, property: &FunctionProperty, is_constant: bool) -> Place {
    let function = &program.symbols[property.function];
    let kind = if function.kind == SymbolKind::ModuleBinding { function.kind } else { SymbolKind::Local };
    let info = SymbolInfo {
        name: format!("{}.{}", function.name, property.name),
        kind,
        file: function.file,
        decl: property.assignment,
        ty: property.ty,
        declaring_type: None,
        target: None,
        namespace: None,
    };
    program.symbols.push(info);
    Place { symbol: program.symbols.len() - 1, declared_at: Some(property.assignment), is_constant }
}

/// What the names of the program lead to.
struct Known {
    keys: HashSet<Key>,
    /// The functions with properties that each module exports.
    exports: HashMap<(usize, String), SymbolId>,
    /// The functions declared at the top level of a module, without overloads.
    declared: HashSet<SymbolId>,
}

impl Known {
    fn of(program: &Program, modules: &[ModuleIr], keys: HashSet<Key>) -> Self {
        let functions: HashSet<SymbolId> = keys.iter().map(|(function, _)| *function).collect();
        let mut exports = HashMap::new();
        let mut places = HashSet::new();
        for module in modules {
            let of_function = |(name, symbol): &(String, SymbolId)| {
                let symbol = program.target_of(*symbol);
                functions.contains(&symbol).then(|| ((module.file, name.clone()), symbol))
            };
            exports.extend(module.export_symbols.iter().filter_map(of_function));
            places.extend(module.ast.body.iter().filter_map(function_name).map(|at| (module.file, at)));
        }
        let is_declared = |info: &SymbolInfo| places.contains(&(info.file, info.decl));
        let declared = program.symbols.iter().enumerate().filter(|(_, info)| is_declared(info));
        Self { keys, exports, declared: declared.map(|(symbol, _)| symbol).collect() }
    }

    /// The function that `expr`, an expression of the module of `file`, names, imports followed.
    fn named(&self, program: &Program, file: usize, expr: &Expr) -> Option<SymbolId> {
        match crate::flow::unparenthesized(expr) {
            Expr::Ident(name) => program.symbol_of(file, name).map(|symbol| program.target_of(symbol)),
            Expr::Member(member) => {
                let Expr::Ident(module) = crate::flow::unparenthesized(&member.obj) else { return None };
                let namespace = program.symbols[program.symbol_of(file, module)?].namespace?;
                self.exports.get(&(namespace, written_name(member)?)).copied()
            }
            _ => None,
        }
    }

    /// The property that `member` names.
    fn key(&self, program: &Program, file: usize, member: &MemberExpr) -> Option<Key> {
        let key = (self.named(program, file, &member.obj)?, written_name(member)?);
        self.keys.contains(&key).then_some(key)
    }
}

/// Where the function that `item` declares with a body has its name.
fn function_name(item: &ModuleItem) -> Option<Span> {
    let (ModuleItem::Stmt(Stmt::Decl(decl))
    | ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(rtc_swc::ast::ExportDecl { decl, .. }))) = item
    else {
        return None;
    };
    let Decl::Fn(function) = decl else { return None };
    function.function.body.is_some().then_some(function.ident.span)
}

fn written_name(member: &MemberExpr) -> Option<String> {
    match &member.prop {
        MemberProp::Ident(name) => Some(name.sym.to_string()),
        MemberProp::Computed(computed) => match crate::flow::unparenthesized(&computed.expr) {
            Expr::Lit(Lit::Str(text)) => text.value.as_str().map(ToOwned::to_owned),
            _ => None,
        },
        MemberProp::PrivateName(_) => None,
    }
}

/// Counts the writes of each property.
struct Writes<'p> {
    program: &'p Program,
    file: usize,
    known: &'p Known,
    counts: HashMap<Key, usize>,
    /// The function of a module that a property was given.
    functions: HashMap<Key, SymbolId>,
}

impl Writes<'_> {
    fn write(&mut self, member: &MemberExpr, value: Option<&Expr>) {
        let Some(key) = self.known.key(self.program, self.file, member) else { return };
        let function = value.and_then(|value| self.known.named(self.program, self.file, value));
        if let Some(function) = function.filter(|symbol| self.known.declared.contains(symbol)) {
            self.functions.insert(key.clone(), function);
        }
        *self.counts.entry(key).or_default() += 1;
    }
}

impl<'a> Visit<'a> for Writes<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Assign(AssignExpr {
                op,
                left: AssignTarget::Simple(SimpleAssignTarget::Member(member)),
                right,
                ..
            }) => {
                self.write(member, (*op == AssignOp::Assign).then_some(&**right));
            }
            Expr::Update(UpdateExpr { arg, .. }) => {
                if let Expr::Member(member) = crate::flow::unparenthesized(arg) {
                    self.write(member, None);
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

/// Changes the uses of the properties in a module.
struct Uses<'p> {
    program: &'p mut Program,
    file: usize,
    known: &'p Known,
    places: &'p HashMap<Key, Place>,
    /// The files of the variables used.
    files: Vec<usize>,
}

impl Uses<'_> {
    /// The name of the variable that `member` stands for.
    fn name(&mut self, member: &MemberExpr, span: Span) -> Option<Ident> {
        let place = self.places.get(&self.known.key(self.program, self.file, member)?)?;
        let info = &self.program.symbols[place.symbol];
        let (file, ident) = (info.file, Ident::from((info.name.as_str().into(), span)));
        let ty = self.program.type_of(self.file, &Expr::Member(member.clone())).unwrap_or(info.ty);
        self.program.set_reference(self.file, &ident, (place.symbol, ty));
        self.files.push(file);
        Some(ident)
    }

    /// The place that the assignment at `span` of `member` declares, or that needs none.
    fn declares(&self, member: &MemberExpr, span: Span) -> Option<&Place> {
        let key = self.known.key(self.program, self.file, member)?;
        self.places.get(&key).filter(|place| place.declared_at.is_none_or(|at| at == span))
    }
}

impl Change for Uses<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Member(member) => {
                if let Some(name) = self.name(member, member.span) {
                    *expr = Expr::Ident(name);
                }
            }
            Expr::Assign(AssignExpr { left, .. }) => {
                if let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = left
                    && let Some(id) = self.name(member, member.span)
                {
                    *left = AssignTarget::Simple(SimpleAssignTarget::Ident(BindingIdent { id, type_ann: None }));
                }
            }
            _ => {}
        }
    }

    fn before_statement(&mut self, stmt: &mut Stmt) {
        let Stmt::Expr(statement) = &*stmt else { return };
        let Expr::Assign(assign) = &*statement.expr else { return };
        let Some(member) = assigned_member(assign) else { return };
        let Some(place) = self.declares(member, assign.span) else { return };
        let (declares, is_constant) = (place.declared_at.is_some(), place.is_constant);
        if !declares {
            *stmt = Stmt::Empty(EmptyStmt { span: statement.span });
            return;
        }
        let Some(id) = self.name(member, assign.span) else { return };
        let declarator = VarDeclarator {
            span: assign.span,
            name: Pat::Ident(BindingIdent { id, type_ann: None }),
            init: Some(assign.right.clone()),
            definite: false,
        };
        let kind = if is_constant { VarDeclKind::Const } else { VarDeclKind::Let };
        let (span, decls) = (statement.span, vec![declarator]);
        *stmt = Stmt::Decl(Decl::Var(Box::new(VarDecl {
            span,
            ctxt: SyntaxContext::default(),
            kind,
            declare: false,
            decls,
        })));
    }
}
