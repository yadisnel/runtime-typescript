//! The environment of a class declared in a function (009 FR-009). Such a class is another one each time its
//! declaration runs: its environment holds what its code captures and its static fields, each of its objects points to
//! it, and its constructor and its static members take it.

use rtc_analysis::escape::Region;
use rtc_analysis::model::ClassId;
use rtc_ir::{Field, Type, Value};
use rtc_swc::common::Span;
use rtc_types::ir::SymbolId;

use crate::captures::{declared, own_name};
use crate::classes::environment_field;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::places::Place;
use crate::ssa::index;

/// A class in the code that names it, with its environment when it is declared in a function.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClassRef {
    pub class: ClassId,
    pub environment: Option<Value>,
}

impl ModuleCx<'_> {
    /// The struct of the environment of `class`, and where its code finds each variable it captures.
    fn environment_type(&mut self, class: ClassId) -> Lower<(Type, Vec<(SymbolId, Place)>)> {
        let Some(ast) = self.class_ast(class) else { return Ok((Type::Ptr, Vec::new())) };
        let (mut fields, mut places) = (Vec::new(), Vec::new());
        for (position, symbol) in self.captures.of(ast.span).to_vec().into_iter().enumerate() {
            let field = index(position);
            let ty = self.symbol_type(symbol, ast.span)?;
            let (ty, place) = match self.captures.cells.get(&symbol).copied() {
                Some(cell) => (self.cell_type(ty, cell.start), Place::CapturedCell { field, start: cell.start }),
                None => (ty, Place::Captured(field)),
            };
            fields.push(Field { name: self.symbol_name(symbol), ty, optional: false });
            places.push((symbol, place));
        }
        for (name, ty) in self.static_cells(class, ast.span)? {
            fields.push(Field { name, ty, optional: false });
        }
        let name = format!("{}.@class", self.shared.instances.class_names[class]);
        Ok((self.shape(&name, fields), places))
    }
}

impl FunctionCx<'_, '_> {
    /// Makes the environment of `class`, whose declaration runs here.
    pub fn new_environment(&mut self, class: ClassId, span: Span) -> Lower<Value> {
        let (ty, places) = self.cx.environment_type(class)?;
        // The functions of the class may run at any time, so what it captures is in the heap.
        let object = self.alloc(ty, Region::Heap);
        for (position, (symbol, _)) in places.into_iter().enumerate() {
            let value = self.capture(symbol, span)?;
            self.store_field(object, index(position), value);
        }
        let environment = self.cast(object, &Type::Ptr);
        if let Some(symbol) = self.cx.class_ast(class).and_then(|ast| self.cx.captures.own_name(ast.span)) {
            let name = own_name(self.cx.program(), symbol);
            let var = match self.places.get(&name) {
                Some(Place::Value(var)) => *var,
                _ => self.body.var(Type::Ptr),
            };
            self.body.set(var, environment);
            self.places.insert(name, Place::Value(var));
        }
        Ok(environment)
    }

    /// Lets the function, whose code is in `class`, find what the class captured in `environment`.
    pub fn open_environment(&mut self, class: ClassId, environment: Value) -> Lower<()> {
        let (ty, places) = self.cx.environment_type(class)?;
        self.env = Some(self.cast(environment, &ty));
        self.places.extend(places);
        if let Some(symbol) = self.cx.class_ast(class).and_then(|ast| self.cx.captures.own_name(ast.span)) {
            self.places.insert(own_name(self.cx.program(), symbol), Place::Environment);
        }
        Ok(())
    }

    fn environment_slot(&self, object: Value, class: ClassId) -> u32 {
        let Type::Struct(shape) = self.body.type_of(object) else { return 0 };
        let name = environment_field(class);
        let fields = &self.cx.out.shapes[*shape as usize].fields;
        index(fields.iter().position(|f| f.name == name).unwrap_or_default())
    }

    /// The environment of `class` that `object`, one of its objects seen as such, points to.
    pub fn environment_of_object(&mut self, object: Value, class: ClassId) -> Value {
        let field = self.environment_slot(object, class);
        self.load_field(object, field, Type::Ptr)
    }

    /// Makes `object` one of the class whose environment is `environment`.
    pub fn keep_environment(&mut self, object: Value, class: ClassId, environment: Value) {
        let field = self.environment_slot(object, class);
        self.store_field(object, field, environment);
    }

    /// The superclass of `class`.
    pub fn base_of(&mut self, class: ClassRef, span: Span) -> Lower<ClassRef> {
        let Some(base) = self.cx.program().classes[class.class].base else { return self.fail(span, "`super` here") };
        let Some(environment) = class.environment.filter(|_| self.cx.is_local_class(base)) else {
            return Ok(ClassRef { class: base, environment: None });
        };
        let ast = self.cx.class_ast(class.class);
        let parent = ast.and_then(|ast| self.cx.named(ast.super_class.as_deref()?));
        let (ty, places) = self.cx.environment_type(class.class)?;
        let captured = places.into_iter().find(|(symbol, _)| Some(declared(self.cx.program(), *symbol)) == parent);
        let holder = self.cast(environment, &ty);
        let value = match captured {
            Some((_, Place::CapturedCell { field, .. })) => {
                let cell = self.field_value(holder, field);
                self.field_value(cell, 0)
            }
            Some((_, Place::Captured(field))) => self.field_value(holder, field),
            _ => return self.fail(span, "a class that extends this value"),
        };
        Ok(ClassRef { class: base, environment: Some(value) })
    }

    /// `class`, or its ancestor `ancestor`.
    pub fn ancestor(&mut self, class: ClassRef, ancestor: ClassId, span: Span) -> Lower<ClassRef> {
        let mut current = class;
        while current.class != ancestor {
            current = self.base_of(current, span)?;
        }
        Ok(current)
    }

    /// The value of the field `field` of `object`.
    pub fn field_value(&mut self, object: Value, field: u32) -> Value {
        let ty = self.ty(object);
        let ty = self.cx.field_of(&ty, field as usize);
        self.load_field(object, field, ty)
    }

    /// The environment `environment` of `class`, and the field of it called `name`.
    pub fn environment_cell(&mut self, class: ClassId, environment: Value, name: &str) -> Lower<(Value, u32)> {
        let (ty, _) = self.cx.environment_type(class)?;
        let holder = self.cast(environment, &ty);
        let Type::Struct(shape) = ty else { return Ok((holder, 0)) };
        let fields = &self.cx.out.shapes[shape as usize].fields;
        Ok((holder, index(fields.iter().position(|f| f.name == name).unwrap_or_default())))
    }

    /// Whether `object`, seen as one of `class`, was made by the class whose environment is `environment`.
    pub fn is_of(&mut self, object: Value, class: ClassId, environment: Value) -> Value {
        let own = self.environment_of_object(object, class);
        self.compare(rtc_ir::inst::IntCond::Eq, own, environment)
    }
}
