//! The props of an island, which the page has in JSON for the browser. `wire.rs` has what the server functions get and give.

use std::collections::HashMap;

use rtc_swc::ast::{BinaryOp, Expr, UnaryOp};
use rtc_types::intern::{Interner, Place, Property, Type, TypeId};
use rtc_types::ir::Program;
use rtc_types::numeric::Native;

use crate::tree;

/// Why a value of a type cannot go through the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotSerializable {
    /// The part of the value: its property, or `[]` for the values of a list. It is empty for the whole of it.
    pub path: String,
    /// The type of that part.
    pub ty: TypeId,
}

/// Checks that the browser can read again a value of type `ty`.
///
/// # Errors
///
/// The first part of the value that cannot go through the network.
pub fn check(program: &Program, types: &mut Interner, ty: TypeId) -> Result<(), NotSerializable> {
    Codec::new(program, types).code(ty, "").map(|_| ())
}

/// The function of JavaScript that makes a value of type `ty` of what `JSON.parse` gives; none when it is that already.
/// The type is one that [`check`] takes.
#[must_use]
pub fn reader(program: &Program, types: &mut Interner, ty: TypeId) -> Option<Expr> {
    Codec::new(program, types).function(ty)
}

/// What each field of `ty` is in a text of the browser, for `std/ui/client/fields.ts`, and the function that makes the rest
/// of the value, if it needs one.
#[must_use]
pub fn fields(program: &Program, types: &mut Interner, ty: TypeId) -> (Expr, Option<Expr>) {
    let properties = types.object_properties(ty).unwrap_or_default();
    let mut codec = Codec::new(program, types);
    let kinds = properties.iter().map(|property| tree::property(&property.name, tree::text(&codec.field(property.ty))));
    let kinds = tree::object(kinds.collect());
    (kinds, reader(program, types, ty))
}

/// How a value changes.
#[derive(Clone, Debug, PartialEq)]
enum Code {
    /// It does not.
    Same,
    /// The function that changes it: a name, or an arrow function.
    By(Expr),
}

/// What tells apart the values of a type from others, in the JSON or in the browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Nothing,
    /// Only `null`, where a value of the type is something else.
    Null,
    Boolean,
    Number,
    Text,
    List,
    Object,
}

struct Codec<'p> {
    program: &'p Program,
    types: &'p mut Interner,
    /// The name of the function of each type with parts that is open or has a name, and whether something calls it by that
    /// name.
    known: HashMap<TypeId, (String, bool)>,
    /// How many types with parts have been opened: each one has a name of its own.
    opened: usize,
    /// The functions that need a name, since a type that names itself calls them.
    named: Vec<(String, Expr)>,
}

/// The class of `rt:num` whose objects go as a text.
const DECIMAL: (&str, &str) = ("rt:num/decimal.ts", "decimal");
/// The value that a function changes.
const VALUE: &str = "@value";

type Coded = Result<Code, NotSerializable>;

impl<'p> Codec<'p> {
    fn new(program: &'p Program, types: &'p mut Interner) -> Self {
        Self { program, types, known: HashMap::new(), opened: 0, named: Vec::new() }
    }

    fn function(mut self, ty: TypeId) -> Option<Expr> {
        let Ok(Code::By(function)) = self.code(ty, "") else { return None };
        if self.named.is_empty() {
            return Some(function);
        }
        let mut stmts: Vec<_> = self.named.into_iter().map(|(name, code)| tree::constant(&name, code)).collect();
        stmts.push(tree::give(function));
        Some(tree::call(tree::doing(&[], stmts), Vec::new()))
    }

    fn by(function: &str) -> Code {
        Code::By(tree::name(&format!("@{function}")))
    }

    fn code(&mut self, ty: TypeId, path: &str) -> Coded {
        let refused = || Err(NotSerializable { path: path.to_owned(), ty });
        if self.types.promised(ty).is_some() {
            return refused();
        }
        if let Some((name, arguments)) = self.library(ty) {
            return self.of_library(&name, &arguments, path).unwrap_or_else(refused);
        }
        let opened = self.types.expand(ty);
        if self.is_decimal(opened) {
            return Ok(Self::by("exact"));
        }
        match self.types.get(opened).clone() {
            Type::Number | Type::Native(Native::F32) => Ok(Self::by("number")),
            Type::Native(Native::I64 | Native::U64) | Type::BigInt | Type::BigIntLiteral(_) => Ok(Self::by("integer")),
            Type::Undefined
            | Type::Void
            | Type::Null
            | Type::Boolean
            | Type::BooleanLiteral(_)
            | Type::String
            | Type::StringLiteral(_)
            | Type::Template { .. }
            | Type::NumberLiteral(_)
            | Type::Never
            | Type::EnumMember { .. }
            | Type::Native(_) => Ok(Code::Same),
            Type::Array { .. } | Type::Tuple { .. } | Type::Union(_) | Type::Object { .. } => {
                self.compound(ty, opened, path)
            }
            Type::Intersection(parts) => match self.types.without_brands(&parts) {
                Some(base) => self.code(base, path),
                None => refused(),
            },
            _ => refused(),
        }
    }

