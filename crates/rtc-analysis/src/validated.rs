//! What a type asks of a value that the program knows nothing of: its kind, the refinements of its brands
//! and, level by level, the types inside. The validators of `rt:validate` and the calls of a type guard are made from
//! it, and the objects they make have a shape for each object type found here.

use std::collections::BTreeSet;

use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{
    CONSTRUCT_KEY, Interner, NUMBER_INDEX_KEY, Predicate, PredicateTarget, Property, STRING_INDEX_KEY, Type, TypeId,
    well_known,
};
use rtc_types::ir::Program;
use rtc_types::numeric::Native;

use crate::called::chosen;
use crate::model::Model;
use crate::subst::{Env, open};
use crate::uses::Uses;

/// The native of `std/web/native.ts` that makes an object of values without checking them.
pub const FROM_VALUES: &str = "fromValues";

/// The interface of the library whose objects are instants.
pub const DATE: &str = "Date";
/// The native of `std/web/native.ts` that makes an object of texts.
pub const FROM_TEXTS: &str = "fromTexts";

/// The natives of `std/validate/native.ts` and of `std/web/native.ts` that take a type argument to validate.
pub const NATIVES: [&str; 5] = [FROM_TEXTS, "isValid", "issuesOf", "madeOf", "schemaText"];

/// The natives of `std/json/native.ts` that read a text as a type argument, or tell the names of its fields.
pub const JSON_NATIVES: [&str; 3] = ["decoded", "decodedAs", "fieldNames"];

/// Whether `name` is one of the functions of the library that take a type.
#[must_use]
pub fn takes_type(name: &str) -> bool {
    NATIVES.contains(&name) || JSON_NATIVES.contains(&name)
}

/// The only property of the type that `std/num/native.ts` gives to the bits of a `decimal`.
pub const DIGITS_KEY: &str = "digits$";
/// The class of `decimal`, by its module and its name.
const DECIMAL: (&str, &str) = ("rt:num/decimal.ts", "decimal");

/// What a value has to be.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Anything.
    Unknown,
    /// `null`.
    Null,
    /// `undefined`.
    Undefined,
    /// `true` or `false`.
    Boolean,
    /// Any number.
    Number,
    /// A number that a native type holds.
    Native(Native),
    /// A `decimal`, which only a text writes: `JSON.parse` rounds a number.
    Decimal,
    /// Any string.
    Text,
    /// This string.
    TextLiteral(String),
    /// A number, by its bits.
    NumberLiteral(u64),
    /// This boolean.
    BooleanLiteral(bool),
    /// An array of values of a type.
    List(TypeId),
    /// An array with a value of each type.
    Tuple(Vec<TypeId>),
    /// An object with these properties.
    Object(Vec<Property>),
    /// A value of one of the types.
    Union(Vec<TypeId>),
    /// An object of the class whose instances have this type.
    Instance(TypeId),
}

impl Kind {
    /// Whether the type has one value.
    #[must_use]
    pub fn is_literal(&self) -> bool {
        matches!(self, Self::TextLiteral(_) | Self::NumberLiteral(_) | Self::BooleanLiteral(_))
    }

    /// Whether the value is an object or an array.
    #[must_use]
    pub fn is_nested(&self) -> bool {
        matches!(self, Self::List(_) | Self::Tuple(_) | Self::Object(_))
    }
}

/// What the brands of `rt:validate` ask besides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refinements {
    /// The least number.
    pub min: Option<f64>,
    /// The greatest number.
    pub max: Option<f64>,
    /// The least graphemes or elements.
    pub min_length: Option<f64>,
    /// The most graphemes or elements.
    pub max_length: Option<f64>,
    /// The regular expressions that match somewhere in the string.
    pub patterns: Vec<String>,
    /// The formats of the string, by the name of their brand.
    pub formats: Vec<String>,
    /// Whether the string loses the white space at its ends.
    pub trim: bool,
    /// Whether the number has no decimals.
    pub integer: bool,
    /// The names of the refinements of the program.
    pub custom: Vec<String>,
}

/// What to do with a type of the objects of a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classes {
    /// No value of `JSON.parse` is one.
    Refused,
    /// The value may be one.
    Taken,
}

