//! The type of what is under the cursor.

use rt_project::analysis::Analysis;
use rtc_swc::ast::{Expr, Ident, Pat};
use rtc_syntax::walk::{self, Visit};
use rtc_types::intern::TypeId;

use crate::names::{Place, Unit};

/// Looks for the smallest expression or name at an offset.
struct Under<'a> {
    offset: u32,
    analysis: &'a Analysis,
    file: usize,
    found: Option<(u32, TypeId)>,
}

impl Under<'_> {
    fn add(&mut self, place: Place, ty: Option<TypeId>) {
        let size = place.end - place.start;
        let Some(ty) = ty.filter(|_| place.holds(0, self.offset)) else { return };
        if self.found.is_none_or(|(smallest, _)| size <= smallest) {
            self.found = Some((size, ty));
        }
    }

    fn ident(&mut self, ident: &Ident) {
        let program = &self.analysis.checked.program;
        let symbol = program.symbol_of(self.file, ident);
        self.add(Place::of(0, ident), symbol.map(|symbol| program.symbols[symbol].ty));
    }
}

impl<'a> Visit<'a> for Under<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if Place::of(0, expr).holds(0, self.offset) {
            let ty = self.analysis.checked.program.type_of(self.file, expr);
            // On the name of a member the type is that of the member; the object is visited next.
            self.add(Place::of(0, expr), ty);
            walk::walk_expr(self, expr);
        }
    }

    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Ident(ident) = pat {
            self.ident(&ident.id);
        }
        walk::walk_pat(self, pat);
    }
}

/// The type of the value at an offset of a module, after narrowing there.
#[must_use]
pub fn type_at(analysis: &Analysis, unit: &Unit<'_>, offset: u32) -> Option<TypeId> {
    let mut under = Under { offset, analysis, file: unit.file, found: None };
    walk::walk_module(&mut under, unit.ast);
    under.found.map(|(_, ty)| ty).or_else(|| declared_type(analysis, unit, offset))
}

/// The type of the declaration whose name is at an offset of a module.
#[must_use]
pub fn declared_type(analysis: &Analysis, unit: &Unit<'_>, offset: u32) -> Option<TypeId> {
    let own = analysis.checked.program.symbols.iter().filter(|symbol| symbol.file == unit.file);
    let place = |span| Place::of(unit.source, span);
    // A loop declares its variable twice: without a type while what it goes through is read, and then with it.
    own.map(|symbol| (place(&symbol.decl), symbol.ty)).rfind(|(at, _)| at.holds(unit.source, offset)).map(|(_, ty)| ty)
}
