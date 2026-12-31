//! The objects that a module of `std/` makes from a type argument, as the groups of a match of `rt:text`:
//! `fieldsOf<Made>()` gives the names of the properties of `Made`, and `recordOf<Made>(values)` an object with a value
//! for each one in that order. `branchOf<Made>(key, value)` gives the object of the union `Made` whose `key` is that name,
//! as the result of a `select` of `rt:sync`.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::Node;
use rtc_analysis::natives::{BRANCH_OF, RECORD_OF};
use rtc_ir::{Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Property, Type as Checked};

use crate::building::Made;
use crate::context::{FunctionCx, Lower};
use crate::keys::Key;
use crate::ssa::index;

/// The function that gives the names of the properties of a type.
const FIELDS_OF: &str = "fieldsOf";
/// The functions of this file.
pub(crate) const RECORDS: [&str; 3] = [FIELDS_OF, RECORD_OF, BRANCH_OF];
/// The properties of what a `select` gives.
const KEY: &str = "key";
const VALUE: &str = "value";

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of the three functions.
    pub fn about_record(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let properties = self.record_properties(span)?;
        match args {
            [key, value] if name == BRANCH_OF => self.branch_of(key, value, span),
            [] if name == FIELDS_OF => Ok(self.field_names(&properties)),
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

    /// The object with `value` of the member of the union whose `key` is `key`, for the call at `span`.
    fn branch_of(&mut self, key: &Expr, value: &Expr, span: Span) -> Lower<Value> {
        let (key, value) = (self.expr(key)?, self.expr(value)?);
        let call = (Node::new(self.cx.file, span), self.cx.arguments());
        let branches = self.cx.shapes().branches.get(&call).cloned().unwrap_or_default();
        let mut keys = Vec::new();
        let mut all = Vec::new();
        for (ty, shape) in branches {
            let properties = self.cx.shared.types.borrow().declared_properties(ty);
            let name = properties.iter().find(|property| property.name == KEY).map(|property| property.ty);
            let name = name.map(|ty| self.cx.shared.types.borrow().get(ty).clone());
            let Some(Checked::StringLiteral(name)) = name else { return self.fail(span, "a branch without a name") };
            keys.push(Key::Text(name));
            all.push(Made { shape, properties });
        }
        if keys.is_empty() {
            // Without branches, no promise of them is there to settle.
            return Ok(self.unforeseen_value(&Type::Ptr));
        }
        self.choose((key, &keys), span, |f, position| {
            let building = f.build(Some(all[position].clone()), (AllocationKind::Native, span))?;
            let name = f.string(&keys[position].name());
            f.put(&building, KEY, name, span)?;
            let field = building.fields.iter().find(|(name, _)| name == VALUE).map(|(_, ty)| ty.clone());
            let Some(field) = field else { return f.fail(span, "a branch without a value") };
            // The promise of this branch gave it, so it is of its type.
            let value = f.convert(value, &field, span)?;
            f.put(&building, VALUE, value, span)?;
            Ok(f.cast(building.object, &Type::Ptr))
        })
    }
}
