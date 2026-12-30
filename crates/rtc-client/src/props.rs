//! The values that go through the network: the props of an island (043 FR-004), and the inputs and the outputs of the
//! server functions (044). `contracts/client-runtime.md` says what each type is in JSON.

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
    Codec::new(program, types, Way::Read).code(ty, "").map(|_| ())
}

/// The function of JavaScript that makes a value of type `ty` of what `JSON.parse` gives; none when it is that already.
/// The type is one that [`check`] takes.
#[must_use]
pub fn reader(program: &Program, types: &mut Interner, ty: TypeId) -> Option<Expr> {
    Codec::new(program, types, Way::Read).function(ty)
}

/// The function that makes of a value of type `ty` what `JSON.stringify` takes; none when it takes the value itself.
#[must_use]
pub fn writer(program: &Program, types: &mut Interner, ty: TypeId) -> Option<Expr> {
    Codec::new(program, types, Way::Write).function(ty)
}

/// What each field of `ty` is in a text of the browser, for `std/ui/client/fields.ts`, and the function that makes the rest
/// of the value, if it needs one.
#[must_use]
pub fn fields(program: &Program, types: &mut Interner, ty: TypeId) -> (Expr, Option<Expr>) {
    let properties = types.object_properties(ty).unwrap_or_default();
    let mut codec = Codec::new(program, types, Way::Read);
    let kinds = properties.iter().map(|property| tree::property(&property.name, tree::text(&codec.field(property.ty))));
    let kinds = tree::object(kinds.collect());
    (kinds, reader(program, types, ty))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Read,
    Write,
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
    Boolean,
    Number,
    Text,
    List,
    Object,
}

struct Codec<'p> {
    program: &'p Program,
    types: &'p mut Interner,
    way: Way,
    /// The name of the function of each object type that is open or done, and whether something calls it by that name.
    known: HashMap<TypeId, (String, bool)>,
    /// The functions that need a name, since a type that names itself calls them.
    named: Vec<(String, Expr)>,
}

/// The value that a function changes.
const VALUE: &str = "@value";

type Coded = Result<Code, NotSerializable>;

impl<'p> Codec<'p> {
    fn new(program: &'p Program, types: &'p mut Interner, way: Way) -> Self {
        Self { program, types, way, known: HashMap::new(), named: Vec::new() }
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
        match self.types.get(opened).clone() {
            Type::Number | Type::Native(Native::F32) => {
                Ok(Self::by(if self.way == Way::Read { "number" } else { "plain" }))
            }
            Type::Native(Native::I64 | Native::U64) | Type::BigInt | Type::BigIntLiteral(_) => {
                Ok(Self::by(if self.way == Way::Read { "integer" } else { "digits" }))
            }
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
            Type::Array { element, .. } => {
                let of = self.code(element, &format!("{path}[]"))?;
                Ok(self.each(element, of))
            }
            Type::Tuple { elements, .. } => self.tuple(&elements, path),
            Type::Union(members) => self.union(ty, &members, path),
            Type::Object { properties, calls } if calls.is_empty() => self.object(ty, opened, &properties, path),
            _ => refused(),
        }
    }

    fn library(&mut self, ty: TypeId) -> Option<(String, Vec<TypeId>)> {
        self.program.library_interface_in(self.types, ty).map(|(name, arguments)| (name.to_owned(), arguments))
    }

    /// The code of an object of the library; none when it has no JSON.
    fn of_library(&mut self, name: &str, arguments: &[TypeId], path: &str) -> Option<Coded> {
        let function = match (name, self.way) {
            ("Date", Way::Read) => "date",
            ("Date" | "URL", Way::Write) => return Some(Ok(Code::Same)),
            ("URL", Way::Read) => "address",
            ("Uint8Array", Way::Read) => "bytes",
            ("Uint8Array", Way::Write) => "base64",
            ("Map" | "ReadonlyMap", _) => return Some(self.collection("Map", arguments, path)),
            ("Set" | "ReadonlySet", _) => return Some(self.collection("Set", arguments, path)),
            _ => return None,
        };
        Some(Ok(Self::by(function)))
    }

