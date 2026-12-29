//! The types that wait for a type parameter where they are written (007 FR-001): a conditional type and a mapped type.
//! Each is kept as the place it is written at with the types of the names it reads, and read again there when an
//! instantiation gives those types. Its parts are not worked out before, since a type that names itself in one has no
//! end.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rtc_swc::ast::{TsEntityName, TsType};
use rtc_swc::common::{BytePos, Spanned};

use crate::binder::{Checker, offset};
use crate::indexed_types::Bounds;
use crate::intern::{Interner, Type, TypeId, well_known};

/// What the names under which these types wait start with, which no program can spell as a type name. Then comes the
/// index of the place.
const PLACE: &str = "{at}";

/// How many of these types are read one inside another before the official compiler gives up (TS2589).
const MAX_DEPTH: usize = 50;

/// How many of these types, one in a part of another, are read for what is known of the outermost.
const MAX_BOUNDS_DEPTH: usize = 2;

/// A type that waited at least once.
#[derive(Debug)]
struct Place {
    written: TsType,
    module: usize,
    /// The names it reads whose types belong to the place that names it: those of its alias's parameters, for one.
    names: Vec<String>,
    /// Which of them are type parameters.
    params: Vec<String>,
}

/// What tells a place from the others of its module: its text, since the same text that reads the same names is the same
/// type, or where it starts when it names a generic type of the block around, which another block may declare too.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Written {
    Text(String),
    At(BytePos),
}

/// The types of a program that wait or waited where they are written.
#[derive(Clone, Debug, Default)]
pub(crate) struct Places {
    /// Whether the conditional type read next is worked out for the constraint of the type parameter it compares.
    pub of_constraint: bool,
    /// Whether the alias being read reads itself without end (`deferred_aliases.rs`).
    pub is_endless: bool,
    written: Vec<Arc<Place>>,
    /// The index of each place, by module, what is written there and the names it reads.
    known: HashMap<(usize, Written, Vec<String>), usize>,
    /// What each gave with the types of its names.
    done: HashMap<(usize, Vec<TypeId>), TypeId>,
    /// Those being worked out.
    reading: Vec<(usize, Vec<TypeId>)>,
    /// Those of the declarations whose types are still being built, of which nothing is known yet.
    unbounded: Vec<TypeId>,
    /// How many are being read for what is known of them.
    bounding: usize,
    /// The type parameters each place names where it is written.
    own: HashSet<(usize, TypeId)>,
}

/// Whether `name` is that of a type that waits where it is written.
pub(crate) fn waits_at_place(name: &str) -> bool {
    name.starts_with(PLACE)
}

/// The index of the place of the type that waits under `name`.
fn place_of(name: &str) -> Option<usize> {
    name.strip_prefix(PLACE)?.parse().ok()
}

impl Checker {
    /// Whether `name` is a type parameter here: of the alias being read, or of a declaration around.
    pub(crate) fn names_parameter(&self, name: &str) -> bool {
        self.deferred_params.last().is_some_and(|names| names.iter().any(|param| param == name))
            || self.lookup_type(name).is_some_and(|ty| matches!(self.types.get(ty), Type::Param(_)))
    }

    /// The name `ty` is when it is a type parameter alone.
    pub(crate) fn parameter_name(&self, ty: &TsType) -> Option<String> {
        let TsType::TsTypeRef(reference) = ty else { return None };
        let TsEntityName::Ident(name) = &reference.type_name else { return None };
        (reference.type_params.is_none() && self.names_parameter(&name.sym)).then(|| name.sym.to_string())
    }

    /// Runs `read` where `name` is the type `ty`.
    pub(crate) fn with_named_type<R>(&mut self, name: &str, ty: TypeId, read: impl FnOnce(&mut Self) -> R) -> R {
        self.push_scope();
        self.declare_type(name, ty);
        self.declared.substituted.push(name.to_owned());
        let result = read(self);
        self.declared.substituted.pop();
        self.pop_scope();
        result
    }

    /// `written`, a conditional or a mapped type, as one that waits for the types of the names it reads.
    pub(crate) fn waiting_here(&mut self, written: &TsType) -> TypeId {
        let names = self.names_around(written);
        let args: Vec<TypeId> = names.iter().filter_map(|name| self.lookup_type(name)).collect();
        let place = self.place(written, names);
        if self.deferred_depth == 0 && !self.reads_again() {
            let params = args.iter().filter(|arg| matches!(self.types.get(**arg), Type::Param(_)));
            self.declared.places.own.extend(params.map(|param| (place, *param)));
        }
        let ty = self.types.intern(Type::Utility { name: format!("{PLACE}{place}"), args });
        if let (Some(text), None) = (self.text_of(written), self.types.name(ty)) {
            self.types.set_name(ty, &text);
        }
        self.note_waiting(ty);
        ty
    }