    /// The code of a type with parts, which may name itself in them.
    fn compound(&mut self, ty: TypeId, opened: TypeId, path: &str) -> Coded {
        if let Some((name, is_called)) = self.known.get_mut(&opened) {
            *is_called = true;
            return Ok(Code::By(tree::name(name)));
        }
        let name = format!("@of{}", self.opened);
        self.opened += 1;
        self.known.insert(opened, (name.clone(), false));
        let code = match self.types.get(opened).clone() {
            Type::Array { element, .. } => self.list(element, path)?,
            Type::Tuple { elements, shape, .. } => match self.tuple(&elements, path)? {
                // Which element is at each place is not known here.
                Code::By(_) if !shape.is_fixed() => return Err(NotSerializable { path: path.to_owned(), ty }),
                code => code,
            },
            Type::Union(members) => self.union(ty, &members, path)?,
            Type::Object { properties, calls } if calls.is_empty() => self.object(ty, &properties, path)?,
            _ => return Err(NotSerializable { path: path.to_owned(), ty }),
        };
        if self.known.get(&opened).is_some_and(|(_, is_called)| *is_called) {
            let function = match code {
                Code::Same => tree::giving(&[VALUE], tree::name(VALUE)),
                Code::By(function) => function,
            };
            self.named.push((name.clone(), function));
            return Ok(Code::By(tree::name(&name)));
        }
        self.known.remove(&opened);
        Ok(code)
    }

    /// The code of an element of a list, where JSON has `null` for `undefined`.
    fn part(&mut self, ty: TypeId, path: &str) -> Coded {
        let code = self.code(ty, path)?;
        if !self.has(ty, Kind::Nothing) || self.has_null(ty) {
            return Ok(code);
        }
        let (value, gone) = (tree::name(VALUE), tree::name("undefined"));
        let made = match code {
            Code::Same => tree::binary(BinaryOp::NullishCoalescing, value, gone),
            by @ Code::By(_) => {
                let is_gone = tree::binary(BinaryOp::EqEqEq, value.clone(), tree::null());
                tree::choice(is_gone, gone, applied(by, value))
            }
        };
        Ok(Code::By(tree::giving(&[VALUE], made)))
    }

    fn is_decimal(&self, opened: TypeId) -> bool {
        let class = self.types.class_place(opened).and_then(|place| self.program.classes.get(place));
        let module = class.and_then(|class| Some((self.program.module(class.file)?, class)));
        module.is_some_and(|(module, class)| (module.name.as_str(), class.name.as_str()) == DECIMAL)
    }

    fn library(&mut self, ty: TypeId) -> Option<(String, Vec<TypeId>)> {
        self.program.library_interface_in(self.types, ty).map(|(name, arguments)| (name.to_owned(), arguments))
    }

    /// The code of an object of the library; none when it has no JSON.
    fn of_library(&mut self, name: &str, arguments: &[TypeId], path: &str) -> Option<Coded> {
        let function = match name {
            "Date" => "date",
            "URL" => "address",
            "Uint8Array" => "bytes",
            "Map" | "ReadonlyMap" => return Some(self.collection("Map", arguments, path)),
            "Set" | "ReadonlySet" => return Some(self.collection("Set", arguments, path)),
            _ => return None,
        };
        Some(Ok(Self::by(function)))
    }

    /// `new Map(value.map(…))`
    fn collection(&mut self, class: &str, arguments: &[TypeId], path: &str) -> Coded {
        let inside = if class == "Map" {
            self.tuple(arguments, path)?
        } else {
            let element = arguments.first().copied().unwrap_or(rtc_types::intern::well_known::UNKNOWN);
            self.part(element, &format!("{path}[]"))?
        };
        let value = tree::name(VALUE);
        let all = match inside {
            Code::Same => value,
            Code::By(function) => tree::call(tree::member(value, "map"), vec![once(function)]),
        };
        Ok(Code::By(tree::giving(&[VALUE], tree::made(class, vec![all]))))
    }

