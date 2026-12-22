//! Objects: the shapes 008 gives them, their literals, and the reads and writes of their fields.
//!
//! Object types are structural, so a value of an object type is a `ptr`; the shape shows where a field is read or
//! written, through a cast. When the shapes a type admits hold the field at different places, the code asks the object
//! which shape it has.

use std::collections::HashMap;

use rtc_analysis::collect::{MemberUseKind, Uses};
use rtc_analysis::layout::{Absence, Field as Placed};
use rtc_analysis::model::{ClassId, FunctionKind, Model};
use rtc_analysis::repr::Repr;
use rtc_analysis::shapes::{Shape as ObjectShape, ShapeId, Shapes, literal_properties};
use rtc_ir::inst::ConvertOp;
use rtc_ir::{Field, Op, Type, Value};
use rtc_swc::ast::{Expr, ObjectLit, ObjectPatProp, Pat, Prop, PropName, PropOrSpread, RestPat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Interner, Property, Type as Checked, TypeId};
use rtc_types::ir::{Program, SymbolId};
use rtc_types::walk::{Visit, walk_module, walk_pat};

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::Source;
use crate::ssa::index;

/// The shape of the objects a place of the program makes, with the properties of their type.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    shape: ShapeId,
    properties: Vec<Property>,
}

/// What the analysis of 008 says about the objects of the program.
pub(crate) struct Objects {
    /// The types of the program, with those the analysis adds.
    pub types: Interner,
    shapes: Shapes,
    /// What each object literal and each rest of an object pattern makes.
    made: HashMap<(usize, Span), Made>,
}

impl Objects {
    pub fn new(program: &Program, model: &Model<'_>, symbols: &HashMap<(usize, Span), SymbolId>) -> Self {
        let mut out = Self { types: program.types.clone(), shapes: Shapes::default(), made: HashMap::new() };
        for (class, info) in model.classes.iter().enumerate() {
            if info.as_ref().is_some_and(|info| info.type_params.is_empty()) {
                out.shapes.of_class(model, &mut out.types, class, &Vec::new());
            }
        }
        let of_functions = model.uses.iter().zip(&model.functions).map(|(uses, f)| (f.node.file, uses));
        let of_bindings = model.binding_uses.iter().map(|(symbol, uses)| (program.symbols[*symbol].file, uses));
        let uses: Vec<(usize, &Uses<'_>)> = of_functions.chain(of_bindings).collect();
        for (file, uses) in &uses {
            for (expr, object) in &uses.objects {
                let site = (*file, *expr, *object);
                let shape = out.shapes.of_literal(model, &mut out.types, site, &Vec::new());
                let properties = literal_properties(model, &mut out.types, site, &Vec::new());
                out.made.insert((*file, object.span), Made { shape, properties });
            }
        }
        for module in &program.modules {
            let mut rests = Rests(Vec::new());
            walk_module(&mut rests, &module.ast);
            for rest in rests.0 {
                out.rest(program, symbols, module.file, rest);
            }
        }
        for member in uses.iter().flat_map(|(_, uses)| &uses.members) {
            if let (MemberUseKind::Written, Some(receiver)) = (member.kind, member.receiver) {
                let found = out.properties(&[receiver], &member.name).into_iter().find(|p| p.optional);
                if let Some(property) = found {
                    out.shapes.add_optional(&mut out.types, receiver, &property.name, property.ty);
                }
            }
        }
        out
    }

    /// Records what the rest of an object pattern makes, when it declares a name.
    fn rest(&mut self, program: &Program, symbols: &HashMap<(usize, Span), SymbolId>, file: usize, rest: &RestPat) {
        let Pat::Ident(ident) = &*rest.arg else { return };
        let Some(symbol) = symbols.get(&(file, ident.id.span)) else { return };
        let ty = program.symbols[*symbol].ty;
        if let Some(shape) = self.shapes.of_type(&mut self.types, ty) {
            let properties = self.types.declared_properties(ty);
            self.made.insert((file, rest.span), Made { shape, properties });
        }
    }

    /// The shapes of the program.
    pub fn all(&self) -> &[ObjectShape] {
        &self.shapes.shapes
    }

    /// The shape of the instances of `class`; none for a generic class.
    pub fn class_shape(&self, class: ClassId) -> Option<ShapeId> {
        self.shapes.classes.get(&(class, Vec::new())).copied()
    }

    /// Whether the objects of `shape` have a vtable.
    pub fn has_vtable(&self, shape: ShapeId) -> bool {
        self.shapes.shapes[shape].layout.vtable
    }

    /// How each field of `shape` says that it is absent.
    pub fn absences(&self, shape: ShapeId) -> Vec<Absence> {
        self.shapes.shapes[shape].layout.fields.iter().map(|f| f.absence).collect()
    }

    /// The property `name` of each object type among `receivers`.
    pub fn properties(&self, receivers: &[TypeId], name: &str) -> Vec<Property> {
        let members = receivers.iter().flat_map(|r| self.types.members(*r));
        let named = members.filter_map(|m| match self.types.get(m) {
            Checked::Object { properties, .. } => properties.iter().find(|p| p.name == name).cloned(),
            _ => None,
        });
        named.collect()
    }
}

/// The rests of the object patterns of a module.
struct Rests<'a>(Vec<&'a RestPat>);