    /// Records what is known of `ty`, a type that waits, once the declarations are read.
    pub(crate) fn note_waiting(&mut self, ty: TypeId) {
        if !matches!(self.types.get(ty), Type::Utility { .. }) || self.types.bounds(ty).is_some() {
            return;
        }
        if self.building_types {
            self.declared.places.unbounded.push(ty);
        } else {
            self.bound_waiting(ty);
        }
    }

    /// Whether `ty` is a mapped type over the keys of a tuple that spreads the very type parameter it is written over:
    /// `{ [P in keyof T]: X }` for `[...T, 1]`. What it gives for that part is itself again, without end.
    pub(crate) fn is_endless_mapped(&self, ty: TypeId) -> bool {
        let Type::Utility { name, .. } = self.types.get(ty) else { return false };
        let source = self.types.template(ty).and_then(|template| template.source);
        let (Some(place), Some(source)) = (place_of(name), source) else { return false };
        let Type::Utility { args, .. } = self.types.get(source) else { return false };
        self.is_spread_tuple(source) && args.iter().any(|arg| self.declared.places.own.contains(&(place, *arg)))
    }

    fn text_of(&self, written: &TsType) -> Option<String> {
        let span = written.span();
        let text = &self.modules.get(self.file)?.text;
        text.get(offset(span.lo) as usize..offset(span.hi) as usize).map(str::to_owned)
    }

    fn written(&self, written: &TsType) -> Written {
        let inner = self.scopes.get(1..).unwrap_or_default();
        let names_local =
            names_in(&[written]).iter().any(|name| inner.iter().any(|scope| scope.generic(name).is_some()));
        let text = self.text_of(written).filter(|_| !names_local);
        text.map_or_else(|| Written::At(written.span().lo), Written::Text)
    }

    /// The names `written` reads that something around it declares, inside its module.
    fn names_around(&self, written: &TsType) -> Vec<String> {
        let mut read = names_in(&[written]);
        let inner = self.scopes.get(1..).unwrap_or_default();
        read.retain(|name| {
            let scope = inner.iter().rev().find(|scope| scope.declares_type(name));
            scope.is_some_and(|scope| scope.generic(name).is_none())
        });
        read
    }

    fn place(&mut self, written: &TsType, names: Vec<String>) -> usize {
        let key = (self.file, self.written(written), names);
        if let Some(place) = self.declared.places.known.get(&key) {
            return *place;
        }
        let names = key.2.clone();
        let params = names.iter().filter(|name| self.names_parameter(name)).cloned().collect();
        let place = Place { written: written.clone(), module: self.file, names, params };
        let places = &mut self.declared.places.written;
        places.push(Arc::new(place));
        let index = places.len() - 1;
        self.declared.places.known.insert(key, index);
        index
    }

    /// The type that waits under `name`, read again with the types `args` of its names.
    pub(crate) fn read_again(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        let Some(index) = place_of(name) else { return well_known::ERROR };
        let key = (index, args.to_vec());
        if let Some(done) = self.declared.places.done.get(&key) {
            return *done;
        }
        if self.declared.places.reading.contains(&key) {
            return self.types.intern(Type::Utility { name: name.to_owned(), args: args.to_vec() });
        }
        let depth = self.declared.places.reading.len();
        self.declared.places.reading.push(key.clone());
        let ty = self.at_place(name, args, |checker, written| {
            if depth < MAX_DEPTH {
                return checker.resolve(written);
            }
            let message = "Type instantiation is excessively deep and possibly infinite.".to_owned();
            checker.report_official(2589, written.span(), message);
            well_known::ERROR
        });
        let ty = ty.unwrap_or(well_known::ERROR);
        self.declared.places.reading.pop();
        // While declarations are built, a name may still stand for nothing.
        if !self.building_types {
            self.declared.places.done.insert(key, ty);
        }
        ty
    }

    /// Whether the program has types that wait where they are written.
    pub(crate) fn has_waiting_places(&self) -> bool {
        !self.declared.places.written.is_empty()
    }

    /// Whether a type that waited is being read again: what is wrong in it was reported where it is declared.
    pub(crate) fn reads_again(&self) -> bool {
        !self.declared.places.reading.is_empty() || self.declared.places.bounding > 0
    }