    fn list(&mut self, element: TypeId, path: &str) -> Coded {
        Ok(match self.part(element, &format!("{path}[]"))? {
            Code::Same => Code::Same,
            Code::By(function) => {
                let mapped = tree::call(tree::member(tree::name(VALUE), "map"), vec![once(function)]);
                Code::By(tree::giving(&[VALUE], mapped))
            }
        })
    }

    fn tuple(&mut self, elements: &[TypeId], path: &str) -> Coded {
        let codes = elements.iter().enumerate().map(|(at, ty)| self.part(*ty, &format!("{path}[{at}]")));
        let codes: Vec<Code> = codes.collect::<Result<_, _>>()?;
        if codes.iter().all(|code| *code == Code::Same) {
            return Ok(Code::Same);
        }
        let place = |at: usize| {
            let at = u32::try_from(at).map_or(0.0, f64::from);
            tree::at(tree::name(VALUE), tree::number(at))
        };
        let values = codes.into_iter().enumerate().map(|(at, code)| tree::one(applied(code, place(at))));
        Ok(Code::By(tree::giving(&[VALUE], tree::list(values.collect()))))
    }

    fn object(&mut self, ty: TypeId, properties: &[Property], path: &str) -> Coded {
        // The browser may not have the class of an object with methods.
        if properties.iter().any(|property| property.place != Place::Own) {
            return Err(NotSerializable { path: path.to_owned(), ty });
        }
        let mut changed = Vec::new();
        for property in properties {
            let path = format!("{path}.{}", property.name);
            let path = path.trim_start_matches('.');
            if property.name.starts_with('[') {
                return Err(NotSerializable { path: path.to_owned(), ty: property.ty });
            }
            if let Code::By(function) = self.code(property.ty, path)? {
                changed.push((property, function));
            }
        }
        if changed.is_empty() {
            return Ok(Code::Same);
        }
        let mut props = vec![tree::spread(tree::name(VALUE))];
        for (property, function) in changed {
            let read = tree::member(tree::name(VALUE), &property.name);
            let value = applied(Code::By(function), read.clone());
            let is_there = tree::binary(BinaryOp::EqEqEq, read, tree::name("undefined"));
            let value = if property.optional || self.has(property.ty, Kind::Nothing) && !self.has_null(property.ty) {
                tree::choice(is_there, tree::name("undefined"), value)
            } else {
                value
            };
            props.push(tree::property(&property.name, value));
        }
        Ok(Code::By(tree::giving(&[VALUE], tree::object(props))))
    }

    fn union(&mut self, ty: TypeId, members: &[TypeId], path: &str) -> Coded {
        let mut changed: Vec<(Vec<Kind>, Expr)> = Vec::new();
        let mut same: Vec<Kind> = Vec::new();
        let has_null = self.has_null(ty);
        for member in members {
            let mut kinds = self.kinds(*member);
            // A date that is not valid is `null` in JSON.
            if !has_null && self.library(*member).is_some_and(|(name, _)| name == "Date") {
                kinds.push(Kind::Null);
            }
            match self.code(*member, path)? {
                Code::Same => same.extend(kinds),
                Code::By(function) => {
                    if !changed.iter().any(|(known, other)| *known == kinds && *other == function) {
                        changed.push((kinds, function));
                    }
                }
            }
        }
        // What `typeof` does not tell apart, nothing does.
        for (at, (kinds, _)) in changed.iter().enumerate() {
            let others = changed.iter().enumerate().filter(|(other, _)| *other != at).flat_map(|(_, (kinds, _))| kinds);
            if others.chain(&same).any(|kind| kinds.contains(kind)) {
                return Err(NotSerializable { path: path.to_owned(), ty });
            }
        }
        let is_whole = same.is_empty() && changed.len() == 1;
        let mut value = tree::name(VALUE);
        for (kinds, function) in changed.into_iter().rev() {
            if is_whole {
                return Ok(Code::By(function));
            }
            let tests = kinds.iter().map(|kind| test(*kind));
            let test = tests.reduce(|a, b| tree::binary(BinaryOp::LogicalOr, a, b));
            if let Some(test) = test {
                value = tree::choice(test, applied(Code::By(function), tree::name(VALUE)), value);
            }
        }
        Ok(if value == tree::name(VALUE) { Code::Same } else { Code::By(tree::giving(&[VALUE], value)) })
    }

