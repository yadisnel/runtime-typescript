//! How the values of a type go through the network (`contracts/wire.md`): what JSON does not have is written as
//! something that it has. `wire/code.rs` writes the functions that do it.

use std::collections::HashMap;

use crate::binder::Checker;
use crate::inferred_members;
use crate::intern::{Place, Property, Type, TypeId, is_signature_key, well_known};
use crate::numeric::Native;

mod code;
mod form;

pub(crate) use code::{Coder, PARTS};
pub(crate) use form::Former;
pub use form::{WireForm, WireMember, WirePart};

/// The interfaces of the library whose objects have a form.
const INTERFACES: [&str; 7] = ["Date", "Map", "ReadonlyMap", "ReadonlySet", "Set", "URL", "Uint8Array"];
/// The classes of the standard library whose objects have a form: their modules and their names.
const DECIMAL: (&str, &str) = ("rt:num/decimal.ts", "decimal");
const COLLECTIONS: &str = "rt:collections/";
/// The properties of the brands of `rt:validate`.
const BRANDS: [&str; 9] =
    ["__custom", "__format", "__integer", "__max", "__maxLength", "__min", "__minLength", "__pattern", "__trim"];

/// The kinds of value of JSON that the form of a type takes.
const NULL: u8 = 1;
const BOOLEAN: u8 = 2;
const NUMBER: u8 = 4;
/// The texts that a type names one by one.
const LITERAL: u8 = 8;
/// The texts of the numbers that JSON does not have.
const SPECIAL: u8 = 16;
/// Any text.
const TEXT: u8 = 32;
const LIST: u8 = 64;
const OBJECT: u8 = 128;
const SPECIALS: [&str; 4] = ["NaN", "Infinity", "-Infinity", "-0"];

/// A type whose values have no form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    /// The properties that lead to it, with a point between them.
    pub path: String,
    pub ty: TypeId,
}

/// A type without parts whose values are something else in JSON.
#[derive(Debug, PartialEq, Eq)]
struct Scalar {
    /// Its name, also for `instanceof`.
    name: &'static str,
    /// What it is in the text, for whoever reads it and for whoever writes it.
    read: &'static str,
    written: &'static str,
    reads: &'static str,
    writes: &'static str,
    kinds: u8,
    /// What `typeof` says of it; `object` for one that `instanceof` tells.
    kind: &'static str,
}

const fn scalar(
    name: &'static str,
    kind: &'static str,
    read: &'static str,
    [reads, writes]: [&'static str; 2],
) -> Scalar {
    Scalar { name, read, written: "string", reads, writes, kinds: TEXT, kind }
}

const NUMBERS: Scalar = Scalar {
    name: "number",
    read: "number | Special",
    written: "number | Special",
    reads: "readNumber",
    writes: "writeNumber",
    kinds: NUMBER | SPECIAL,
    kind: "number",
};
const SINGLES: Scalar =
    Scalar { name: "f32", read: "f32 | Special", reads: "readSingle", writes: "writeSingle", ..NUMBERS };
const LONGS: Scalar = scalar("i64", "number", "LongText", ["readLong", "writeLong"]);
const UNSIGNED: Scalar = scalar("u64", "number", "UnsignedText", ["readUnsigned", "writeUnsigned"]);
const BIGS: Scalar = scalar("bigint", "bigint", "BigText", ["readBig", "writeBig"]);
const DECIMALS: Scalar = scalar("decimal", "object", "DecimalText", ["readDecimal", "writeDecimal"]);
const URLS: Scalar = scalar("URL", "object", "UrlText", ["readUrl", "writeUrl"]);
const BYTES: Scalar = scalar("Uint8Array", "object", "BytesText", ["readBytes", "writeBytes"]);
const DATES: Scalar = Scalar {
    name: "Date",
    read: "number | null",
    written: "number | null",
    reads: "readDate",
    writes: "writeDate",
    kinds: NUMBER | NULL,
    kind: "object",
};

/// What the values of a type are.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// The same in JSON: the text of the type, the kinds of its values and what `typeof` says of them.
    Plain {
        text: String,
        kinds: u8,
        kind: &'static str,
    },
    Scalar(&'static Scalar),
    List(TypeId),
    Tuple(Vec<TypeId>),
    /// A collection of keys with values, or of items, by the name of its class.
    Collection {
        name: String,
        parts: Vec<TypeId>,
    },
    Object(Vec<Property>),
    Union(Vec<TypeId>),
    /// A type with brands, and their text.
    Branded {
        base: TypeId,
        brands: String,
    },
}

impl Shape {
    fn plain(text: impl Into<String>, kinds: u8, kind: &'static str) -> Self {
        Self::Plain { text: text.into(), kinds, kind }
    }

    /// The types inside, with the names of the properties that have them.
    fn parts(self) -> Vec<(String, TypeId)> {
        let unnamed = |parts: Vec<TypeId>| parts.into_iter().map(|part| (String::new(), part)).collect();
        match self {
            Self::Plain { .. } | Self::Scalar(_) => Vec::new(),
            Self::List(part) | Self::Branded { base: part, .. } => unnamed(vec![part]),
            Self::Tuple(parts) | Self::Collection { parts, .. } | Self::Union(parts) => unnamed(parts),
            Self::Object(properties) => {
                let own = properties.into_iter().filter(|property| !is_brand(property));
                own.map(|property| (property.name, property.ty)).collect()
            }
        }
    }
}

/// The shapes of the types of a program.
struct Shapes<'c> {
    checker: &'c mut Checker,
    /// The generic type of each interface of [`INTERFACES`], by its name.
    interfaces: HashMap<String, u32>,
}

