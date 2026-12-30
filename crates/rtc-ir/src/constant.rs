//! The objects that are made before the program runs (015 FR-006): a graph of objects of the types of the module, which
//! a back end lays out in read-only memory.

use crate::func::Module;
use crate::printer::print_item;
use crate::text::Wtf8;
use crate::types::Type;
use crate::typing;

/// Some objects that refer to one another. `load_constant` gives the first one, from which the others are reached.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Constant {
    /// The objects.
    pub objects: Vec<ConstantObject>,
}

/// An object of a shape or an array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantObject {
    /// Its type.
    pub ty: Type,
    /// The value of each field, or of each element.
    pub items: Vec<Item>,
}

/// The value of a field or of an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    /// An optional field that is not present.
    Absent,
    /// `null`.
    Null,
    /// `undefined`.
    Undefined,
    /// A boolean or an integer; one without a sign, by its bits.
    Int(i64),
    /// An `f32`, by its bits.
    F32(u32),
    /// An `f64`, by its bits.
    F64(u64),
    /// A string.
    Str(Wtf8),
    /// The decimal digits of a `bigint`, with a `-` when it is negative.
    BigInt(String),
    /// A `decimal`, by its 128 bits.
    Decimal(u128),
    /// Another object of the constant, or this same one.
    Object(u32),
    /// A value of a union: the index of its member, and the value.
    Member(u32, Box<Item>),
}

impl Constant {
    /// What is wrong in it, for a module that declares the types of its objects.
    #[must_use]
    pub fn problems(&self, module: &Module) -> Vec<String> {
        if self.objects.is_empty() {
            return vec!["it has no objects".to_owned()];
        }
        let wrong = (0..).zip(&self.objects).flat_map(|(at, object): (u32, _)| {
            let wrong = self.check_object(module, object);
            wrong.into_iter().map(move |message| format!("the object {at} {message}"))
        });
        wrong.collect()
    }

    fn check_object(&self, module: &Module, object: &ConstantObject) -> Vec<String> {
        let shape = match &object.ty {
            Type::Array(element) => {
                let wrong = object.items.iter().filter_map(|item| self.misfit(module, item, element));
                return wrong.map(|message| format!("has an element that {message}")).collect();
            }
            Type::Struct(shape) => &module.shapes[*shape as usize],
            ty => return vec![format!("is of type {ty}, not a shape or an array")],
        };
        if shape.fields.len() != object.items.len() {
            return vec![format!("has {} values for {} fields", object.items.len(), shape.fields.len())];
        }
        let present = shape.fields.iter().zip(&object.items);
        let present = present.filter(|(field, item)| !(field.optional && **item == Item::Absent));
        let wrong = present.filter_map(|(field, item)| {
            let message = self.misfit(module, item, &field.ty)?;
            Some(format!("has a field `{}` that {message}", field.name))
        });
        wrong.collect()
    }

    /// Why `item` is not a value of type `ty`.
    fn misfit(&self, module: &Module, item: &Item, ty: &Type) -> Option<String> {
        let fits = match (item, ty) {
            (Item::Null, Type::Null)
            | (Item::Undefined, Type::Undefined)
            | (Item::F32(_), Type::F32)
            | (Item::F64(_), Type::F64)
            | (Item::Str(_), Type::Str)
            | (Item::BigInt(_), Type::BigInt)
            | (Item::Decimal(_), Type::Decimal) => true,
            (Item::Int(value), ty) => typing::constant(ty, *value).is_ok(),
            (Item::Member(member, value), Type::Union(union)) => {
                match module.unions[*union as usize].get(*member as usize) {
                    Some(ty) => return self.misfit(module, value, ty),
                    None => false,
                }
            }
            (Item::Object(id), ty) => match self.objects.get(*id as usize) {
                Some(object) => module.holds(&object.ty, ty),
                None => return Some(format!("is the object {id}, which does not exist")),
            },
            _ => false,
        };
        (!fits).then(|| format!("is `{}`, not a {ty}", print_item(item)))
    }
}

impl Module {
    /// Whether a value of type `ty` can be an object made as `made`: one of the same type, of a subclass, or any one
    /// when the type does not tell.
    #[must_use]
    pub fn holds(&self, made: &Type, ty: &Type) -> bool {
        if made == ty || *ty == Type::Ptr || self.is_iterable(ty) {
            return true;
        }
        let Type::Struct(shape) = made else { return false };
        let parent = self.shapes[*shape as usize].extends;
        parent.is_some_and(|parent| parent < *shape && self.holds(&Type::Struct(parent), ty))
    }
}
