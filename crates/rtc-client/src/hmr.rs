//! What the browser needs to change the code of an island while its page is open, under `rt dev`: each signal has a name
//! that the next build gives it too, and the runtime is the same whatever the islands use of it. `std/ui/client/hot.ts`
//! keeps the values.

use std::fmt::Write as _;

use rtc_swc::ast::{CallExpr, Decl, Expr, Module, ModuleDecl, ModuleItem, Pat, Stmt, VarDeclarator};
use rtc_syntax::walk_mut::{Change, change_module};
use rtc_types::intern::{Interner, Property, Type, TypeId};
use rtc_types::ir::Program;

use crate::facts::is_of_ui;
use crate::unit::{EMITTED, Key, SERVER_FUNCTIONS, UI};
use crate::{names, props, tree};

const SIGNAL: &str = "signal";
const STORE: &str = "store";
/// The functions of the runtime that keep the value of a signal and the state of a store.
const KEPT: &str = "kept";
const KEPT_STATE: &str = "keptState";

/// The modules of the runtime that a page has whole, so that an island that uses more of them needs no other runtime.
pub(crate) fn whole() -> [Key; 3] {
    [EMITTED, UI, SERVER_FUNCTIONS].map(|path| Key::Runtime(path.to_owned()))
}

/// Gives a name to the signals and the stores of `ast`, the module `file`, whose values another program may take.
pub(crate) fn keep(program: &Program, types: &mut Interner, file: usize, ast: &mut Module) {
    let module = program.module(file).map_or("", |module| module.name.as_str());
    let mut body = Vec::with_capacity(ast.body.len());
    for item in std::mem::take(&mut ast.body) {
        let place = declared(&item);
        let mut keep = Keep { program, types, file, place: module.to_owned(), is_shared: true };
        let mut item = item;
        if let Some(Decl::Var(var)) = decl_of(&mut item) {
            var.decls.iter_mut().for_each(|declarator| keep.declarator(declarator));
        }
        (keep.place, keep.is_shared) = (place, false);
        let mut alone = Module { body: vec![item], ..Module::default() };
        change_module(&mut alone, &mut keep);
        body.append(&mut alone.body);
    }
    ast.body = body;
}

/// The declaration of `item`.
fn decl_of(item: &mut ModuleItem) -> Option<&mut Decl> {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(&mut export.decl),
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
        _ => None,
    }
}

/// The first name that `item` declares: that of a component.
fn declared(item: &ModuleItem) -> String {
    let mut item = item.clone();
    let mut all = Vec::new();
    if let Some(decl) = decl_of(&mut item) {
        names::of_decl(decl, &mut all);
    }
    all.first().map(|name| name.sym.to_string()).unwrap_or_default()
}

struct Keep<'p> {
    program: &'p Program,
    types: &'p mut Interner,
    file: usize,
    /// What is around the signals: their component, or their module for those that every island has.
    place: String,
    is_shared: bool,
}

impl Change for Keep<'_> {
    fn expr(&mut self, _expr: &mut Expr) {}

    fn decl(&mut self, decl: &mut Decl) -> Vec<Stmt> {
        if let Decl::Var(var) = decl {
            var.decls.iter_mut().for_each(|declarator| self.declarator(declarator));
        }
        Vec::new()
    }
}

impl Keep<'_> {
    fn is(&self, call: &CallExpr, name: &str) -> bool {
        is_of_ui(self.program, self.file, call, &[name])
    }

    /// `const [count, setCount] = kept("Counter count number", signal(0))`, and
    /// `const [state, setState] = store(keptState("Counter state { a: number }", { a: 1 }))`.
    fn declarator(&mut self, declarator: &mut VarDeclarator) {
        let Some(own) = first_name(&declarator.name) else { return };
        let Some(init) = declarator.init.as_deref_mut() else { return };
        let Expr::Call(call) = &*init else { return };
        let (is_signal, is_store) = (self.is(call, SIGNAL), self.is(call, STORE));
        if !is_signal && !is_store {
            return;
        }
        let Some(shape) = self.value_of(init, is_signal).and_then(|ty| shape(self.program, self.types, ty)) else {
            return;
        };
        let name = tree::text(&format!("{} {own} {shape}", self.place));
        let shared = self.is_shared.then(|| tree::truth(true));
        let with = |value: Expr| [name, value].into_iter().chain(shared).collect();
        if is_signal {
            *init = tree::runtime(KEPT, with(std::mem::take(init)));
        } else if let Expr::Call(call) = init
            && let Some(state) = call.args.first_mut()
        {
            *state.expr = tree::runtime(KEPT_STATE, with(std::mem::take(&mut *state.expr)));
        }
    }

    /// The type of the value of a signal, which its first part reads, or of the state of a store, which is its first part.
    fn value_of(&mut self, made: &Expr, is_signal: bool) -> Option<TypeId> {
        let pair = self.types.expand(self.program.type_of(self.file, made)?);
        let Type::Tuple { elements, .. } = self.types.get(pair) else { return None };
        let first = *elements.first()?;
        if !is_signal {
            return Some(first);
        }
        let getter = self.types.expand(first);
        let Type::Object { calls, .. } = self.types.get(getter) else { return None };
        calls.first().map(|call| call.ret)
    }
}