impl crate::intern::Interner {
    /// The type that the brands of `rt:validate` are of, when `parts`, those of an intersection, are one type with brands.
    pub fn without_brands(&mut self, parts: &[TypeId]) -> Option<TypeId> {
        let mut own = parts.iter().copied().filter(|part| {
            let brands = self.object_properties(*part).unwrap_or_default();
            brands.is_empty() || !brands.iter().all(is_brand)
        });
        let base = own.next();
        base.filter(|_| own.next().is_none())
    }
}

impl<'c> Shapes<'c> {
    fn new(checker: &'c mut Checker) -> Self {
        let interfaces = crate::interfaces_of(checker, INTERFACES.into_iter());
        Self { checker, interfaces }
    }

    /// `ty` as the checker reads its members.
    fn expanded(&mut self, ty: TypeId) -> TypeId {
        let opened = self.checker.opened(ty);
        self.checker.types.expand(opened)
    }

    /// What the values of `ty` are; the error is `ty`, when they have no form.
    fn of(&mut self, ty: TypeId) -> Result<Shape, Refused> {
        let object = self.expanded(ty);
        let refused = Refused { path: String::new(), ty };
        if let Some(shape) = self.of_library(ty, object) {
            return Ok(shape);
        }
        if self.checker.types.class_place(object).is_some() {
            return self.of_class(object).ok_or(refused);
        }
        Ok(match self.checker.types.get(object).clone() {
            Type::Null => Shape::plain("null", NULL, "null"),
            Type::Boolean => Shape::plain("boolean", BOOLEAN, "boolean"),
            Type::BooleanLiteral(value) => Shape::plain(value.to_string(), BOOLEAN, "literal"),
            Type::String => Shape::plain("string", TEXT, "string"),
            Type::StringLiteral(text) => {
                let kinds = if SPECIALS.contains(&text.as_str()) { SPECIAL } else { LITERAL };
                Shape::plain(format!("{text:?}"), kinds, "literal")
            }
            Type::NumberLiteral(_) => Shape::plain(self.checker.types.display(object), NUMBER, "literal"),
            Type::Number => Shape::Scalar(&NUMBERS),
            Type::BigInt => Shape::Scalar(&BIGS),
            Type::Native(Native::F32) => Shape::Scalar(&SINGLES),
            Type::Native(Native::I64) => Shape::Scalar(&LONGS),
            Type::Native(Native::U64) => Shape::Scalar(&UNSIGNED),
            Type::Native(native) => Shape::plain(native.name(), NUMBER, "number"),
            Type::EnumMember { value, .. } => return self.of(value),
            Type::Array { element, .. } => Shape::List(element),
            Type::Tuple { elements, shape, .. } if shape.is_fixed() => Shape::Tuple(elements),
            Type::Union(members) => Shape::Union(self.checker.types.in_display_order(&members)),
            Type::Intersection(parts) => return self.branded(&parts).ok_or(refused),
            Type::Object { properties, calls } if calls.is_empty() && properties.iter().all(is_data) => {
                let own = self.checker.types.declared_properties(object).into_iter();
                Shape::Object(own.filter(|property| property.place == Place::Own).collect())
            }
            _ => return Err(refused),
        })
    }

    /// The shape of an object of the declarations of the library.
    fn of_library(&mut self, ty: TypeId, object: TypeId) -> Option<Shape> {
        let types = &self.checker.types;
        let found = [ty, object].into_iter().find_map(|ty| types.interface_among(&self.interfaces, ty));
        let (name, parts) = found?;
        Some(match name {
            "Date" => Shape::Scalar(&DATES),
            "URL" => Shape::Scalar(&URLS),
            "Uint8Array" => Shape::Scalar(&BYTES),
            _ => Shape::Collection { name: name.to_owned(), parts },
        })
    }

