//! Where the bindings live: values of the function, cells shared with closures, the environment of a closure, and the
//! globals of the modules.

use rtc_ir::{Field, Op, Shape, Type, Value};
use rtc_swc::ast::{Decl, Ident, Pat, Stmt};
use rtc_swc::common::Span;
use rtc_types::ir::SymbolId;

use crate::body::Var;
use crate::captures::{declared, names, own_name};
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::ssa::index;

/// The field of a cell that holds the variable.
pub(crate) const CELL_VALUE: u32 = 0;
/// The field of a cell that tells whether the declaration of the variable ran.
const CELL_READY: u32 = 1;

/// Where a binding of a function lives.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
    /// In a value of the function.
    Value(Var),
    /// In the cell this variable points to.
    Cell { cell: Var, late: bool },
    /// In a field of the environment.
    Captured(u32),
    /// In the cell a field of the environment points to.
    CapturedCell { field: u32, late: bool },
    /// The environment itself: the class the code is in, declared in a function.
    Environment,
}

/// The globals of a module binding.
struct Globals {
    value: u32,
    ty: Type,
    /// Whether its declaration ran, for a binding that something may read too early.
    ready: Option<u32>,
}

impl ModuleCx<'_> {
    /// The shape with this name and these fields.
    pub fn shape(&mut self, name: &str, fields: Vec<Field>) -> Type {
        let found = self.out.shapes.iter().position(|s| s.name == name && s.fields == fields);
        let id = found.unwrap_or_else(|| {
            self.out.shapes.push(Shape { name: name.to_owned(), extends: None, vtable: None, fields });
            self.out.shapes.len() - 1
        });
        Type::Struct(index(id))
    }

    /// The type of the cell of a variable of type `ty`.
    pub fn cell_type(&mut self, ty: Type, late: bool) -> Type {
        let mut fields = vec![Field { name: "value".to_owned(), ty, optional: false }];
        if late {
            fields.push(Field { name: "ready".to_owned(), ty: Type::I1, optional: false });
        }
        self.shape("cell", fields)
    }

    /// The name of a variable in the source.
    pub fn symbol_name(&self, symbol: SymbolId) -> String {
        self.program().symbols[declared(self.program(), symbol)].name.clone()
    }

    /// The type of a variable: the one it is declared with. The binding of a class declared in a function holds the
    /// environment of the class, and that of a generic function what it captures.
    pub fn symbol_type(&mut self, symbol: SymbolId, span: Span) -> Lower<Type> {
        let symbol = declared(self.program(), symbol);
        if self.shared.model.class_of(symbol).is_some() || self.generic_function(symbol).is_some() {
            return Ok(Type::Ptr);
        }
        self.value_type(self.program().symbols[symbol].ty, span)
    }

    fn globals_of(&mut self, symbol: SymbolId, span: Span) -> Lower<Globals> {
        let ty = self.symbol_type(symbol, span)?;
        let external = self.program().symbols[symbol].file != self.file;
        let name = self.global_name(symbol);
        let late = self.shared.late.contains(&symbol);
        let value = self.global(name.clone(), ty.clone(), external);
        let ready = late.then(|| self.global(format!("{name}.@ready"), Type::I1, external));
        Ok(Globals { value, ty, ready })
    }
}

impl FunctionCx<'_, '_> {
    /// The field `field`, of type `ty`, of an object.
    pub fn load_field(&mut self, object: Value, field: u32, ty: Type) -> Value {
        self.body.emit(Op::LoadField { object, field }, ty)
    }

    /// Prepares the names that `stmts`, the statements of a block, declare: the cells exist from its start, since a
    /// closure can be created before the declaration of what it captures.
    pub fn open_block(&mut self, stmts: &[Stmt]) -> Lower<()> {
        for stmt in stmts {
            let idents: Vec<&Ident> = match stmt {
                Stmt::Decl(Decl::Var(vars)) => vars.decls.iter().flat_map(|d| names(&d.name)).collect(),
                Stmt::Decl(Decl::Using(using)) => using.decls.iter().flat_map(|d| names(&d.name)).collect(),
                // Only the first declaration of a function with overloads has its symbol.
                Stmt::Decl(Decl::Fn(function)) if self.cx.declared(&function.ident).is_ok() => vec![&function.ident],
                Stmt::Decl(Decl::Class(class)) => vec![&class.ident],
                _ => Vec::new(),
            };
            for ident in idents {
                self.open(ident)?;
            }
        }
        Ok(())
    }

    /// Gives a name of the function a place, without a value.
    pub fn open(&mut self, ident: &Ident) -> Lower<SymbolId> {
        let symbol = self.cx.declared(ident)?;
        if self.is_local(symbol) {
            self.open_symbol(symbol, ident.span)?;
        }
        Ok(symbol)
    }

