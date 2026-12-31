//! The objects that a literal, the rest of a pattern or a call makes: their shape and the values of their fields.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::inherited::rest_properties;
use rtc_analysis::model::Node;
use rtc_analysis::shapes::{GETTER, SETTER, ShapeId, literal_properties, rest_type};
use rtc_ir::{Type, Value};
use rtc_swc::ast::{Expr, ObjectLit, Prop, RestPat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::Property;

use crate::context::{FunctionCx, Lower};
use crate::functions::Source;
use crate::ssa::index;

/// The shape of the objects a place of the program makes, with the properties of their type.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    pub shape: ShapeId,
    pub properties: Vec<Property>,
}

/// An object under construction, with the names and the types of its fields.
pub(crate) struct Building {
    pub object: Value,
    pub fields: Vec<(String, Type)>,
    pub properties: Vec<Property>,
}

impl FunctionCx<'_, '_> {
    /// What the literal `expr` makes.
    pub fn made_by_literal(&self, expr: &Expr, literal: &ObjectLit) -> Option<Made> {
        let (file, arguments) = (self.cx.file, self.cx.arguments());
        let shape = *self.cx.shapes().literals.get(&(Node::new(file, literal.span), arguments))?;
        let types = &mut *self.cx.shared.types.borrow_mut();
        let properties = literal_properties(self.cx.shared.model, types, (file, expr, literal), &self.cx.env);
        Some(Made { shape, properties })
    }

    /// What the rest `rest` of an object pattern makes.
    pub fn made_by_rest(&self, rest: &RestPat) -> Option<Made> {
        let (file, arguments) = (self.cx.file, self.cx.arguments());
        let shape = *self.cx.shapes().rests.get(&(Node::new(file, rest.span), arguments))?;
        let ty = self.cx.concrete(rest_type(self.cx.shared.model, file, rest)?);
        Some(Made { shape, properties: rest_properties(&self.cx.shared.types.borrow(), ty) })
    }

    /// A new object of the shape `made`, which the literal, the pattern or the call at `span` makes. A field that marks
    /// its absence with `undefined` starts with it, since the zeroed memory of the allocation means `null`.
    pub fn build(&mut self, made: Option<Made>, (kind, span): (AllocationKind, Span)) -> Lower<Building> {
        let region = self.cx.region_of(kind, span)?;
        self.build_in(made, region, span)
    }

    /// The same in `region`.
    pub fn build_in(
        &mut self,
        made: Option<Made>,
        region: rtc_analysis::escape::Region,
        span: Span,
    ) -> Lower<Building> {
        let Some(made) = made else { return self.fail(span, "an object without a shape") };
        let ty = self.cx.shape_type(made.shape, &made.properties, span)?;
        let object = self.alloc(ty.clone(), region);
        let Type::Struct(shape) = ty else { return self.fail(span, "an object without a shape") };
        let absences = self.cx.absences(made.shape);
        self.start_fields(object, &absences, |_| false, span)?;
        let fields = self.cx.out.shapes[shape as usize].fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
        Ok(Building { object, fields, properties: made.properties })
    }

    pub fn put(&mut self, building: &Building, name: &str, value: Value, span: Span) -> Lower<()> {
        let Some(position) = building.fields.iter().position(|(n, ..)| n == name) else {
            return self.fail(span, format!("the field `{name}`"));
        };
        let ty = &building.fields[position].1;
        let value = self.fresh_as(value, ty, span)?.unwrap_or(value);
        let value = self.fitted(value, ty, span)?;
        self.store_field(building.object, index(position), value);
        Ok(())
    }

    pub fn property(&mut self, building: &Building, prop: &Prop) -> Lower<()> {
        let span = prop.span();
        let (name, value) = match prop {
            Prop::Shorthand(ident) => {
                let expr = Expr::Ident(ident.clone());
                (ident.sym.to_string(), self.expr(&expr)?)
            }
            Prop::KeyValue(pair) => {
                let name = self.key_of(&pair.key)?;
                (name, self.expr(&pair.value)?)
            }
            Prop::Method(method) => {
                let name = self.key_of(&method.key)?;
                let Some(source) = Source::function(&method.function) else {
                    return self.fail(span, "a method without a body");
                };
                let ty = building.properties.iter().find(|p| p.name == name).map(|p| self.cx.concrete(p.ty));
                let Some(ty) = ty.and_then(|ty| self.cx.callable(ty)) else {
                    return self.fail(span, "a method without a type");
                };
                let ty = self.cx.coroutine_type(&source, ty)?;
                (name.clone(), self.closure(&format!("{}.{name}", self.name), &source, ty)?)
            }
            Prop::Getter(getter) => return self.accessor_property(building, (&getter.key, &getter.function), GETTER),
            Prop::Setter(setter) => return self.accessor_property(building, (&setter.key, &setter.function), SETTER),
            Prop::Assign(_) => return self.fail(span, "a default outside a pattern"),
        };
        self.put(building, &name, value, span)
    }
}