/// What a type asks of a value.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// The type, opened.
    pub ty: TypeId,
    /// The kind of value it is.
    pub kind: Kind,
    /// What its brands ask.
    pub refinements: Refinements,
}

/// What `ty` asks of a value.
///
/// # Errors
///
/// The type that no value can be validated against.
pub fn asked(program: &Program, types: &mut Interner, ty: TypeId) -> Result<Asked, TypeId> {
    asked_with(program, types, ty, Classes::Refused)
}

/// The same for a value that may be an object of a class.
///
/// # Errors
///
/// The type that no value can be validated against.
pub fn asked_with(program: &Program, types: &mut Interner, ty: TypeId, classes: Classes) -> Result<Asked, TypeId> {
    let ty = open(types, ty);
    let mut refinements = Refinements::default();
    let mut kinds = Vec::new();
    // Before the program is linked, a `Date` is an interface.
    let is_instance = |types: &Interner| {
        program.class_of_instance(ty).is_some()
            || program.library_interface_in(types, ty).is_some_and(|(name, _)| name == DATE)
    };
    if program.class_of_instance(ty).is_some_and(|class| is_decimal(program, class)) {
        return Ok(Asked { ty, kind: Kind::Decimal, refinements });
    }
    if classes == Classes::Taken && is_instance(types) {
        return Ok(Asked { ty, kind: Kind::Instance(ty), refinements });
    }
    for part in types.conjuncts(ty) {
        let part = open(types, part);
        let kind = kind_of(program, types, part, &mut refinements)?;
        // What is left of a type of brands alone asks nothing.
        if !matches!(&kind, Kind::Object(properties) if properties.is_empty()) {
            kinds.push(kind);
        }
    }
    match kinds.as_slice() {
        [kind] => Ok(Asked { ty, kind: kind.clone(), refinements }),
        _ => Err(ty),
    }
}

/// The kind of a type that is no intersection; the brands of an object type go to `refinements`.
fn kind_of(program: &Program, types: &mut Interner, ty: TypeId, refinements: &mut Refinements) -> Result<Kind, TypeId> {
    Ok(match types.get(ty).clone() {
        Type::Unknown => Kind::Unknown,
        Type::Null => Kind::Null,
        Type::Undefined | Type::Void => Kind::Undefined,
        Type::Boolean => Kind::Boolean,
        Type::Number => Kind::Number,
        Type::Native(native) => Kind::Native(native),
        Type::String => Kind::Text,
        Type::StringLiteral(text) => Kind::TextLiteral(text),
        Type::NumberLiteral(bits) => Kind::NumberLiteral(bits),
        Type::BooleanLiteral(value) => Kind::BooleanLiteral(value),
        Type::EnumMember { value, .. } => match types.get(value).clone() {
            Type::StringLiteral(text) => Kind::TextLiteral(text),
            Type::NumberLiteral(bits) => Kind::NumberLiteral(bits),
            _ => return Err(ty),
        },
        Type::Array { element, .. } => Kind::List(element),
        Type::Tuple { elements, shape, .. } if shape.is_fixed() => Kind::Tuple(elements),
        Type::Union(members) => Kind::Union(types.in_display_order(&members)),
        Type::Object { properties, calls } if calls.is_empty() && !properties.is_empty() => {
            if let Some(class) = program.class_of_instance(ty) {
                // A branded `decimal` is one too.
                return if is_decimal(program, class) { Ok(Kind::Decimal) } else { Err(ty) };
            }
            let (brands, own): (Vec<Property>, Vec<Property>) = types
                .declared_properties(ty)
                .into_iter()
                .partition(|property| property.optional && is_brand(&property.name));
            for brand in brands {
                refinements.add(types, &brand).ok_or(ty)?;
            }
            if own.iter().any(|property| is_no_key(program, &property.name)) {
                return Err(ty);
            }
            Kind::Object(own)
        }
        _ => return Err(ty),
    })
}

fn is_decimal(program: &Program, class: usize) -> bool {
    let class = &program.classes[class];
    let module = program.modules.iter().find(|module| module.file == class.file);
    module.is_some_and(|module| (module.name.as_str(), class.name.as_str()) == DECIMAL)
}