    /// The same for a variable of a function by its symbol.
    pub fn open_symbol(&mut self, symbol: SymbolId, span: Span) -> Lower<()> {
        let ty = self.cx.symbol_type(symbol, span)?;
        let known = self.places.get(&symbol).copied();
        let place = if let Some(cell) = self.cx.captures.cells.get(&symbol).copied() {
            let shape = self.cx.cell_type(ty, cell.late);
            let region = self.cx.region_of_cell(symbol, span)?;
            let object = self.alloc(shape.clone(), region);
            // The block can run again: its variables are the same, with a new cell.
            let var = if let Some(Place::Cell { cell, .. }) = known { cell } else { self.body.var(shape) };
            self.body.set(var, object);
            Place::Cell { cell: var, late: cell.late }
        } else {
            let ty = self.cx.held_type(symbol, ty);
            known.unwrap_or_else(|| Place::Value(self.body.var(ty)))
        };
        self.places.insert(symbol, place);
        Ok(())
    }

    /// Gives a declared name its first value.
    pub fn define(&mut self, symbol: SymbolId, value: Value, span: Span) -> Lower<()> {
        self.write_value(symbol, value, span)?;
        self.mark_ready(symbol, span)
    }

    /// Records that a binding has a value, when a read checks it.
    fn mark_ready(&mut self, symbol: SymbolId, span: Span) -> Lower<()> {
        if !self.is_local(symbol) {
            if let Some(global) = self.cx.globals_of(symbol, span)?.ready {
                let value = self.boolean(true);
                self.body.effect(Op::StoreGlobal { global, value });
            }
            return Ok(());
        }
        let cell = match self.places.get(&symbol).copied() {
            Some(Place::Cell { cell, late: true }) => self.body.get(cell),
            Some(Place::CapturedCell { field, late: true }) => self.captured(field),
            _ => return Ok(()),
        };
        let ready = self.boolean(true);
        self.store_field(cell, CELL_READY, ready);
        Ok(())
    }

    /// Notes the class of `value`, which a `new` made, for the constant that `pattern` declares with it.
    pub fn keep_class(&mut self, pattern: &Pat, value: Value) -> Lower<()> {
        let (Pat::Ident(name), Some(class)) = (pattern, self.exact.get(&value).copied()) else { return Ok(()) };
        let symbol = self.cx.declared(&name.id)?;
        // One that is held as a view is another object.
        if let Some(Place::Value(var)) = self.places.get(&symbol).copied()
            && self.body.vars[var.0] == Type::Ptr
        {
            self.exact_vars.insert(var, class);
        }
        Ok(())
    }

    /// Gives a binding a value of any type it admits, once its declaration ran. The first one that a variable declared
    /// without a value gets is noted.
    pub fn write(&mut self, symbol: SymbolId, value: Value, span: Span) -> Lower<()> {
        if self.cx.shared.unset.contains_key(&symbol) {
            self.write_value(symbol, value, span)?;
            return self.mark_ready(symbol, span);
        }
        self.check_started(symbol, span)?;
        self.write_value(symbol, value, span)
    }

    /// Throws `ERR_TDZ` when `symbol` has no value yet. In the function that declares it, the checker refused such a use.
    fn check_started(&mut self, symbol: SymbolId, span: Span) -> Lower<()> {
        let ready = if self.is_local(symbol) {
            let Place::CapturedCell { field, late: true } = self.place(symbol, span)? else { return Ok(()) };
            let cell = self.captured(field);
            self.load_field(cell, CELL_READY, Type::I1)
        } else {
            let Some(ready) = self.cx.globals_of(symbol, span)?.ready else { return Ok(()) };
            self.body.emit(Op::LoadGlobal(ready), Type::I1)
        };
        self.check_ready(ready, &self.cx.symbol_name(symbol));
        Ok(())
    }

    fn write_value(&mut self, symbol: SymbolId, value: Value, span: Span) -> Lower<()> {
        let ty = self.cx.symbol_type(symbol, span)?;
        let value = self.group_as(value, &ty);
        let value = self.convert(value, &ty, span)?;
        if !self.is_local(symbol) {
            if self.cx.shared.analysis.escape.unread.contains(&symbol) {
                return Ok(());
            }
            let global = self.cx.globals_of(symbol, span)?.value;
            self.body.effect(Op::StoreGlobal { global, value });
            return Ok(());
        }
        let cell = match self.place(symbol, span)? {
            Place::Value(var) => {
                let is_whole = ty == Type::F64 && self.body.vars[var.0] == Type::I64;
                let value = if is_whole { self.whole(value) } else { value };
                self.body.set(var, value);
                return Ok(());
            }
            Place::Cell { cell, .. } => self.body.get(cell),
            Place::CapturedCell { field, .. } => self.captured(field),
            Place::Captured(_) | Place::Environment => {
                return self.fail(span, "a write to a variable captured by value");
            }
        };
        self.store_field(cell, CELL_VALUE, value);
        Ok(())
    }