    /// What the values of `ty` are in the JSON.
    fn kinds(&mut self, ty: TypeId) -> Vec<Kind> {
        if let Some((name, _)) = self.library(ty) {
            return vec![match name.as_str() {
                "Map" | "ReadonlyMap" | "Set" | "ReadonlySet" => Kind::List,
                _ => Kind::Text,
            }];
        }
        let opened = self.types.expand(ty);
        if self.is_decimal(opened) {
            return vec![Kind::Text];
        }
        match self.types.get(opened).clone() {
            Type::Undefined | Type::Void | Type::Null => vec![Kind::Nothing],
            Type::Boolean | Type::BooleanLiteral(_) => vec![Kind::Boolean],
            Type::String | Type::StringLiteral(_) | Type::Template { .. } => vec![Kind::Text],
            Type::Native(Native::I64 | Native::U64) | Type::BigInt | Type::BigIntLiteral(_) => {
                vec![Kind::Number, Kind::Text]
            }
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) => vec![Kind::Number],
            Type::EnumMember { value, .. } => self.kinds(value),
            Type::Array { .. } | Type::Tuple { .. } => vec![Kind::List],
            Type::Union(members) => members.iter().flat_map(|member| self.kinds(*member)).collect(),
            Type::Intersection(parts) => match self.types.without_brands(&parts) {
                Some(base) => self.kinds(base),
                None => vec![Kind::Object],
            },
            _ => vec![Kind::Object],
        }
    }

    /// What the text of a field of type `ty` is.
    fn field(&mut self, ty: TypeId) -> String {
        let mut members = self.types.members(ty);
        let list = members.iter().position(|member| {
            let opened = self.types.expand(*member);
            matches!(self.types.get(opened), Type::Array { .. })
        });
        if let Some(at) = list {
            let opened = self.types.expand(members.swap_remove(at));
            let Type::Array { element, .. } = *self.types.get(opened) else { return "t*".to_owned() };
            return self.field(element) + "*";
        }
        let kinds = self.kinds(ty);
        let has = |kind: Kind| kinds.contains(&kind);
        // An integer of 64 bits comes as a text, whose digits the reader takes.
        let kind = if has(Kind::Text) || !has(Kind::Number) && !has(Kind::Boolean) {
            "t"
        } else if has(Kind::Number) {
            "n"
        } else {
            "b"
        };
        kind.to_owned()
    }

    fn has(&mut self, ty: TypeId, kind: Kind) -> bool {
        self.kinds(ty).contains(&kind)
    }

    fn has_null(&mut self, ty: TypeId) -> bool {
        let opened = self.types.expand(ty);
        match self.types.get(opened).clone() {
            Type::Null => true,
            Type::Union(members) => members.iter().any(|member| self.has_null(*member)),
            _ => false,
        }
    }
}

/// The function `function` as an argument of `map`, which gives more than the value.
fn once(function: Expr) -> Expr {
    match function {
        Expr::Ident(_) => tree::giving(&[VALUE], tree::call(function, vec![tree::name(VALUE)])),
        function => function,
    }
}

/// What `value` changes to by `code`.
fn applied(code: Code, value: Expr) -> Expr {
    match code {
        Code::Same => value,
        Code::By(function) => tree::call(function, vec![value]),
    }
}

/// Whether the value is of `kind`.
fn test(kind: Kind) -> Expr {
    let value = || tree::name(VALUE);
    let is = |name: &str| tree::binary(BinaryOp::EqEqEq, tree::unary(UnaryOp::TypeOf, value()), tree::text(name));
    match kind {
        Kind::Nothing => tree::binary(BinaryOp::EqEq, value(), tree::null()),
        Kind::Null => tree::binary(BinaryOp::EqEqEq, value(), tree::null()),
        Kind::Boolean => is("boolean"),
        Kind::Text => is("string"),
        // A number that is not finite is an object in the JSON.
        Kind::Number => tree::runtime("isNumber", vec![value()]),
        Kind::List => tree::global("Array", "isArray", vec![value()]),
        Kind::Object => {
            let is_list = tree::global("Array", "isArray", vec![value()]);
            let is_some = tree::binary(BinaryOp::LogicalAnd, value(), tree::unary(UnaryOp::Bang, is_list));
            tree::binary(BinaryOp::LogicalAnd, is("object"), is_some)
        }
    }
}
