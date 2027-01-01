//! The typed value that a validator gives: it is made again from a value that the check found right, since an
//! object of `JSON.parse` has its properties in a table and one of the program in a struct. Everything goes to the
//! heap: what is inside may live as long as what was given.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::validated::{Asked, Kind};
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Property, TypeId};

use crate::building::Made;
use crate::context::{FunctionCx, Lower};
use crate::functions::emit;
use crate::integers::ir_type;
use crate::ssa::index;
use crate::validate_gen::{Walk, objects_of};
use crate::validate_wide::wide;

impl FunctionCx<'_, '_> {
    /// The `ty` that `value`, an `unknown` that its validator found right, is. `refine` runs the refinements of the
    /// program, which the members of a union may need to be told apart.
    pub fn made_of(&mut self, value: Value, ty: TypeId, refine: Option<Value>, span: Span) -> Lower<Value> {
        let asked = self.cx.asked(ty, span)?;
        let target = self.cx.value_type(asked.ty, span)?;
        let held = match &asked.kind {
            Kind::Unknown => value,
            Kind::Null => self.payload(value, &Type::Null),
            Kind::Undefined => self.payload(value, &Type::Undefined),
            Kind::Boolean | Kind::BooleanLiteral(_) => self.payload(value, &Type::I1),
            Kind::Number | Kind::NumberLiteral(_) => self.number_held(value),
            Kind::Native(native) if wide(&asked).is_some() => self.wide_integer(value, *native, span)?,
            Kind::Instance(_) | Kind::Decimal => {
                let object = self.payload(value, &Type::Ptr);
                self.cast(object, &target)
            }
            Kind::Native(native) => {
                let number = self.number_held(value);
                self.widened(number, &ir_type(*native))
            }
            Kind::Text | Kind::TextLiteral(_) => {
                let text = self.payload(value, &Type::Str);
                if asked.refinements.trim { self.trimmed(text) } else { text }
            }
            _ => {
                let function = self.maker(&asked, &target, refine, span)?;
                let args = [value].into_iter().chain(refine).collect();
                return Ok(self.call_op(Op::Call { function, args }, target));
            }
        };
        self.convert(held, &target, span)
    }

    /// The name of the function that makes the values of a type with parts. It is made the first time.
    fn maker(&mut self, asked: &Asked, target: &Type, refine: Option<Value>, span: Span) -> Lower<String> {
        let with = if refine.is_some() { "" } else { ".plain" };
        let short = self.cx.short_name(asked.ty);
        let name = format!("{}#@made{with}.{short}", self.cx.out.name);
        if !self.cx.made.insert(name.clone()) {
            return Ok(name);
        }
        let params = [self.cx.unknown()].into_iter().chain(refine.map(|refine| self.ty(refine))).collect();
        let signature = Signature::new(params, target.clone());
        emit(self.cx, name.clone(), span, &signature, None, |f, params| {
            let (value, refine) = (params[0], params.get(1).copied());
            let made = match &asked.kind {
                Kind::Object(properties) => f.made_object(value, (asked.ty, properties), refine, span)?,
                Kind::List(element) => f.made_list(value, *element, target, refine, span)?,
                Kind::Tuple(elements) => f.made_tuple(value, elements, target, refine, span)?,
                Kind::Union(members) => return f.return_member(value, members, target, refine, span),
                _ => return f.fail(span, "a value without parts"),
            };
            let made = f.convert(made, target, span)?;
            f.body.end(Op::Return(Some(made)));
            Ok(())
        })?;
        Ok(name)
    }

    fn made_object(
        &mut self,
        value: Value,
        (ty, properties): (TypeId, &[Property]),
        refine: Option<Value>,
        span: Span,
    ) -> Lower<Value> {
        let object = self.payload(value, &Type::Ptr);
        let shape = self.cx.shapes().validated.get(&ty).copied();
        let all = self.cx.shared.types.borrow().declared_properties(ty);
        let building = self.build_in(shape.map(|shape| Made { shape, properties: all }), Decision::Heap, span)?;
        for property in properties {
            let key = self.string(&property.name);
            let held = self.property_of(object, key, span)?;
            let next = self.body.block();
            if property.optional {
                let there = self.body.block();
                let is_missing = self.holds(held, |member| *member == Type::Undefined);
                self.body.branch(is_missing, next, there);
                self.body.go_to(there);
            }
            let made = self.made_of(held, property.ty, refine, span)?;
            self.put(&building, &property.name, made, span)?;
            self.body.jump(next);
            self.body.go_to(next);
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    fn made_list(
        &mut self,
        value: Value,
        element: TypeId,
        target: &Type,
        refine: Option<Value>,
        span: Span,
    ) -> Lower<Value> {
        let Type::Array(held) = target else { return self.fail(span, "this array of a validator") };
        let object = self.payload(value, &Type::Ptr);
        let list = self.unknown_list(object);
        let length = self.length(list);
        let made = self.new_array(held, length, Decision::Heap);
        let unknown = self.cx.unknown();
        self.each_below(length, |f, at| {
            let one = f.element(list, at, &unknown);
            let one = f.made_of(one, element, refine, span)?;
            let one = f.fitted(one, held, span)?;
            f.push(made, one);
            Ok(())
        })?;
        Ok(made)
    }

    fn made_tuple(
        &mut self,
        value: Value,
        elements: &[TypeId],
        target: &Type,
        refine: Option<Value>,
        span: Span,
    ) -> Lower<Value> {
        let object = self.payload(value, &Type::Ptr);
        let list = self.unknown_list(object);
        let made = self.alloc(target.clone(), Decision::Heap);
        let unknown = self.cx.unknown();
        for (position, element) in elements.iter().enumerate() {
            let at = self.int(Type::I64, i64::from(index(position)));
            let one = self.element(list, at, &unknown);
            let one = self.made_of(one, *element, refine, span)?;
            let one = self.fitted(one, &self.cx.field_of(target, position), span)?;
            self.store_field(made, index(position), one);
        }
        Ok(made)
    }

    /// Returns the value of the first member of a union that `value` is. The property that tells its objects apart says
    /// which one without looking at the parts, that the check found right; an object of a class may have it too.
    fn return_member(
        &mut self,
        value: Value,
        members: &[TypeId],
        target: &Type,
        refine: Option<Value>,
        span: Span,
    ) -> Lower<()> {
        let depth = self.int(Type::I64, 0);
        let asked = members.iter().map(|ty| self.cx.asked(*ty, span)).collect::<Lower<Vec<_>>>()?;
        let told = self.cx.discriminant(&objects_of(&asked), span)?;
        let mut literals = told.iter().flat_map(|(name, literals)| literals.iter().map(move |literal| (name, literal)));
        let has_classes = asked.iter().any(|one| matches!(one.kind, Kind::Instance(_) | Kind::Decimal));
        for one in &asked {
            let next = self.body.block();
            let literal = if matches!(one.kind, Kind::Object(_)) { literals.next() } else { None };
            if let Some((name, literal)) = literal {
                self.go_on_with(value, (name, literal), next, span)?;
            }
            if literal.is_none() || has_classes {
                let walk = Walk { notes: None, depth, refine, work: None };
                let is_one = self.is_valid(value, one.ty, walk, span)?;
                let yes = self.body.block();
                self.body.branch(is_one, yes, next);
                self.body.go_to(yes);
            }
            let made = self.made_of(value, one.ty, refine, span)?;
            let made = self.convert(made, target, span)?;
            self.body.end(Op::Return(Some(made)));
            self.body.go_to(next);
        }
        self.body.end(Op::Unreachable);
        Ok(())
    }
}