    /// Runs `read` where the type that waits under `name` is written, with the types `args` of its names. What it finds
    /// wrong there was reported when the declaration was checked, except a type without end.
    pub(crate) fn at_place<R>(
        &mut self,
        name: &str,
        args: &[TypeId],
        read: impl FnOnce(&mut Self, &TsType) -> R,
    ) -> Option<R> {
        let place = Arc::clone(self.declared.places.written.get(place_of(name)?)?);
        let reported = std::mem::take(&mut self.diagnostics);
        let within = |checker: &mut Self| {
            checker.push_scope();
            for (name, ty) in place.names.iter().zip(args) {
                checker.declare_type(name, *ty);
            }
            checker.deferred_params.push(place.params.clone());
            let result = read(checker, &place.written);
            checker.deferred_params.pop();
            checker.pop_scope();
            result
        };
        let result = if place.module == self.file {
            Some(within(self))
        } else if crate::library::is_library_file(place.module) {
            Some(self.in_library(place.module, within))
        } else {
            self.in_module(place.module, within)
        };
        let found = std::mem::replace(&mut self.diagnostics, reported);
        self.diagnostics.extend(found.into_iter().filter(|d| d.official == 2589).take(1));
        result
    }

    /// The position among the names of the type that waits under `name` of the one called `of`.
    pub(crate) fn name_position(&self, name: &str, of: &str) -> Option<usize> {
        self.declared.places.written.get(place_of(name)?)?.names.iter().position(|known| known == of)
    }

    /// Records what is known of the types met while declarations were built, once they are.
    pub(crate) fn bound_met(&mut self) {
        if self.building_types || self.declared.places.unbounded.is_empty() {
            return;
        }
        for ty in std::mem::take(&mut self.declared.places.unbounded) {
            self.bound_waiting(ty);
        }
        // Until now they fitted everything.
        self.relations.forget();
    }

    /// Records what is known of `ty`, a type that waits where it is written. One found in a part of a part of another is
    /// left without, since a type that names itself there has no end.
    fn bound_waiting(&mut self, ty: TypeId) {
        const OPEN: Bounds = Bounds { read: well_known::ERROR, write: well_known::ERROR };
        if self.types.bounds(ty).is_some() || self.declared.places.bounding >= MAX_BOUNDS_DEPTH {
            return;
        }
        let Type::Utility { name, args } = self.types.get(ty).clone() else { return };
        self.types.set_bounds(ty, OPEN);
        self.declared.places.bounding += 1;
        if !waits_at_place(&name) {
            let bounds = if crate::spread_tuples::spread_kinds(&name).is_some() {
                self.spread_tuple_bounds(&name, &args)
            } else {
                self.utility_bounds(ty, &name, &args)
            };
            self.declared.places.bounding -= 1;
            return self.types.set_bounds(ty, bounds);
        }
        let bounds = self.at_place(&name, &args, |checker, written| match written {
            TsType::TsConditionalType(conditional) => checker.conditional_bounds(conditional),
            TsType::TsMappedType(mapped) => {
                if let Some(template) = checker.mapped_template(mapped, &name) {
                    checker.types.set_template(ty, template);
                }
                Bounds { read: checker.mapped_read(mapped), write: well_known::NEVER }
            }
            _ => OPEN,
        });
        self.declared.places.bounding -= 1;
        self.types.set_bounds(ty, bounds.unwrap_or(OPEN));
    }
}

/// The names of types that `types` read, each once.
pub(crate) fn names_in(types: &[&TsType]) -> Vec<String> {
    struct Names(Vec<String>);
    impl<'a> crate::walk::Visit<'a> for Names {
        fn ts_type(&mut self, ty: &'a TsType) {
            if let TsType::TsTypeRef(reference) = ty
                && let TsEntityName::Ident(name) = &reference.type_name
                && !self.0.iter().any(|known| *known == *name.sym)
            {
                self.0.push(name.sym.to_string());
            }
            crate::walk::walk_type(self, ty);
        }
    }
    let mut names = Names(Vec::new());
    for ty in types {
        crate::walk::Visit::ts_type(&mut names, ty);
    }
    names.0
}

impl Interner {
    /// The type parameters `id` names anywhere, in the arguments of generic types too.
    pub(crate) fn every_param(&self, id: TypeId) -> Vec<u32> {
        let mut seen = HashSet::new();
        let mut params = Vec::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            if !seen.insert(current) {
                continue;
            }
            if let Type::Param(param) = self.get(current)
                && !params.contains(param)
            {
                params.push(*param);
            }
            self.push_parts(current, &mut pending);
        }
        params
    }
}