    /// `new Map(value.map(…))` and `[...value].map(…)`
    fn collection(&mut self, class: &str, arguments: &[TypeId], path: &str) -> Coded {
        let inside = if class == "Map" {
            self.tuple(arguments, path)?
        } else {
            let element = arguments.first().copied().unwrap_or(rtc_types::intern::well_known::UNKNOWN);
            self.code(element, &format!("{path}[]"))?
        };
        let map = |list: Expr| match inside {
            Code::Same => list,
            Code::By(function) => tree::call(tree::member(list, "map"), vec![once(function)]),
        };
        let value = tree::name(VALUE);
        let made = match self.way {
            Way::Read => tree::made(class, vec![map(value)]),
            Way::Write => map(tree::list(vec![tree::every(value)])),
        };
        Ok(Code::By(tree::giving(&[VALUE], made)))
    }

    /// The code of a list whose values change by `of`.
    fn each(&mut self, element: TypeId, of: Code) -> Code {
        // JSON has no `undefined` in a list.
        let of = if self.way == Way::Read && self.has(element, Kind::Nothing) && !self.has_null(element) {
            let value = tree::binary(BinaryOp::NullishCoalescing, tree::name(VALUE), tree::name("undefined"));
            match of {
                Code::Same => Code::By(tree::giving(&[VALUE], value)),
                by @ Code::By(_) => by,
            }
        } else {
            of
        };
        match of {
            Code::Same => Code::Same,
            Code::By(function) => {
                let mapped = tree::call(tree::member(tree::name(VALUE), "map"), vec![once(function)]);
                Code::By(tree::giving(&[VALUE], mapped))
            }
        }
    }

    fn tuple(&mut self, elements: &[TypeId], path: &str) -> Coded {
        let codes = elements.iter().enumerate().map(|(at, ty)| self.code(*ty, &format!("{path}[{at}]")));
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

    fn object(&mut self, ty: TypeId, opened: TypeId, properties: &[Property], path: &str) -> Coded {
        if let Some((name, is_called)) = self.known.get_mut(&opened) {
            *is_called = true;
            return Ok(Code::By(tree::name(name)));
        }
        // The browser may not have the class of an object with methods.
        if properties.iter().any(|property| property.place != Place::Own) {
            return Err(NotSerializable { path: path.to_owned(), ty });
        }
        let name = format!("@of{}", self.known.len());
        self.known.insert(opened, (name.clone(), false));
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
        let is_called = self.known.remove(&opened).is_some_and(|(_, is_called)| is_called);
        if changed.is_empty() && !is_called {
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
        let function = tree::giving(&[VALUE], tree::object(props));
        if !is_called {
            return Ok(Code::By(function));
        }
        self.named.push((name.clone(), function));
        Ok(Code::By(tree::name(&name)))
    }

    fn union(&mut self, ty: TypeId, members: &[TypeId], path: &str) -> Coded {
        let mut changed: Vec<(Vec<Kind>, Expr)> = Vec::new();
        let mut same: Vec<Kind> = Vec::new();
        for member in members {
            let kinds = self.kinds(*member);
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

    /// What the values of `ty` are: in the JSON when it is read, and in the browser when it is written.
    fn kinds(&mut self, ty: TypeId) -> Vec<Kind> {
        let is_read = self.way == Way::Read;
        if let Some((name, _)) = self.library(ty) {
            return vec![match name.as_str() {
                _ if !is_read => Kind::Object,
                "Map" | "ReadonlyMap" | "Set" | "ReadonlySet" => Kind::List,
                _ => Kind::Text,
            }];
        }
        let opened = self.types.expand(ty);
        match self.types.get(opened).clone() {
            Type::Undefined | Type::Void | Type::Null => vec![Kind::Nothing],
            Type::Boolean | Type::BooleanLiteral(_) => vec![Kind::Boolean],
            Type::String | Type::StringLiteral(_) | Type::Template { .. } => vec![Kind::Text],
            Type::Native(Native::I64 | Native::U64) | Type::BigInt | Type::BigIntLiteral(_) if is_read => {
                vec![Kind::Number, Kind::Text]
            }
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) => vec![Kind::Number],
            Type::EnumMember { value, .. } => self.kinds(value),
            Type::Array { .. } | Type::Tuple { .. } => vec![Kind::List],
            Type::Union(members) => members.iter().flat_map(|member| self.kinds(*member)).collect(),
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
