//! What the checks of the templates of `rt:text` share: the names that a call has, the fields of a type, and
//! what they report.

use std::ops::Range;

use rtc_diag::Code;
use rtc_swc::ast::{Expr, Ident, MemberExpr, MemberProp};
use rtc_swc::common::Span;
use rtc_types::intern::{Interner, Place, Type, TypeId, well_known};
use rtc_types::ir::{Program, SymbolId};

/// A template that its call does not fit, at some bytes of a module of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Misfit {
    pub code: Code,
    pub file: usize,
    pub at: Range<u32>,
    pub message: String,
}

impl Misfit {
    /// One at `span` of a file, without its message.
    pub(crate) fn at(code: Code, file: usize, span: Span) -> Self {
        // The positions of the parser start at 1.
        let at = span.lo.0.saturating_sub(1)..span.hi.0.saturating_sub(1);
        Self { code, file, at, message: String::new() }
    }
}

/// The names of a file of a program.
#[derive(Clone, Copy)]
pub(crate) struct Names<'p> {
    pub program: &'p Program,
    pub file: usize,
}

impl Names<'_> {
    /// The symbol that `expr` names, by its name or as a member of `import * as`: the exported one for an import.
    pub(crate) fn named(&self, expr: &Expr) -> Option<SymbolId> {
        match expr {
            Expr::Ident(name) => self.referred(name),
            Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) => {
                let Expr::Ident(module) = &**obj else { return None };
                let module = self.program.symbols[self.referred(module)?].namespace?;
                let exports = &self.program.module(module)?.export_symbols;
                let (_, symbol) = exports.iter().find(|(exported, _)| **exported == *name.sym)?;
                self.exported(*symbol)
            }
            _ => None,
        }
    }

    fn referred(&self, name: &Ident) -> Option<SymbolId> {
        self.exported(self.program.symbol_of(self.file, name)?)
    }

    /// The symbol that `symbol` leads to through the modules that export it again.
    pub(crate) fn exported(&self, symbol: SymbolId) -> Option<SymbolId> {
        std::iter::successors(Some(symbol), |symbol| self.program.symbols[*symbol].target).last()
    }
}

/// What the type of an object says of a field.
pub(crate) enum Field {
    Of(TypeId),
    Missing,
    /// It does not say all the fields that its values have.
    Unknown,
}

/// The field `name` of the values of `object`: of any member of a union that has it.
pub(crate) fn field(types: &mut Interner, object: Option<TypeId>, name: &str) -> Field {
    let Some(object) = object else { return Field::Missing };
    let expanded = types.expand(object);
    let mut found = Vec::new();
    for member in types.members(expanded) {
        let member = types.expand(member);
        if is_absent(member) || is_primitive(types, member) {
            continue;
        }
        if !matches!(types.get(member), Type::Object { .. }) {
            return Field::Unknown;
        }
        // A template reads the fields that the object itself has, so no getter and no method of its class.
        let fields = types.declared_properties(member);
        found.extend(fields.iter().find(|p| p.name == name && p.place == Place::Own).map(|p| p.ty));
    }
    if found.is_empty() { Field::Missing } else { Field::Of(types.union(&found)) }
}

pub(crate) fn is_absent(ty: TypeId) -> bool {
    [well_known::NULL, well_known::UNDEFINED].contains(&ty)
}

/// Whether `ty` is a primitive that is no number.
pub(crate) fn is_no_number(types: &Interner, ty: TypeId) -> bool {
    [well_known::STRING, well_known::BOOLEAN].contains(&ty)
        || is_absent(ty)
        || matches!(types.get(ty), Type::StringLiteral(_) | Type::BooleanLiteral(_))
}

pub(crate) fn is_primitive(types: &Interner, ty: TypeId) -> bool {
    is_no_number(types, ty)
        || [well_known::NUMBER, well_known::BIGINT].contains(&ty)
        || matches!(types.get(ty), Type::NumberLiteral(_) | Type::BigIntLiteral(_))
}
