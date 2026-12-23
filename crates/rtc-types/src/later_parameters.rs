//! The parameters a default names before their turn: `(a = () => b, b = 1)`. A function reads them once the call has
//! bound them all; what runs with the default finds no value there (TS2373, and TS2372 for the parameter itself).

use rtc_swc::ast::{Ident, Pat};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{BodyRuns, Checker, Symbol, SymbolKind};
use crate::intern::{TypeId, well_known};

/// The parameters of a function whose defaults are being checked.
#[derive(Clone, Debug, Default)]
pub(crate) struct LaterParameters {
    /// Their names, in order, with the place of each and the parameter it is part of.
    names: Vec<(String, Span, usize)>,
    /// The parameters, when one before the last has a default.
    pats: Vec<Pat>,
    /// Those whose type is being worked out for a read before their turn.
    working: Vec<usize>,
    /// The parameter being checked.
    current: usize,
    /// How many scopes, functions and field values were open there.
    scopes: usize,
    functions: usize,
    fields: usize,
    /// The file and the place they take in it.
    place: (usize, Span),
}

impl Checker {
    /// Opens the parameters `params` of a function, whose scope is the innermost one.
    pub(crate) fn open_parameters(&mut self, params: &[&Pat]) {
        let mut names = Vec::new();
        for (position, pat) in params.iter().enumerate() {
            let mut own = Vec::new();
            crate::patterns::pattern_names(pat, &mut own);
            names.extend(own.into_iter().map(|(name, at)| (name, at, position)));
        }
        let (scopes, functions) = (self.scopes.len(), self.returns.len());
        // The default itself is checked as the value of a field is.
        let fields = self.declared.field_scopes.len() + 1;
        let ends = params.first().zip(params.last());
        let place = ends.map_or(Span::default(), |(first, last)| Span { lo: first.span().lo, hi: last.span().hi });
        let place = (self.file, place);
        let read_early = params.iter().rev().skip(1).any(|pat| matches!(pat, Pat::Assign(_)));
        let pats = if read_early { params.iter().map(|pat| (*pat).clone()).collect() } else { Vec::new() };
        self.declared.later_parameters.push(LaterParameters {
            names,
            pats,
            working: Vec::new(),
            current: 0,
            scopes,
            functions,
            fields,
            place,
        });
    }

    /// Goes on to the next parameter.
    pub(crate) fn next_parameter(&mut self) {
        if let Some(open) = self.declared.later_parameters.last_mut() {
            open.current += 1;
        }
    }

    /// Closes the parameters of the function opened last.
    pub(crate) fn close_parameters(&mut self) {
        self.declared.later_parameters.pop();
    }

    /// The type of `ident` when it names a parameter that is not bound yet, in the default of one before it.
    pub(crate) fn later_parameter(&mut self, ident: &Ident) -> Option<TypeId> {
        let found = self.lookup(&ident.sym).map(|index| self.symbols[index].depth);
        let (at, position, group) =
            self.declared.later_parameters.iter().enumerate().rev().find_map(|(group, open)| {
                let (file, place) = open.place;
                if file != self.file || ident.span.lo < place.lo || ident.span.hi > place.hi {
                    return None;
                }
                let (_, at, position) = open.names.iter().find(|(name, ..)| **name == *ident.sym)?;
                (*position >= open.current && found.is_none_or(|depth| depth < open.scopes))
                    .then_some((*at, *position, group))
            })?;
        if !self.runs_after(group) {
            self.report_later(ident, position == self.declared.later_parameters[group].current, group);
            return Some(well_known::ERROR);
        }
        let index = self.reserved_symbol(ident, at, (group, position));
        self.ir.reference(self.file, ident, index);
        Some(self.symbols[index].ty)
    }

    /// Whether what is being checked runs after the call has bound the parameters of `group`: in a function that is
    /// not called where it is written, in an `async` one or a generator, or in the value of an instance field.
    fn runs_after(&self, group: usize) -> bool {
        let open = &self.declared.later_parameters[group];
        let runs_later = |function: &crate::binder::ReturnContext| {
            function.runs != BodyRuns::Here || function.kind.is_async || function.kind.is_generator
        };
        self.declared.field_scopes.len() > open.fields || self.returns.iter().skip(open.functions).any(runs_later)
    }

    fn report_later(&mut self, ident: &Ident, itself: bool, group: usize) {
        let name = &ident.sym;
        if itself {
            return self.report_official(2372, ident.span, format!("Parameter '{name}' cannot reference itself."));
        }
        let open = &self.declared.later_parameters[group];
        let from = open.names.iter().find(|(_, _, position)| *position == open.current).map(|(name, ..)| name.clone());
        let from = from.unwrap_or_default();
        let message = format!("Parameter '{from}' cannot reference identifier '{name}' declared after it.");
        self.report_official(2373, ident.span, message);
    }

    /// The symbol of the parameter declared at `at`, which [`Checker::declare`] gives its type in its turn.
    fn reserved_symbol(&mut self, ident: &Ident, at: Span, (group, position): (usize, usize)) -> usize {
        if let Some(index) = self.declared.reserved_parameters.get(&(self.file, at)) {
            return *index;
        }
        let ty = self.type_before_turn(&ident.sym, group, position);
        let depth = self.declared.later_parameters[group].scopes;
        let index = self.symbols.len();
        self.symbols.push(Symbol {
            ty,
            kind: SymbolKind::Parameter,
            decl: at,
            assigned: true,
            reached: true,
            duplicate_reported: false,
            alias: None,
            name: ident.sym.to_string(),
            file: self.file,
            depth,
        });
        self.declared.reserved_parameters.insert((self.file, at), index);
        index
    }

    /// The type of the parameter `name`, part of the one at `position`, before its turn: what it declares or what its
    /// default gives. One that leads back to itself has none (TS7022 where it is declared). Its turn reports its errors.
    fn type_before_turn(&mut self, name: &str, group: usize, position: usize) -> TypeId {
        let open = &mut self.declared.later_parameters[group];
        let Some(pat) = open.pats.get(position).filter(|_| !open.working.contains(&position)).cloned() else {
            return well_known::ERROR;
        };
        open.working.push(position);
        let reported = self.diagnostics.len();
        self.push_scope();
        self.bind_alone(&pat);
        let ty = self.lookup_local(name).map_or(well_known::ERROR, |index| self.symbols[index].ty);
        self.pop_scope();
        self.diagnostics.truncate(reported);
        self.declared.later_parameters[group].working.pop();
        ty
    }
}
