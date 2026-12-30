//! What a row type of `rt:sql` asks of the columns of a result (036 FR-003): the type of the database that each field
//! takes, by its name in `contracts/type-mapping.md`.
//!
//! The classes that a column can be (`decimal`, `Timestamp`) are the properties of a type that `std/sql/native.ts` gives
//! beside the row type, so that the compiler knows none of them by name.

use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::Program;
use rtc_types::numeric::Native;

use crate::subst::open;
use crate::validated::{Kind, Refinements, asked, reached};

/// The natives of `std/sql/native.ts` that take a row type and the type of the classes.
pub const NATIVES: [&str; 2] = ["rowFields", "rowOf"];

/// How the value of a column becomes that of its field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// It is the same value.
    Same,
    /// It is the same value, when the type takes it: `"open" | "closed"`.
    Checked,
    /// It is a list with this for each element.
    List(Box<Column>),
    /// It is made from a value of `JSON.parse`, when the type takes it.
    Json,
}

/// What a field takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// The type of the field without `null` and `undefined`.
    pub ty: TypeId,
    /// Its name in `contracts/type-mapping.md`; `object` for an object type and `[]` before that of the elements of a
    /// list.
    pub name: String,
    /// Whether it takes `NULL`.
    pub is_nullable: bool,
    /// How it gets its value.
    pub held: Held,
}

impl Column {
    /// The type as the driver reads it: the name, with `?` before one that takes `NULL`.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{}{}", if self.is_nullable { "?" } else { "" }, self.name)
    }
}

/// The column that a field of type `ty` takes. The properties of `classes` are the classes that a column can be.
///
/// # Errors
///
/// The type that no column has.
pub fn column(program: &Program, types: &mut Interner, ty: TypeId, classes: TypeId) -> Result<Column, TypeId> {
    let ty = open(types, ty);
    let is_absent = |types: &Interner, member: TypeId| matches!(types.get(member), Type::Null | Type::Undefined);
    let members = types.members(ty);
    let present: Vec<TypeId> = members.iter().copied().filter(|member| !is_absent(types, *member)).collect();
    let is_nullable = present.len() < members.len();
    let present = types.union(&present);
    let (name, held) = held(program, types, present, classes)?;
    Ok(Column { ty: present, name, is_nullable, held })
}

/// The name and the way of a type that is not `null`.
fn held(program: &Program, types: &mut Interner, ty: TypeId, classes: TypeId) -> Result<(String, Held), TypeId> {
    let class = types.declared_properties(classes).into_iter().find(|class| open(types, class.ty) == ty);
    if let Some(class) = class {
        return Ok((class.name, Held::Same));
    }
    let plain = |name: &str| Ok((name.to_owned(), Held::Same));
    match types.get(ty).clone() {
        Type::BigInt => return plain("bigint"),
        Type::Native(Native::I32) => return plain("i32"),
        Type::Native(Native::I64) => return plain("i64"),
        // No database has a type for the others, and `f64` and `i64` hold their values.
        Type::Native(_) | Type::Unknown => return Err(ty),
        Type::Array { element, .. } => {
            let element = column(program, types, element, classes)?;
            // A database has no lists of objects: they are JSON.
            if element.held != Held::Json {
                return Ok((format!("[]{}", element.text()), Held::List(Box::new(element))));
            }
        }
        _ => {}
    }
    let reached = reached(program, types, ty)?;
    let name = match &asked(program, types, ty)?.kind {
        // With a brand, such as `u8 & Min<1>`.
        kind @ Kind::Native(_) if scalar(kind).is_none() => return Err(ty),
        Kind::Union(members) => {
            let names = members.iter().map(|member| Ok(scalar(&asked(program, types, *member)?.kind)));
            let names = names.collect::<Result<Vec<_>, TypeId>>()?;
            names.first().copied().flatten().filter(|first| names.iter().all(|name| *name == Some(first)))
        }
        kind => scalar(kind),
    };
    let Some(name) = name else { return Ok(("object".to_owned(), Held::Json)) };
    let is_free = reached.iter().all(|asked| {
        matches!(asked.kind, Kind::Boolean | Kind::Number | Kind::Text) && asked.refinements == Refinements::default()
    });
    Ok((name.to_owned(), if is_free { Held::Same } else { Held::Checked }))
}

/// The name of the type whose values are of this kind; none for objects and lists.
fn scalar(kind: &Kind) -> Option<&'static str> {
    match kind {
        Kind::Boolean | Kind::BooleanLiteral(_) => Some("boolean"),
        Kind::Number | Kind::NumberLiteral(_) => Some("f64"),
        Kind::Native(Native::I32) => Some("i32"),
        Kind::Native(Native::I64) => Some("i64"),
        Kind::Text | Kind::TextLiteral(_) => Some("string"),
        _ => None,
    }
}
