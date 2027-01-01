//! A tuple where a `readonly T[]` is asked for: a new array with its elements (JD-065), since the two are laid out in
//! different ways. The copy is right only while nobody can tell it from the tuple by what it holds. So the program is
//! refused when it writes into a tuple that may be one of those copied, and when the array asked for can be written.
//! No cast takes `readonly` away from an array (`strict::unchecked-cast`). `Array.isArray` and a function that gives
//! `value is T[]` may do it, so the copy has a mark, and a write into it throws (`array_reads`).

use std::collections::BTreeSet;

use rtc_ir::{Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Interner, Type as Checked, TypeId};

use crate::Unsupported;
use crate::casts::kind_name;
use crate::context::{FunctionCx, Lower, ModuleCx};

/// The function of the runtime that marks the copy of a tuple.
pub(crate) const LOCK: &str = "rt_array_lock";

/// The kinds of the values of a type, as `typeof` tells them apart; a function counts as an object.
type Kinds = BTreeSet<&'static str>;

/// The kind of a type that may have values of any.
const ANY: &str = "any";

/// The kind of objects and functions.
const OBJECT: &str = "object";

/// What the program does with its tuples and its arrays that a copy of a tuple would show.
#[derive(Debug, Default)]
pub(crate) struct TupleLists {
    copies: Vec<Copied>,
    /// The elements of each tuple written, with the line that does it.
    writes: Vec<(Vec<Kinds>, String)>,
    /// The tuples that a type of the module gives to an array that can be written, and the elements of that one.
    given: Vec<(Vec<Kinds>, Kinds)>,
}

/// A tuple given as an array.
#[derive(Debug)]
struct Copied {
    tuple: Vec<Kinds>,
    element: Kinds,
    /// Whether it is given in the code for one of several classes that an object may be of. Often the object is never of
    /// that one. When it is, a write into the array throws.
    is_guessed: bool,
    unsupported: Unsupported,
}

/// The kinds of a tuple and of the elements of the array it is given to.
fn given<'t>(
    types: &Interner,
    lists: impl Iterator<Item = (&'t [TypeId], TypeId)>,
) -> impl Iterator<Item = (Vec<Kinds>, Kinds)> {
    lists.map(|(tuple, element)| {
        (tuple.iter().map(|id| checked_kinds(types, *id)).collect(), checked_kinds(types, element))
    })
}

impl TupleLists {
    /// Adds what the types that the module made say.
    pub fn note_types(&mut self, types: &Interner) {
        self.given.extend(given(types, types.later_written_as_lists()));
    }

    /// Adds what another module does.
    pub fn join(&mut self, next: Self) {
        self.copies.extend(next.copies);
        self.writes.extend(next.writes);
        self.given.extend(next.given);
    }

    /// The copies that the program could tell from their tuple, each with its reason.
    pub fn unsupported(self, types: &Interner) -> Vec<Unsupported> {
        let written: Vec<(Vec<Kinds>, Kinds)> =
            given(types, types.written_as_lists()).chain(self.given.iter().cloned()).collect();
        let mut found: Vec<Unsupported> = Vec::new();
        for Copied { tuple, element, is_guessed, unsupported } in self.copies {
            let line_that_writes = self.writes.iter().find(|(other, _)| may_be_same(&tuple, other));
            let is_written = || written.iter().any(|(other, of)| may_be_same(&tuple, other) && may_meet(&element, of));
            let what = if !is_guessed && is_written() {
                "a tuple as an array that can be written".to_owned()
            } else if let Some((_, line)) = line_that_writes {
                format!("a tuple as an array, since {line} writes into a tuple of this type")
            } else {
                continue;
            };
            let unsupported = Unsupported { what, ..unsupported };
            if !found.contains(&unsupported) {
                found.push(unsupported);
            }
        }
        found
    }
}

/// Whether some value may be of both types.
fn may_meet(one: &Kinds, other: &Kinds) -> bool {
    one.contains(ANY) || other.contains(ANY) || !one.is_disjoint(other)
}

/// Whether some tuple may have elements of both lists of types.
fn may_be_same(one: &[Kinds], other: &[Kinds]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(one, other)| may_meet(one, other))
}