    fn place(&self, symbol: SymbolId, span: Span) -> Lower<Place> {
        let place = self.places.get(&symbol).copied();
        place.map_or_else(|| self.fail(span, "a name without a place"), Ok)
    }

    /// The value of a field of the environment.
    pub fn captured(&mut self, field: u32) -> Value {
        // Only a function with an environment has places in it.
        let env = self.env.unwrap_or(Value(0));
        let ty = match self.body.type_of(env) {
            Type::Struct(shape) => self.cx.out.shapes[*shape as usize].fields[field as usize].ty.clone(),
            other => other.clone(),
        };
        self.load_field(env, field, ty)
    }

    /// The value of a binding, of the type it is declared with.
    pub fn read(&mut self, symbol: SymbolId, span: Span) -> Lower<Value> {
        let own = own_name(self.cx.program(), symbol);
        let symbol = if self.places.contains_key(&own) { own } else { symbol };
        if self.cx.program().symbols.get(symbol).is_some_and(|info| info.namespace.is_some()) {
            return self.fail(span, "a module as a value");
        }
        let ty = self.cx.symbol_type(symbol, span)?;
        if !self.is_local(symbol) {
            self.check_started(symbol, span)?;
            let globals = self.cx.globals_of(symbol, span)?;
            return Ok(self.body.emit(Op::LoadGlobal(globals.value), globals.ty));
        }
        let cell = match self.place(symbol, span)? {
            Place::Value(var) => {
                let held = self.body.get(var);
                if let Some(class) = self.exact_vars.get(&var).copied() {
                    self.exact.insert(held, class);
                }
                return Ok(self.taken_out(held, &ty));
            }
            Place::Captured(field) => return Ok(self.captured(field)),
            Place::Environment => return self.own_environment(span),
            // The checker refuses a read before there is a value in the same function, except for `let x!: T`.
            Place::Cell { cell, late } => {
                let cell = self.body.get(cell);
                if late && self.cx.shared.unset.get(&symbol) == Some(&true) {
                    let ready = self.load_field(cell, CELL_READY, Type::I1);
                    self.check_ready(ready, &self.cx.symbol_name(symbol));
                }
                cell
            }
            Place::CapturedCell { field, .. } => {
                self.check_started(symbol, span)?;
                self.captured(field)
            }
        };
        Ok(self.load_field(cell, CELL_VALUE, ty))
    }

    /// Throws `ERR_TDZ` when `ready` is false.
    pub fn check_ready(&mut self, ready: Value, name: &str) {
        let (fail, next) = (self.body.block(), self.body.block());
        self.body.branch(ready, next, fail);
        self.body.go_to(fail);
        let name = self.string(name);
        self.call_runtime("rt_tdz_fail", vec![name]);
        self.body.end(Op::Unreachable);
        self.body.go_to(next);
    }

    /// Lets the function write `symbol` when it has it by value: in a variable of its own, from its start on.
    pub fn own_copy(&mut self, symbol: SymbolId) {
        let (Some(Place::Captured(field)), Some(env)) = (self.places.get(&symbol).copied(), self.env) else { return };
        let here = self.body.here();
        let value = self.captured(field);
        let var = self.body.var(self.ty(value));
        self.body.set(var, value);
        self.body.move_to_start(here, env);
        self.places.insert(symbol, Place::Value(var));
    }

    /// What a closure that captures `symbol` keeps in its environment: the value, or the cell.
    pub fn capture(&mut self, symbol: SymbolId, span: Span) -> Lower<Value> {
        Ok(match self.place(symbol, span)? {
            Place::Value(var) => {
                let held = self.body.get(var);
                let ty = self.cx.symbol_type(symbol, span)?;
                self.taken_out(held, &ty)
            }
            Place::Cell { cell, .. } => self.body.get(cell),
            Place::Captured(field) | Place::CapturedCell { field, .. } => self.captured(field),
            Place::Environment => self.own_environment(span)?,
        })
    }

    fn own_environment(&mut self, span: Span) -> Lower<Value> {
        let Some(environment) = self.env else { return self.fail(span, "a class without its environment") };
        Ok(self.cast(environment, &Type::Ptr))
    }

    /// The variable of the next iteration of a `for`: a new cell with the same value, since the closures of the
    /// iteration that ends keep the old one.
    pub fn renew(&mut self, symbol: SymbolId, span: Span) -> Lower<()> {
        let Some(Place::Cell { cell, late }) = self.places.get(&symbol).copied() else { return Ok(()) };
        let old = self.body.get(cell);
        let ty = self.cx.symbol_type(symbol, span)?;
        let value = self.load_field(old, CELL_VALUE, ty);
        let region = self.cx.region_of_cell(symbol, span)?;
        let new = self.alloc(self.ty(old), region);
        self.store_field(new, CELL_VALUE, value);
        if late {
            let ready = self.load_field(old, CELL_READY, Type::I1);
            self.store_field(new, CELL_READY, ready);
        }
        self.body.set(cell, new);
        Ok(())
    }
}