    /// The shape of an object of a class of the standard library.
    fn of_class(&self, object: TypeId) -> Option<Shape> {
        let class = self.checker.classes.get(self.checker.types.class_place(object)?)?;
        let module = self.checker.modules[class.file].name.as_str();
        if (module, class.name.as_str()) == DECIMAL {
            return Some(Shape::Scalar(&DECIMALS));
        }
        if !module.starts_with(COLLECTIONS) || !["HashMap", "HashSet"].contains(&class.name.as_str()) {
            return None;
        }
        let given = self.checker.types.origin(object)?;
        let given = |param: &u32| given.iter().find(|(of, _)| of == param).map(|(_, ty)| *ty);
        let parts = class.construct.type_params.iter().map(given).collect::<Option<Vec<TypeId>>>()?;
        Some(Shape::Collection { name: class.name.clone(), parts })
    }

    /// The shape of an intersection of a type with the brands of `rt:validate`.
    fn branded(&mut self, parts: &[TypeId]) -> Option<Shape> {
        let mut base = None;
        let mut brands = Vec::new();
        for part in parts {
            let object = self.expanded(*part);
            let properties = match self.checker.types.get(object) {
                Type::Object { properties, calls } if calls.is_empty() => properties.clone(),
                _ => Vec::new(),
            };
            if !properties.is_empty() && properties.iter().all(is_brand) {
                brands.extend(self.brands(&properties)?);
            } else if base.replace(*part).is_some() {
                return None;
            }
        }
        Some(Shape::Branded { base: base?, brands: format!("{{ {} }}", brands.join("; ")) })
    }

    /// The text of each brand of `properties`.
    fn brands(&mut self, properties: &[Property]) -> Option<Vec<String>> {
        properties.iter().map(|brand| Some(format!("readonly {}?: {}", brand.name, self.literals(brand.ty)?))).collect()
    }

    /// The text of a type of literals, such as the one of a property that tells the members of a union.
    fn literals(&mut self, ty: TypeId) -> Option<String> {
        self.units(ty).map(|units| units.join(" | "))
    }

    /// The values of a type of literals, in order.
    fn units(&mut self, ty: TypeId) -> Option<Vec<String>> {
        let ty = self.expanded(ty);
        let members = self.checker.types.members(ty);
        let mut units = Vec::new();
        for member in members {
            match self.of(member) {
                Ok(Shape::Plain { text, kind: "literal", .. }) => units.push(text),
                Ok(Shape::Plain { kind: "boolean", .. }) => units.extend(["false".to_owned(), "true".to_owned()]),
                _ => return None,
            }
        }
        units.sort_unstable();
        Some(units)
    }

    /// `ty` without `undefined`, and whether it had it; none when it was nothing else.
    fn without_undefined(&mut self, ty: TypeId) -> (Option<TypeId>, bool) {
        let is_none = |ty: &TypeId| matches!(*ty, well_known::UNDEFINED | well_known::VOID);
        let object = self.expanded(ty);
        let members = self.checker.types.members(object);
        let left: Vec<TypeId> = members.iter().copied().filter(|member| !is_none(member)).collect();
        let had = left.len() < members.len();
        let rest = if left.is_empty() {
            None
        } else if had {
            Some(self.checker.types.union(&left))
        } else {
            Some(ty)
        };
        (rest, had)
    }

    /// Whether JSON has every value of `ty` as it is. `around` has the types that `ty` is a part of.
    fn is_plain(&mut self, ty: TypeId, around: &mut Vec<TypeId>) -> Result<bool, Refused> {
        let object = self.expanded(ty);
        if around.contains(&object) {
            return Ok(true);
        }
        around.push(object);
        let is_plain = self.has_plain_parts(ty, around);
        around.pop();
        is_plain
    }

    fn has_plain_parts(&mut self, ty: TypeId, around: &mut Vec<TypeId>) -> Result<bool, Refused> {
        let shape = self.of(ty)?;
        let mut is_plain = !matches!(shape, Shape::Scalar(_) | Shape::Collection { .. });
        // An object leaves out what is `undefined`, and a list cannot.
        let may_miss = !matches!(shape, Shape::List(_) | Shape::Tuple(_));
        for (name, part) in shape.parts() {
            let (rest, had) = self.without_undefined(part);
            is_plain &= may_miss || !had;
            if let Some(rest) = rest {
                is_plain &= self.is_plain(rest, around).map_err(|refused| refused.inside(&name))?;
            }
        }
        Ok(is_plain)
    }