/// The name of what a signal gives first: `count` of `[count, setCount]`, or that of the pair.
fn first_name(pat: &Pat) -> Option<String> {
    match pat {
        Pat::Ident(name) => Some(name.id.sym.to_string()),
        Pat::Array(array) => first_name(array.elems.first()?.as_ref()?),
        _ => None,
    }
}

/// What the values of `ty` are, whatever the names of the types: two types with the same text have the same values. There
/// is none for what has code of the program, as a function or an object of a class.
#[must_use]
pub fn shape(program: &Program, types: &mut Interner, ty: TypeId) -> Option<String> {
    props::check(program, types, ty).ok()?;
    let mut shapes = Shapes { program, types, open: Vec::new(), text: String::new() };
    shapes.add(ty);
    Some(shapes.text)
}

struct Shapes<'p> {
    program: &'p Program,
    types: &'p mut Interner,
    /// The object types around, the innermost one last.
    open: Vec<TypeId>,
    text: String,
}

impl Shapes<'_> {
    fn list(&mut self, all: &[TypeId], (open, between, close): (&str, &str, &str)) {
        self.text.push_str(open);
        for (at, ty) in all.iter().enumerate() {
            self.text.push_str(if at == 0 { "" } else { between });
            self.add(*ty);
        }
        self.text.push_str(close);
    }

    fn add(&mut self, ty: TypeId) {
        if let Some((name, arguments)) = self.program.library_interface_in(self.types, ty) {
            let name = name.to_owned();
            self.text.push_str(&name);
            self.list(&arguments, ("<", ", ", ">"));
            return;
        }
        let opened = self.types.expand(ty);
        match self.types.get(opened).clone() {
            Type::Array { element, .. } => self.list(&[element], ("", "", "[]")),
            Type::Tuple { elements, shape, .. } => {
                self.list(&elements, ("[", ", ", "]"));
                if !shape.is_fixed() {
                    // Writing to a string cannot fail.
                    let _ = write!(self.text, "{shape:?}");
                }
            }
            Type::Union(members) => self.union(&members),
            Type::Intersection(parts) => {
                if let Some(base) = self.types.without_brands(&parts) {
                    self.add(base);
                }
            }
            Type::EnumMember { value, .. } => self.add(value),
            Type::Object { properties, .. } => self.object(opened, &properties),
            _ => {
                let text = self.types.display(opened);
                self.text.push_str(&text);
            }
        }
    }

    /// The members of a union in the order of their texts: that of their numbers changes with the program.
    fn union(&mut self, members: &[TypeId]) {
        let before = std::mem::take(&mut self.text);
        let mut all: Vec<String> = Vec::new();
        for member in members {
            self.add(*member);
            all.push(std::mem::take(&mut self.text));
        }
        all.sort_unstable();
        self.text = format!("{before}({})", all.join(" | "));
    }

    fn object(&mut self, opened: TypeId, properties: &[Property]) {
        if let Some(depth) = self.open.iter().rev().position(|around| *around == opened) {
            let _ = write!(self.text, "^{depth}");
            return;
        }
        self.open.push(opened);
        self.text.push_str("{ ");
        for property in properties {
            let mark = if property.optional { "?" } else { "" };
            let _ = write!(self.text, "{}{mark}: ", property.name);
            self.add(property.ty);
            self.text.push_str("; ");
        }
        self.text.push('}');
        self.open.pop();
    }
}