/// Whether `name` is the property of a brand of `rt:validate`.
fn is_brand(name: &str) -> bool {
    matches!(
        name,
        "__min"
            | "__max"
            | "__minLength"
            | "__maxLength"
            | "__pattern"
            | "__format"
            | "__trim"
            | "__integer"
            | "__custom"
    )
}

/// Whether the property `name` is no key that a value of `JSON.parse` may have.
pub(crate) fn is_no_key(program: &Program, name: &str) -> bool {
    matches!(name, NUMBER_INDEX_KEY | STRING_INDEX_KEY | CONSTRUCT_KEY)
        || name.starts_with(['\u{1}', '#'])
        || program.is_symbol_key(name)
}

impl Refinements {
    /// Notes what `brand` asks; none when its type is no literal, nor several.
    fn add(&mut self, types: &Interner, brand: &Property) -> Option<()> {
        let values = types.members(brand.ty);
        let number = || match values.iter().map(|value| types.get(*value)).collect::<Vec<_>>().as_slice() {
            [Type::NumberLiteral(bits)] => Some(f64::from_bits(*bits)),
            _ => None,
        };
        let texts = || {
            let text = |value: &TypeId| match types.get(*value) {
                Type::StringLiteral(text) => Some(text.clone()),
                _ => None,
            };
            // Two literals that differ leave no type.
            values.iter().map(text).collect::<Option<Vec<String>>>().filter(|texts| !texts.is_empty())
        };
        // Each name is a key, so that the names of several brands are together in their intersection.
        let names = || {
            let keys: Vec<String> = types.declared_properties(brand.ty).into_iter().map(|key| key.name).collect();
            let is_known = !keys.is_empty() && !keys.iter().any(|key| key == STRING_INDEX_KEY);
            is_known.then_some(keys)
        };
        match brand.name.as_str() {
            "__min" => self.min = Some(number()?),
            "__max" => self.max = Some(number()?),
            "__minLength" => self.min_length = Some(number()?),
            "__maxLength" => self.max_length = Some(number()?),
            "__pattern" => self.patterns.extend(names()?),
            "__format" => self.formats.extend(texts()?),
            "__custom" => self.custom.extend(names()?),
            "__trim" => self.trim = true,
            _ => self.integer = true,
        }
        Some(())
    }

    /// Whether they ask nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Everything that `ty` asks: itself first and then each type inside, once.
///
/// # Errors
///
/// The type that no value can be validated against.
pub fn reached(program: &Program, types: &mut Interner, ty: TypeId) -> Result<Vec<Asked>, TypeId> {
    reached_with(program, types, ty, Classes::Refused)
}

/// The same for a value that may have objects of classes.
///
/// # Errors
///
/// The type that no value can be validated against.
pub fn reached_with(
    program: &Program,
    types: &mut Interner,
    ty: TypeId,
    classes: Classes,
) -> Result<Vec<Asked>, TypeId> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![ty];
    while let Some(next) = pending.pop() {
        let next = open(types, next);
        if !seen.insert(next) {
            continue;
        }
        let asked = asked_with(program, types, next, classes)?;
        match &asked.kind {
            Kind::List(element) => pending.push(*element),
            Kind::Tuple(inside) | Kind::Union(inside) => pending.extend(inside.iter().rev()),
            Kind::Object(properties) => pending.extend(properties.iter().rev().map(|property| property.ty)),
            _ => {}
        }
        found.push(asked);
    }
    Ok(found)
}

/// The argument of a call that a type guard tells something of, and the type it tells: `value is T` or
/// `asserts value is T`. None for a guard whose type leaves its parts as `unknown`, which any code reads as they are.
#[must_use]
pub fn guarded(
    model: &Model<'_>,
    types: &mut Interner,
    (file, callee, span): (usize, &Expr, Span),
    env: &Env,
) -> Option<(usize, TypeId)> {
    let (at, _) = guarded_argument(model, file, callee)?;
    let told = chosen(model, types, (file, callee, span), env)?.predicate?.ty?;
    let told = open(types, told);
    (!is_loose(types, told)).then_some((at, told))
}