    /// Whether `ty` has a member of an enum.
    fn has_enum(&mut self, ty: TypeId, around: &mut Vec<TypeId>) -> Result<bool, Refused> {
        let object = self.expanded(ty);
        if matches!(self.checker.types.get(object), Type::EnumMember { .. }) {
            return Ok(true);
        }
        if around.contains(&object) || object == well_known::UNDEFINED {
            return Ok(false);
        }
        around.push(object);
        let mut found = false;
        for (_, part) in self.of(ty)?.parts() {
            found = found || self.has_enum(part, around)?;
        }
        around.pop();
        Ok(found)
    }

    /// Whether `null` is a value of `ty`.
    fn has_null(&mut self, ty: TypeId) -> bool {
        let ty = self.expanded(ty);
        self.checker.types.members(ty).contains(&well_known::NULL)
    }

    /// The kinds of the values that the form of `ty` has in JSON.
    fn kinds(&mut self, ty: TypeId) -> Result<u8, Refused> {
        Ok(match self.of(ty)? {
            Shape::Plain { kinds, .. } => kinds,
            Shape::Scalar(scalar) => scalar.kinds,
            Shape::List(_) | Shape::Tuple(_) | Shape::Collection { .. } => LIST,
            Shape::Object(_) => OBJECT,
            Shape::Branded { base, .. } => self.kinds(base)?,
            Shape::Union(members) => members.into_iter().try_fold(0, |all, member| Ok(all | self.kinds(member)?))?,
        })
    }

    /// What tells in a running program that a value is of `ty`: what `typeof` says of it, or its class.
    fn kind(&mut self, ty: TypeId) -> Result<String, Refused> {
        Ok(match self.of(ty)? {
            Shape::Plain { text, kind: "literal", .. } => text,
            Shape::Plain { kind, .. } => kind.to_owned(),
            Shape::Scalar(Scalar { kind: "object", name, .. } | Scalar { kind: name, .. }) => (*name).to_owned(),
            Shape::List(_) | Shape::Tuple(_) => "list".to_owned(),
            Shape::Collection { name, .. } => name.trim_start_matches("Readonly").to_owned(),
            Shape::Object(_) => "object".to_owned(),
            Shape::Branded { base, .. } => self.kind(base)?,
            Shape::Union(_) => String::new(),
        })
    }

    /// The property that tells apart the object types `members`, with its values in each of them.
    fn discriminant(&mut self, members: &[TypeId]) -> Option<(String, Vec<Vec<String>>)> {
        let objects = members.iter().map(|member| self.of(*member).ok()).collect::<Option<Vec<Shape>>>()?;
        let [Shape::Object(first), ..] = &objects[..] else { return None };
        for name in first.iter().map(|property| &property.name) {
            let values: Option<Vec<Vec<String>>> = objects
                .iter()
                .map(|object| {
                    let Shape::Object(properties) = object else { return None };
                    let property = properties.iter().find(|property| property.name == *name && !property.optional)?;
                    self.units(property.ty)
                })
                .collect();
            let Some(values) = values else { continue };
            let mut all: Vec<&String> = values.iter().flatten().collect();
            let count = all.len();
            all.sort_unstable();
            all.dedup();
            if all.len() == count {
                return Some((name.clone(), values));
            }
        }
        None
    }
}

impl Refused {
    /// The same, of the property `name` of the type that was asked for.
    fn inside(mut self, name: &str) -> Self {
        if !name.is_empty() {
            self.path = if self.path.is_empty() { name.to_owned() } else { format!("{name}.{}", self.path) };
        }
        self
    }
}

/// Whether two forms with these kinds are one text for some value.
fn meet(one: u8, other: u8) -> bool {
    let texts = |kinds: u8| if kinds & TEXT == 0 { kinds } else { kinds | LITERAL | SPECIAL };
    texts(one) & texts(other) != 0
}

/// Whether JSON tells the values of a member of a union from those of another one: their kinds, and whether JSON has them
/// as they are. `has_marks` says that a property tells the objects apart.
fn is_told(one: (u8, bool), other: (u8, bool), has_marks: bool) -> bool {
    !meet(one.0, other.0) || one.1 && other.1 || has_marks && one.0 == OBJECT && other.0 == OBJECT
}

/// Whether `property` is one that an object of data has.
fn is_data(property: &Property) -> bool {
    matches!(property.place, Place::Own | Place::Absent)
        && !is_signature_key(&property.name)
        && !property.name.starts_with('#')
        && property.name != inferred_members::CLASS
}

fn is_brand(property: &Property) -> bool {
    property.optional && BRANDS.contains(&property.name.as_str())
}
