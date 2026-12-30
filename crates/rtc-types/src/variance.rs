//! Variance of the parameters of a generic type (007 T008, FR-004): two instances of one generic relate by their
//! arguments, each in the direction its parameter is used in, so `Promise<string>` does not fit `Promise<number>`
//! however loosely the methods of one compare with those of the other.

use crate::intern::{Interner, Type, TypeId, well_known};
use crate::relate::Relations;

/// The type parameters an instance is measured with: `SUB` fits `SUPER`, and `OTHER` neither.
const SUPER: u32 = u32::MAX;
const SUB: u32 = u32::MAX - 1;
const OTHER: u32 = u32::MAX - 2;

/// How a parameter of a generic type is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Variance {
    /// An instance fits one with a wider argument.
    covariant: bool,
    /// An instance fits one with a narrower argument.
    contravariant: bool,
    /// The argument does not matter.
    independent: bool,
}

/// What is known of the variance of a generic type.
#[derive(Clone, Debug)]
pub(crate) enum Measured {
    /// It is being measured.
    Running,
    /// Its body is not known yet.
    Unknown,
    /// Its body holds a type worked out from the arguments, which the measure does not see whole, so its instances are
    /// compared by their structure.
    Structural(Vec<Variance>),
    /// How it uses each parameter.
    Known(Vec<Variance>),
}

impl Relations {
    /// Whether an instance of `generic` with the arguments `from` fits one with the arguments `to`; `None` when only
    /// their structure tells.
    pub(crate) fn by_variance(
        &mut self,
        types: &mut Interner,
        generic: u32,
        from: &[TypeId],
        to: &[TypeId],
    ) -> Option<bool> {
        let variances = match self.measured(types, generic) {
            Measured::Running => return Some(true),
            Measured::Unknown | Measured::Structural(_) => return None,
            Measured::Known(variances) => variances,
        };
        if variances.len() != from.len() || from.len() != to.len() {
            return None;
        }
        Some(variances.iter().zip(from.iter().zip(to)).all(|(variance, (a, b))| {
            variance.independent
                || match (variance.covariant, variance.contravariant) {
                    (true, true) => self.assignable(types, *a, *b) || self.assignable(types, *b, *a),
                    (true, false) => self.assignable(types, *a, *b),
                    (false, true) => self.assignable(types, *b, *a),
                    (false, false) => self.assignable(types, *a, *b) && self.assignable(types, *b, *a),
                }
        }))
    }

    /// Whether a value of `generic` only takes what its parameter `index` stands for and gives none.
    pub(crate) fn only_takes(&mut self, types: &mut Interner, generic: u32, index: usize) -> bool {
        let (Measured::Known(variances) | Measured::Structural(variances)) = self.measured(types, generic) else {
            return false;
        };
        variances.get(index).is_some_and(|variance| variance.contravariant && !variance.covariant)
    }

    /// The same, whether or not its methods take their parameters either way: `TNext` of an iterator.
    pub(crate) fn never_gives(&mut self, types: &mut Interner, generic: u32, index: usize) -> bool {
        let (Measured::Known(variances) | Measured::Structural(variances)) = self.measured(types, generic) else {
            return false;
        };
        variances.get(index).is_some_and(|variance| variance.contravariant)
    }

    /// The variance of `generic`, measured the first time its instances are compared.
    fn measured(&mut self, types: &mut Interner, generic: u32) -> Measured {
        let body = types.generic_body(generic);
        if let Some((_, known)) = self.variances.get(&generic).filter(|(measured, _)| *measured == body) {
            return known.clone();
        }
        let measured = if body == well_known::ERROR {
            Measured::Unknown
        } else {
            let is_worked_out = types.has_worked_out_type(generic);
            self.variances.insert(generic, (body, Measured::Running));
            // What is decided meanwhile rests on the answers of the generics being measured, so it is not kept.
            let cache = std::mem::take(&mut self.cache);
            let asking = std::mem::take(&mut self.asking);
            let expanding = std::mem::take(&mut self.expanding);
            let count = types.generic_params(generic).len();
            let known = (0..count).map(|i| self.measure(types, generic, i)).collect();
            self.cache = cache;
            self.asking = asking;
            self.expanding = expanding;
            if is_worked_out { Measured::Structural(known) } else { Measured::Known(known) }
        };
        self.variances.insert(generic, (body, measured.clone()));
        measured
    }

    /// How `generic` uses its parameter `index`: its instances with two related arguments are compared both ways.
    fn measure(&mut self, types: &mut Interner, generic: u32, index: usize) -> Variance {
        let params = types.generic_params(generic);
        let [wide, narrow, other] = [SUPER, SUB, OTHER].map(|marker| types.intern(Type::Param(marker)));
        types.set_constraint(SUB, wide);
        let mut instance = |argument: TypeId| {
            let args: Vec<(u32, TypeId)> = params
                .iter()
                .enumerate()
                .map(|(i, p)| (*p, if i == index { argument } else { types.intern(Type::Param(*p)) }))
                .collect();
            types.instance_body(generic, &args)
        };
        let [wide, narrow, other] = [wide, narrow, other].map(&mut instance);
        // The bodies are compared by their members, whatever was said of them as instances of the generic.
        let mut fits = |from: TypeId, to: TypeId| {
            types.forget_opened(&[from, to]);
            self.cache.remove(&(from, to));
            self.assignable(types, from, to)
        };
        let covariant = fits(narrow, wide);
        let contravariant = fits(wide, narrow);
        let independent = covariant && contravariant && fits(other, wide);
        Variance { covariant, contravariant, independent }
    }
}

impl Interner {
    /// Whether `generic` has a function whose parameters are those that a type parameter lists, `(...args: T) => void`: one
    /// that takes fewer arguments fits, which the variance of `T` does not tell.
    pub(crate) fn lists_parameters(&self, generic: u32) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut pending = vec![self.generic_body(generic)];
        while let Some(current) = pending.pop() {
            if !seen.insert(current) {
                continue;
            }
            let lists = |call: &crate::intern::Signature| {
                call.params.last().is_some_and(|p| p.rest && matches!(self.get(p.ty), Type::Param(_)))
            };
            match self.get(current) {
                Type::Object { calls, .. } if calls.iter().any(lists) => return true,
                Type::Instance { generic, args } if !args.is_empty() => {
                    pending.extend(args);
                    pending.push(self.generic_body(*generic));
                }
                _ => self.push_parts(current, &mut pending),
            }
        }
        false
    }

    /// Whether a type worked out from its arguments (`Partial<T>`) is in the body of `generic` or in
    /// those of the generics it names.
    fn has_worked_out_type(&self, generic: u32) -> bool {
        let mut bodies = std::collections::HashSet::from([generic]);
        let mut seen = std::collections::HashSet::new();
        let mut pending = vec![self.generic_body(generic)];
        while let Some(current) = pending.pop() {
            if !seen.insert(current) {
                continue;
            }
            match self.get(current) {
                Type::Utility { .. } => return true,
                Type::Instance { generic, args } => {
                    pending.extend(args);
                    if bodies.insert(*generic) {
                        pending.push(self.generic_body(*generic));
                    }
                }
                _ => self.push_parts(current, &mut pending),
            }
        }
        false
    }
}
