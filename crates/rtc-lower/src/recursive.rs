//! Types that name themselves, `interface Lazy { (): Lazy }`.
//!
//! A signature, the element of an array and the elements of a tuple are part of the IR type, which has to end. Where
//! such a type names itself, the IR has a shape of its own with the value in its only field. The conversion to that shape
//! makes the object, and the one from it reads the field.

use rtc_ir::{Field, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::context::{FunctionCx, Lower, ModuleCx};

/// How many types may be inside one another before the type is taken for one that grows without end.
const DEEPEST: usize = 64;

impl ModuleCx<'_> {
    /// The IR type `of` gives the checker's type `id`; inside it, `id` is the shape that holds one of its values.
    pub fn naming_itself(&mut self, id: TypeId, span: Span, of: impl FnOnce(&mut Self) -> Lower<Type>) -> Lower<Type> {
        if self.open_types.contains(&id) {
            return Ok(self.holder(id));
        }
        if self.open_types.len() == DEEPEST {
            return self.fail(span, "a type that has a larger one of its own inside");
        }
        self.open_types.push(id);
        let ty = of(self);
        self.open_types.pop();
        if self.open_types.is_empty() {
            self.fill_holders(span)?;
        }
        ty
    }

    /// Gives each new shape its field. Inside another of those types a type has a second form, so the field has the one
    /// that the type has alone: the shape is the same in every module, whatever each of them needs first.
    fn fill_holders(&mut self, span: Span) -> Lower<()> {
        while let Some(id) = self.unfilled.pop() {
            let ty = self.value_type(id, span)?;
            let shape = self.holders[&id];
            self.out.shapes[shape as usize].fields.push(Field { name: "value".to_owned(), ty, optional: false });
        }
        Ok(())
    }

    /// The shape that holds a value of the checker's type `id`.
    fn holder(&mut self, id: TypeId) -> Type {
        if let Some(shape) = self.holders.get(&id) {
            return Type::Struct(*shape);
        }
        // Every module that has the type gives its shape the same name.
        let name = self.shared.types.borrow().structure_name(id);
        let ty = self.shape(&format!("@recursive.{name}"), Vec::new());
        if let Type::Struct(shape) = ty {
            self.holders.insert(id, shape);
            self.unfilled.push(id);
        }
        ty
    }

    /// The type of the value an object of the shape `ty` holds, if it is one of those shapes.
    pub fn held(&self, ty: &Type) -> Option<Type> {
        let Type::Struct(shape) = ty else { return None };
        let is_holder = self.holders.values().any(|holder| holder == shape);
        self.out.shapes[*shape as usize].fields.first().filter(|_| is_holder).map(|field| field.ty.clone())
    }

    /// The member of `target` that holds a value a `source` can be, with the type of that value.
    fn holder_in(&self, source: &Type, target: &Type) -> Option<(Type, Type)> {
        let mut holders = self.members(target).into_iter().filter_map(|m| self.held(&m).map(|held| (m, held)));
        holders.find(|(_, held)| self.fits(source, held))
    }

    /// Whether a `member` can be a `target` through one of those shapes. Two types that name themselves have the same pair
    /// inside, as the lists of `A = string | A[]` and of `B = string | number | B[]`: what is being asked is taken for
    /// true there, and what is beside it answers.
    pub fn fits_held(&self, member: &Type, target: &Type) -> bool {
        let pair = (member.clone(), target.clone());
        if self.compared.borrow().contains(&pair) {
            return true;
        }
        self.compared.borrow_mut().push(pair);
        let fits =
            self.held(member).is_some_and(|held| self.fits(&held, target)) || self.holder_in(member, target).is_some();
        self.compared.borrow_mut().pop();
        fits
    }
}

impl FunctionCx<'_, '_> {
    /// `value` as a `target`, when that holds it in one of those shapes.
    pub fn in_holder(&mut self, value: Value, target: &Type, span: Span) -> Lower<Option<Value>> {
        let source = self.ty(value);
        let Some((holder, held)) = self.cx.holder_in(&source, target) else { return Ok(None) };
        let inner = self.convert(value, &held, span)?;
        let object = self.alloc_beside(holder, inner);
        self.store_field(object, 0, inner);
        self.convert(object, target, span).map(Some)
    }

    /// `value` with what those shapes hold in their place.
    pub fn unheld(&mut self, value: Value, span: Span) -> Lower<Value> {
        let members = self.cx.members(&self.ty(value));
        if !members.iter().any(|member| self.cx.held(member).is_some()) {
            return Ok(value);
        }
        let members: Vec<Type> = members.iter().map(|m| self.cx.held(m).unwrap_or_else(|| m.clone())).collect();
        let ty = self.cx.union(&members);
        self.convert(value, &ty, span)
    }

    /// `value`, what `expr` gives, out of the shape that holds it.
    pub fn out_of_holder(&mut self, value: Value, expr: &rtc_swc::ast::Expr) -> Lower<Value> {
        let ty = self.ty(value);
        if !self.cx.members(&ty).iter().any(|member| self.cx.held(member).is_some()) {
            return Ok(value);
        }
        let ty = self.type_at(expr)?;
        self.convert(value, &ty, rtc_swc::common::Spanned::span(expr))
    }
}