/// The same without the type arguments of the code: the argument and the type as they are written.
#[must_use]
pub fn guarded_argument(model: &Model<'_>, file: usize, callee: &Expr) -> Option<(usize, TypeId)> {
    let types = &model.program.types;
    let (predicate, _) = guard_of(types, model.program.type_of(file, callee)?)?;
    let PredicateTarget::Param(at) = predicate.target else { return None };
    let told = predicate.ty?;
    (!is_loose(types, told)).then_some((at, told))
}

/// The names of the properties of the types that the type guards called in `uses` tell of, and of the types inside: the
/// code that makes a value of such a type reads them of any object.
#[must_use]
pub fn told_names<'m>(model: &'m Model<'_>, uses: &Uses<'_>) -> BTreeSet<&'m str> {
    let types = &model.program.types;
    let guards = uses.calls.iter().filter_map(|call| guarded_argument(model, call.node.file, call.callee()?));
    let mut pending: Vec<TypeId> = guards.map(|(_, told)| told).collect();
    let (mut names, mut seen) = (BTreeSet::new(), BTreeSet::new());
    while let Some(next) = pending.pop() {
        if !seen.insert(next) {
            continue;
        }
        for member in types.members(next) {
            match types.get(member) {
                Type::Object { properties, .. } => {
                    names.extend(properties.iter().map(|property| property.name.as_str()));
                    pending.extend(properties.iter().map(|property| property.ty));
                }
                Type::Array { element, .. } => pending.push(*element),
                Type::Tuple { elements, .. } | Type::Intersection(elements) => pending.extend(elements),
                Type::Instance { generic, args } => {
                    pending.push(types.generic_body(*generic));
                    pending.extend(args);
                }
                _ => {}
            }
        }
    }
    names
}

/// What a call of a function of type `ty` tells, when it is a type guard, and the type of the argument it asks about.
#[must_use]
pub fn guard_of(types: &Interner, ty: TypeId) -> Option<(Predicate, Option<TypeId>)> {
    types.members(ty).into_iter().find_map(|member| {
        let body = match types.get(member) {
            Type::Instance { generic, .. } => types.generic_body(*generic),
            _ => member,
        };
        let Type::Object { calls, .. } = types.get(body) else { return None };
        calls.iter().find_map(|call| {
            let predicate = call.predicate?;
            let PredicateTarget::Param(at) = predicate.target else { return Some((predicate, None)) };
            Some((predicate, call.params.get(at).map(|param| param.ty)))
        })
    })
}

/// Whether a value of type `from` that a type guard accepts as a `told` may have to be made one: nothing says how an
/// `unknown` holds its data.
#[must_use]
pub fn is_made_from(types: &Interner, from: TypeId, told: TypeId) -> bool {
    types.members(from).contains(&well_known::UNKNOWN) && !is_loose(types, told)
}

/// Whether `ty` says nothing of the values inside: `unknown`, `object`, `unknown[]`, `{ name: unknown }`.
fn is_loose(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).into_iter().all(|member| match types.get(member) {
        Type::Unknown | Type::NonPrimitive => true,
        Type::Array { element, .. } => *element == well_known::UNKNOWN,
        Type::Object { properties, calls } => {
            calls.is_empty() && properties.iter().all(|property| property.ty == well_known::UNKNOWN)
        }
        _ => false,
    })
}

/// Whether the values of `ty`, no union, are no objects.
#[must_use]
pub fn is_primitive(types: &Interner, ty: TypeId) -> bool {
    match types.get(ty) {
        Type::EnumMember { .. } => true,
        Type::Intersection(parts) => parts.iter().any(|part| is_primitive(types, *part)),
        ty => {
            ty.is_text()
                || matches!(
                    ty,
                    Type::Null
                        | Type::Undefined
                        | Type::Void
                        | Type::Never
                        | Type::Boolean
                        | Type::BooleanLiteral(_)
                        | Type::Number
                        | Type::NumberLiteral(_)
                        | Type::Native(_)
                        | Type::BigInt
                        | Type::BigIntLiteral(_)
                        | Type::Symbol
                )
        }
    }
}