impl<'a> Visit<'a> for Rests<'a> {
    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Object(object) = pat {
            self.0.extend(
                object.props.iter().filter_map(|p| if let ObjectPatProp::Rest(r) = p { Some(r) } else { None }),
            );
        }
        walk_pat(self, pat);
    }
}

/// A place of a field: the object seen with a shape that holds it.
pub(crate) struct Slot {
    pub object: Value,
    pub field: u32,
    pub ty: Type,
    pub absence: Absence,
}

/// An object under construction, with the names and the types of its fields.
struct Building {
    object: Value,
    fields: Vec<(String, Type)>,
}

/// The name of a key, when the program writes it.
pub(crate) fn key_text(key: &PropName) -> Option<String> {
    match key {
        PropName::Ident(name) => Some(name.sym.to_string()),
        PropName::Str(text) => text.value.as_str().map(ToOwned::to_owned),
        PropName::Num(number) => Some(number.value.to_string()),
        PropName::Computed(_) | PropName::BigInt(_) => None,
    }
}

impl ModuleCx<'_> {
    pub fn types(&self) -> &Interner {
        &self.shared.objects.types
    }

    /// The type of the field `placed`, whose property has one of the types `of`: `undefined` marks the absence of a
    /// field that holds a pointer.
    fn field_type(&mut self, placed: &Placed, of: &[TypeId], span: Span) -> Lower<Type> {
        let mut members = of.iter().map(|ty| self.value_type(*ty, span)).collect::<Lower<Vec<_>>>()?;
        if placed.absence == Absence::Undefined {
            members.push(Type::Undefined);
        }
        Ok(self.union(&members))
    }

    /// The IR type of `shape`, whose fields have the types that `properties` gives, or else its own.
    fn shape_type(&mut self, shape: ShapeId, properties: &[Property], span: Span) -> Lower<Type> {
        if let Some(class) = self.shared.objects.shapes.shapes[shape].class {
            return self.class_type(class, span);
        }
        let fields = self.fields(shape, properties, span)?;
        Ok(self.shape(&format!("@object.{shape}"), fields))
    }

    /// The fields of `shape`, with the types that `properties` gives, or else its own.
    pub fn fields(&mut self, shape: ShapeId, properties: &[Property], span: Span) -> Lower<Vec<Field>> {
        let shared = self.shared;
        let found = &shared.objects.shapes.shapes[shape];
        let mut fields = Vec::new();
        for placed in &found.layout.fields {
            let named = |p: &&Property| p.name == placed.name;
            let fits = |p: &&Property| named(p) && Repr::of(&shared.objects.types, p.ty) == placed.repr;
            let mut of: Vec<TypeId> = properties.iter().filter(fits).map(|p| p.ty).collect();
            if of.is_empty() {
                of.extend(found.properties.iter().find(named).map(|p| p.ty));
            }
            if of.is_empty() {
                // The two functions of an accessor, `get name` and `set name`, are fields without a property.
                return self.fail(span, "an accessor of an object");
            }
            let ty = self.field_type(placed, &of, span)?;
            fields.push(Field { name: placed.name.clone(), ty, optional: placed.presence.is_some() });
        }
        Ok(fields)
    }
}

impl FunctionCx<'_, '_> {
    /// A value of type `ty` in code no value reaches.
    pub fn never(&mut self, ty: Type) -> Value {
        self.body.end(Op::Unreachable);
        let (block, value) = self.join(ty);
        self.body.go_to(block);
        value
    }