/// The kinds of the values of the checker's type `id`.
fn checked_kinds(types: &Interner, id: TypeId) -> Kinds {
    let kind = |id: TypeId| match types.get(id) {
        Checked::Void | Checked::Undefined => "undefined",
        Checked::Null => "null",
        Checked::Boolean | Checked::BooleanLiteral(_) => "boolean",
        Checked::Number | Checked::Native(_) | Checked::NumberLiteral(_) => "number",
        Checked::String | Checked::StringLiteral(_) | Checked::Template { .. } => "string",
        Checked::BigInt => "bigint",
        Checked::Symbol => "symbol",
        Checked::NonPrimitive | Checked::Object { .. } | Checked::Array { .. } | Checked::Tuple { .. } => OBJECT,
        _ => ANY,
    };
    types.members(id).into_iter().map(kind).collect()
}

impl ModuleCx<'_> {
    /// The array type of `target` that takes the elements of a tuple of type `member`.
    pub fn list_of_tuple(&self, member: &Type, target: &Type) -> Option<Type> {
        let size = self.tuple_size(member)?;
        let takes = |element: &Type| {
            let mut fields = (0..size).map(|at| self.field_of(member, at));
            fields.all(|field| self.members(&field).iter().all(|ty| self.fits(ty, element)))
        };
        self.members(target).into_iter().find(|ty| matches!(ty, Type::Array(element) if takes(element)))
    }

    /// Whether `member` is a tuple with some element that no array of `target` may hold, and `target` takes it in no
    /// other form: the program never has one where it asks for a `target`.
    pub fn is_never_list(&self, member: &Type, target: &Type) -> bool {
        let Some(size) = self.tuple_size(member) else { return false };
        if self.fits(member, target) || self.tuple_in(member, target).is_some() {
            return false;
        }
        let holds = |element: &Type| (0..size).all(|at| self.may_hold(element, &self.field_of(member, at)));
        let mut elements = self.members(target).into_iter().filter_map(|ty| match ty {
            Type::Array(element) => Some(*element),
            _ => None,
        });
        elements.next().is_some_and(|first| !holds(&first) && !elements.any(|element| holds(&element)))
    }

    /// Whether an array of `element` may have every value of type `given`, perhaps in another form.
    fn may_hold(&self, element: &Type, given: &Type) -> bool {
        // The objects of a class, or of a shape, are never those of another.
        let is_shape = |ty: &Type| matches!(ty, Type::Struct(_)) && !self.is_tuple(ty) && !self.is_view(ty);
        let is_apart =
            |from: &Type, to: &Type| is_shape(from) && is_shape(to) || self.kinds(from).is_disjoint(&self.kinds(to));
        let held = self.members(element);
        let is_held = |from: &Type| self.fits(from, element) || !held.iter().all(|to| is_apart(from, to));
        self.members(given).iter().all(is_held)
    }

    /// The kinds of the values of `ty`.
    fn kinds(&self, ty: &Type) -> Kinds {
        let kind = |ty: &Type| match kind_name(ty) {
            "function" => OBJECT,
            kind => kind,
        };
        self.members(ty).iter().map(kind).collect()
    }

    /// The kinds of each element of the tuple type `ty`.
    fn kinds_of_tuple(&self, ty: &Type) -> Vec<Kinds> {
        (0..self.tuple_size(ty).unwrap_or_default()).map(|at| self.kinds(&self.field_of(ty, at))).collect()
    }

    /// The line of `span`, as a message names it.
    fn line_of(&self, span: Span) -> String {
        format!("line {} of {}", self.span(span).line, self.out.name)
    }

    /// Notes that the code at `span` writes into a tuple of type `ty`.
    pub fn note_tuple_write(&self, ty: &Type, span: Span) {
        let write = (self.kinds_of_tuple(ty), self.line_of(span));
        self.shared.tuple_lists.borrow_mut().writes.push(write);
    }
}

impl FunctionCx<'_, '_> {
    /// An array of type `target` with the elements that the tuple `value` has now.
    pub fn list_from_tuple(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let Type::Array(element) = target else { return self.fail(span, "a tuple as an array") };
        let copied = Copied {
            tuple: self.cx.kinds_of_tuple(self.body.type_of(value)),
            element: self.cx.kinds(element),
            is_guessed: self.is_guessed,
            unsupported: Unsupported { file: self.cx.file, span, what: String::new() },
        };
        self.cx.shared.tuple_lists.borrow_mut().copies.push(copied);
        let list = self.elements_of_tuple(value, element, span)?;
        let object = self.cast(list, &Type::Ptr);
        self.call_runtime(LOCK, vec![object]);
        self.body.lock(list);
        Ok(list)
    }
}
