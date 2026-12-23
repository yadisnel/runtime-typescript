//! The objects that a module of `std/` makes from a type argument, as the groups of a match of `rt:text` (025 FR-003):
//! `fieldsOf<Made>()` gives the names of the properties of `Made`, and `recordOf<Made>(values)` an object with a value
//! for each one in that order.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::Node;
use rtc_analysis::natives::RECORD_OF;
use rtc_ir::{Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::Property;

use crate::context::{FunctionCx, Lower};
use crate::objects::Made;
use crate::ssa::index;

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of the two functions.
    pub fn about_record(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let properties = self.record_properties(span)?;
        match args {
            [] if name != RECORD_OF => Ok(self.field_names(&properties)),
            [values] if name == RECORD_OF => self.record_of(values, &properties, span),
            _ => self.fail(span, format!("the arguments of `{name}`")),
        }
    }

    /// The properties of the type argument of the call at `span`.
    fn record_properties(&self, span: Span) -> Lower<Vec<Property>> {
        let Some(made) = self.cx.given(span).first().copied() else {
            return self.fail(span, "the properties of no type");
        };
        Ok(self.cx.shared.types.borrow().declared_properties(made))
    }

    fn field_names(&mut self, properties: &[Property]) -> Value {
        let names: Vec<Value> = properties.iter().map(|property| self.string(&property.name)).collect();
        self.list_of(&names)
    }

    fn record_of(&mut self, values: &Expr, properties: &[Property], span: Span) -> Lower<Value> {
        let values = self.expr(values)?;
        let Type::Array(element) = self.ty(values) else { return self.fail(span, "the values of a record") };
        let key = (Node::new(self.cx.file, span), self.cx.arguments());
        let shape = self.cx.shapes().records.get(&key).copied();
        let made = shape.map(|shape| Made { shape, properties: properties.to_vec() });
        let building = self.build(made, (AllocationKind::Native, span))?;
        for (position, property) in properties.iter().enumerate() {
            let at = self.int(Type::I64, i64::from(index(position)));
            let value = self.element(values, at, &element);
            let field = building.fields.iter().find(|(name, _)| *name == property.name);
            let takes_undefined = field.is_some_and(|(_, ty)| self.cx.members(ty).contains(&Type::Undefined));
            let value = if takes_undefined { value } else { self.present(value, span)? };
            self.put(&building, &property.name, value, span)?;
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }
}