    /// The type a read of `name` gives: `undefined` too when it may be absent. None when the types have no such
    /// property.
    pub fn property_type(&mut self, receivers: &[TypeId], name: &str, span: Span) -> Lower<Option<Type>> {
        let properties = self.cx.shared.objects.properties(receivers, name);
        let mut members = properties.iter().map(|p| self.cx.value_type(p.ty, span)).collect::<Lower<Vec<_>>>()?;
        if properties.iter().any(|p| p.optional) {
            members.push(Type::Undefined);
        }
        Ok(if members.is_empty() { None } else { Some(self.cx.union(&members)) })
    }

    /// Lowers `each` for the place where `object`, of one of the types `receivers`, holds `name`, and joins the
    /// results, of type `result`; it gets no place for an object without the field, and gives none for one the value
    /// cannot be.
    fn per_slot(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        result: &Type,
        mut each: impl FnMut(&mut Self, Option<&Slot>) -> Lower<Option<Value>>,
    ) -> Lower<Value> {
        let objects = &self.cx.shared.objects;
        let ty = self.ty(object);
        let mut views = Vec::new();
        let absent = if let Some(shape) = self.cx.class_of(&ty).and_then(|class| objects.class_shape(class)) {
            views.extend(objects.shapes.shapes[shape].layout.field(name).map(|placed| (ty, placed.clone())));
            false
        } else {
            let (places, absent) = objects.shapes.places(&objects.types, receivers, name);
            let properties = objects.properties(receivers, name);
            for (shape, placed) in places {
                views.push((self.cx.shape_type(shape, &properties, span)?, placed));
            }
            absent
        };
        let Some((first, others)) = views.split_first() else {
            // The program makes no object of these types.
            return Ok(self.never(result.clone()));
        };
        let first_type = self.type_of_field(first, name);
        if !absent && others.iter().all(|v| v.1 == first.1 && self.type_of_field(v, name) == first_type) {
            let slot = self.slot(object, first, name);
            let value = each(self, Some(&slot))?;
            return Ok(value.unwrap_or_else(|| self.never(result.clone())));
        }
        let (join, out) = self.join(result.clone());
        for view in &views {
            let Type::Struct(shape) = view.0 else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let slot = self.slot(object, view, name);
            let value = each(self, Some(&slot))?;
            self.finish_path(join, value);
            self.body.go_to(next);
        }
        let value = if absent { each(self, None)? } else { None };
        self.finish_path(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    fn finish_path(&mut self, join: rtc_ir::BlockId, value: Option<Value>) {
        match value {
            Some(value) => self.body.jump_with(join, value),
            None => self.body.end(Op::Unreachable),
        }
    }

    fn position_of(&self, view: &(Type, Placed), name: &str) -> usize {
        let Type::Struct(shape) = view.0 else { return 0 };
        self.cx.out.shapes[shape as usize].fields.iter().position(|f| f.name == name).unwrap_or_default()
    }

    fn type_of_field(&self, view: &(Type, Placed), name: &str) -> Type {
        let Type::Struct(shape) = view.0 else { return Type::Ptr };
        self.cx.out.shapes[shape as usize].fields[self.position_of(view, name)].ty.clone()
    }

    fn slot(&mut self, object: Value, view: &(Type, Placed), name: &str) -> Slot {
        let object = self.cast(object, &view.0);
        let field = index(self.position_of(view, name));
        Slot { object, field, ty: self.type_of_field(view, name), absence: view.1.absence }
    }

    /// `value`, an object, seen as a `ty`.
    pub fn cast(&mut self, value: Value, ty: &Type) -> Value {
        if self.ty(value) == *ty {
            return value;
        }
        self.body.emit(Op::Convert { op: ConvertOp::Cast, ty: ty.clone(), arg: value }, ty.clone())
    }

    /// The value of the property `name` of `object`.
    pub fn read_property(&mut self, object: Value, receivers: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        let Some(ty) = self.property_type(receivers, name, span)? else {
            return self.fail(span, format!("the member `{name}`"));
        };
        if !self.holders(object, receivers, (name, FunctionKind::Method)).classes.is_empty() {
            return self.fail(span, "a method as a value");
        }
        let member = (name, FunctionKind::Getter);
        let holders = self.holders(object, receivers, member);
        self.by_class(
            object,
            &holders,
            (&ty, span),
            |f, class| f.invoke(object, (class, member), &[], (&ty, span)),
            |f| f.read_field(object, receivers, name, (&ty, span)),
        )
    }

    /// The value of the field `name` of `object`, as a `ty`.
    pub fn read_field(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        name: &str,
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        self.per_slot(object, (receivers, name, span), &ty.clone(), |f, slot| {
            let Some(slot) = slot else {
                if !f.cx.members(ty).contains(&Type::Undefined) {
                    // Only the instances of a class with a getter have no field, and they do not get here.
                    return Ok(None);
                }
                let undefined = f.undefined();
                return f.convert(undefined, ty, span).map(Some);
            };
            if slot.absence != Absence::Bit {
                let value = f.load_field(slot.object, slot.field, slot.ty.clone());
                return f.convert(value, ty, span).map(Some);
            }
            let (join, out) = f.join(ty.clone());
            let (held, missing) = (f.body.block(), f.body.block());
            let has = f.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1);
            f.body.branch(has, held, missing);
            f.body.go_to(held);
            let value = f.load_field(slot.object, slot.field, slot.ty.clone());
            let value = f.convert(value, ty, span)?;
            f.body.jump_with(join, value);
            f.body.go_to(missing);
            let undefined = f.undefined();
            let undefined = f.convert(undefined, ty, span)?;
            f.body.jump_with(join, undefined);
            f.body.go_to(join);
            Ok(Some(out))
        })
    }

    /// Stores `value` in the property `name` of `object`.
    pub fn write_property(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        name: &str,
        value: Value,
        span: Span,
    ) -> Lower<()> {
        let member = (name, FunctionKind::Setter);
        let holders = self.holders(object, receivers, member);
        self.by_class(
            object,
            &holders,
            (&Type::Undefined, span),
            |f, class| f.invoke(object, (class, member), &[value], (&Type::Undefined, span)),
            |f| {
                f.per_slot(object, (receivers, name, span), &Type::Undefined, |f, slot| {
                    let Some(slot) = slot else { return Ok(None) };
                    let value = f.fitted(value, &slot.ty, span)?;
                    f.store_field(slot.object, slot.field, value);
                    Ok(Some(f.undefined()))
                })
            },
        )?;
        Ok(())
    }

    /// Stores `undefined` in the fields of a new `object` that hold it, since the zeroed memory of the allocation means
    /// `null`: those that mark their absence with it, and among those that `starts` accepts the ones whose type has it.
    pub fn start_fields(
        &mut self,
        object: Value,
        absences: &[Absence],
        starts: impl Fn(Absence) -> bool,
        span: Span,
    ) -> Lower<()> {
        let Type::Struct(shape) = self.ty(object) else { return Ok(()) };
        for (position, absence) in absences.iter().enumerate() {
            let ty = self.cx.out.shapes[shape as usize].fields[position].ty.clone();
            if *absence == Absence::Undefined || (starts(*absence) && self.cx.members(&ty).contains(&Type::Undefined)) {
                let undefined = self.undefined();
                let value = self.convert(undefined, &ty, span)?;
                self.store_field(object, index(position), value);
            }
        }
        Ok(())
    }

    /// `value` as a `ty` that holds everything it can be: a wider type sees the same object in TypeScript, and a field
    /// or an element of the narrower one has no room for the rest.
    pub fn fitted(&mut self, value: Value, ty: &Type, span: Span) -> Lower<Value> {
        let from = self.ty(value);
        if self.cx.members(&from).iter().any(|m| !self.cx.fits(m, ty)) {
            return self.fail(span, format!("a write of {from} where a {ty} is kept"));
        }
        self.convert(value, ty, span)
    }

    /// Whether `object` holds the property `name`, and what `then` does with its value when it does.
    fn when_present(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        mut then: impl FnMut(&mut Self, Value) -> Lower<()>,
    ) -> Lower<()> {
        self.per_slot(object, (receivers, name, span), &Type::Undefined, |f, slot| {
            let Some(slot) = slot else { return Ok(Some(f.undefined())) };
            let next = f.body.block();
            let has = match slot.absence {
                Absence::Never => f.boolean(true),
                Absence::Bit => f.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1),
                Absence::Undefined => {
                    let value = f.load_field(slot.object, slot.field, slot.ty.clone());
                    f.holds(value, |member| *member != Type::Undefined)
                }
            };
            let held = f.body.block();
            f.body.branch(has, held, next);
            f.body.go_to(held);
            let mut value = f.load_field(slot.object, slot.field, slot.ty.clone());
            if slot.absence == Absence::Undefined {
                value = f.present(value, span)?;
            }
            then(f, value)?;
            f.body.jump(next);
            f.body.go_to(next);
            Ok(Some(f.undefined()))
        })?;
        Ok(())
    }

    /// A new object of the shape the literal or the pattern at `span` makes. A field that marks its absence with
    /// `undefined` starts with it, since the zeroed memory of the allocation means `null`.
    fn build(&mut self, span: Span) -> Lower<Building> {
        let shared = self.cx.shared;
        let Some(made) = shared.objects.made.get(&(self.cx.file, span)) else {
            return self.fail(span, "an object without a shape");
        };
        let ty = self.cx.shape_type(made.shape, &made.properties, span)?;
        let object = self.alloc(ty.clone());
        let Type::Struct(shape) = ty else { return self.fail(span, "an object without a shape") };
        let absences = shared.objects.absences(made.shape);
        self.start_fields(object, &absences, |_| false, span)?;
        let fields = self.cx.out.shapes[shape as usize].fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
        Ok(Building { object, fields })
    }

    fn put(&mut self, building: &Building, name: &str, value: Value, span: Span) -> Lower<()> {
        let Some(position) = building.fields.iter().position(|(n, ..)| n == name) else {
            return self.fail(span, format!("the field `{name}`"));
        };
        let value = self.fitted(value, &building.fields[position].1, span)?;
        self.store_field(building.object, index(position), value);
        Ok(())
    }

    /// Copies to the object the fields it has in common with `source`.
    fn copy(&mut self, building: &Building, source: Value, receivers: &[TypeId], span: Span) -> Lower<()> {
        for (name, ..) in &building.fields {
            let objects = &self.cx.shared.objects;
            if objects.properties(receivers, name).is_empty() {
                continue;
            }
            // A method is not a field of its object, so there is nothing to copy.
            if objects.shapes.places(&objects.types, receivers, name).0.is_empty() {
                continue;
            }
            self.when_present(source, (receivers, name, span), |f, value| f.put(building, name, value, span))?;
        }
        Ok(())
    }

    /// What the rest of an object pattern gives: a new object with the fields the pattern does not name.
    pub fn object_rest(&mut self, source: Value, receivers: &[TypeId], rest: &RestPat) -> Lower<Value> {
        let building = self.build(rest.span)?;
        self.copy(&building, source, receivers, rest.span)?;
        Ok(self.cast(building.object, &Type::Ptr))
    }

    pub fn object_literal(&mut self, literal: &ObjectLit) -> Lower<Value> {
        let building = self.build(literal.span)?;
        for prop in &literal.props {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let receivers = [self.checked(&spread.expr)?];
                    let source = self.expr(&spread.expr)?;
                    if self.ty(source) != Type::Ptr {
                        return self.fail(spread.expr.span(), "a spread of a value that is not always an object");
                    }
                    self.copy(&building, source, &receivers, spread.expr.span())?;
                }
                PropOrSpread::Prop(prop) => self.property(&building, prop, literal.span)?,
            }
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    fn property(&mut self, building: &Building, prop: &Prop, literal: Span) -> Lower<()> {
        let span = prop.span();
        let (name, value) = match prop {
            Prop::Shorthand(ident) => {
                let expr = Expr::Ident(ident.clone());
                (ident.sym.to_string(), self.expr(&expr)?)
            }
            Prop::KeyValue(pair) => {
                let Some(name) = key_text(&pair.key) else { return self.fail(pair.key.span(), "a computed key") };
                (name, self.expr(&pair.value)?)
            }
            Prop::Method(method) => {
                let Some(name) = key_text(&method.key) else { return self.fail(method.key.span(), "a computed key") };
                let Some(source) = Source::function(&method.function) else {
                    return self.fail(span, "a method without a body");
                };
                let made = &self.cx.shared.objects.made[&(self.cx.file, literal)];
                let ty = made.properties.iter().find(|p| p.name == name).map(|p| p.ty);
                let types = self.cx.types();
                let calls = |id: &TypeId| matches!(types.get(*id), Checked::Object { calls, .. } if !calls.is_empty());
                let Some(ty) = ty.and_then(|ty| types.members(ty).into_iter().find(calls)) else {
                    return self.fail(span, "a method without a type");
                };
                (name.clone(), self.closure(&format!("{}.{name}", self.name), &source, ty)?)
            }
            Prop::Assign(_) | Prop::Getter(_) | Prop::Setter(_) => return self.fail(span, "an accessor of an object"),
        };
        self.put(building, &name, value, span)
    }
}
