//! `text::format-args` (025 FR-002): a template of `format` or `formatTo` of `rt:text` that is known when the program
//! is checked, against the arguments of its call.

use std::ops::Range;

use rt_std_text::format::{Argument, Invalid, NUMBER_KINDS, Placeholder, placeholders};
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, Ident, Lit, MemberExpr, MemberProp};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::{Interner, Type, TypeId, well_known};
use rtc_types::ir::{Program, SymbolId};

/// The folder of the modules of `rt:text`, by its name in the program.
const MODULE: &str = "rt:text/";
/// The functions, each with the place of its template among its arguments.
const FUNCTIONS: [(&str, usize); 2] = [("format", 0), ("formatTo", 1)];

/// A template that its call does not fit, at some bytes of a module of the program.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Misfit {
    pub file: usize,
    pub at: Range<u32>,
    pub message: String,
}

impl Misfit {
    pub const CODE: Code = Code::TextFormatArgs;
}

/// A call with its template.
struct Call {
    file: usize,
    at: Range<u32>,
    template: String,
    /// The types of the arguments, up to the first one that is spread.
    arguments: Vec<TypeId>,
    has_spread: bool,
}

/// The calls whose template does not fit their arguments, in the order of the program.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let calls = calls(&checked.program);
    let types = &mut checked.program.types;
    let mut out = Vec::new();
    for call in calls {
        let messages = match placeholders(&call.template) {
            Err(Invalid::Brace(_)) => vec!["a brace of the template has no pair; `{{` and `}}` are a brace".to_owned()],
            Err(Invalid::Spec(at)) => vec![format!("`{}` is not a specifier of a format", &call.template[at])],
            Ok(found) => found.iter().filter_map(|one| problem(types, &call, one)).collect(),
        };
        out.extend(messages.into_iter().map(|message| Misfit { file: call.file, at: call.at.clone(), message }));
    }
    out
}

/// What is wrong with a placeholder of the template of `call`.
fn problem(types: &mut Interner, call: &Call, placeholder: &Placeholder) -> Option<String> {
    let ty = match &placeholder.argument {
        Argument::At(place) => match call.arguments.get(*place) {
            Some(ty) => *ty,
            None if call.has_spread => return None,
            None => return Some(missing(*place, call.arguments.len())),
        },
        Argument::Field(_) if call.has_spread => return None,
        Argument::Field(name) => match field(types, call.arguments.last().copied(), name) {
            Field::Of(ty) => ty,
            Field::Unknown => return None,
            Field::Missing => return Some(format!("the last argument has no field `{name}`")),
        },
    };
    let kind = placeholder.kind.filter(|kind| NUMBER_KINDS.contains(*kind))?;
    let is_other = types.members(ty).into_iter().all(|member| is_no_number(types, member));
    is_other.then(|| format!("`{kind}` is for a number, and the argument is of type `{}`", types.display(ty)))
}

fn missing(place: usize, given: usize) -> String {
    match given {
        0 => format!("the template asks for the argument {place}, and the call gives none"),
        1 => format!("the template asks for the argument {place}, and the call gives one"),
        _ => format!("the template asks for the argument {place}, and the call gives {given}"),
    }
}

/// What the type of an object says of a field.
enum Field {
    Of(TypeId),
    Missing,
    /// It does not say all the fields that its values have.
    Unknown,
}

fn field(types: &mut Interner, object: Option<TypeId>, name: &str) -> Field {
    let Some(object) = object else { return Field::Missing };
    let object = types.expand(object);
    if is_no_object(types, object) {
        return Field::Missing;
    }
    if !matches!(types.get(object), Type::Object { .. }) {
        return Field::Unknown;
    }
    types.declared_properties(object).iter().find(|p| p.name == name).map_or(Field::Missing, |p| Field::Of(p.ty))
}

/// Whether `ty` is a primitive that is no number.
fn is_no_number(types: &Interner, ty: TypeId) -> bool {
    [well_known::STRING, well_known::BOOLEAN, well_known::NULL, well_known::UNDEFINED].contains(&ty)
        || matches!(types.get(ty), Type::StringLiteral(_) | Type::BooleanLiteral(_))
}

fn is_no_object(types: &Interner, ty: TypeId) -> bool {
    is_no_number(types, ty)
        || [well_known::NUMBER, well_known::BIGINT].contains(&ty)
        || matches!(types.get(ty), Type::NumberLiteral(_))
}

/// The calls of the modules of the program with a template that is known.
fn calls(program: &Program) -> Vec<Call> {
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { program, file: module.file, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    program: &'p Program,
    file: usize,
    out: &'o mut Vec<Call>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            self.out.extend(self.call(call));
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    fn call(&self, call: &CallExpr) -> Option<Call> {
        let Callee::Expr(callee) = &call.callee else { return None };
        let place = self.place_of_template(self.named(callee)?)?;
        let template = call.args.get(place).filter(|_| call.args[..=place].iter().all(|arg| arg.spread.is_none()))?;
        let given = &call.args[place + 1..];
        let whole = given.iter().take_while(|arg| arg.spread.is_none());
        let arguments = whole.map(|arg| self.program.type_of(self.file, &arg.expr)).collect::<Option<Vec<_>>>()?;
        // The positions of the parser start at 1.
        let span = template.expr.span();
        Some(Call {
            file: self.file,
            at: span.lo.0.saturating_sub(1)..span.hi.0.saturating_sub(1),
            template: self.text(&template.expr)?,
            has_spread: arguments.len() < given.len(),
            arguments,
        })
    }

    /// The symbol of `name`, the exported one for an import.
    fn referred(&self, name: &Ident) -> Option<SymbolId> {
        self.exported(self.program.symbol_of(self.file, name)?)
    }

    fn exported(&self, symbol: SymbolId) -> Option<SymbolId> {
        std::iter::successors(Some(symbol), |symbol| self.program.symbols[*symbol].target).last()
    }

    /// The function that `callee` names, by its name or as a member of `import * as`.
    fn named(&self, callee: &Expr) -> Option<SymbolId> {
        match callee {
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

    /// The place of the template among the arguments of the function `symbol`, when it is one of `rt:text`.
    fn place_of_template(&self, symbol: SymbolId) -> Option<usize> {
        let info = &self.program.symbols[symbol];
        let (_, place) = FUNCTIONS.into_iter().find(|(name, _)| *name == info.name)?;
        self.program.module(info.file)?.name.starts_with(MODULE).then_some(place)
    }

    /// The text of `expr`, when it is a literal or a constant that holds one.
    fn text(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Lit(Lit::Str(text)) => text.value.as_str().map(str::to_owned),
            Expr::Tpl(template) if template.exprs.is_empty() => {
                template.quasis.first()?.cooked.as_ref()?.as_str().map(str::to_owned)
            }
            _ => match self.program.types.get(self.program.type_of(self.file, expr)?) {
                Type::StringLiteral(text) => Some(text.clone()),
                _ => None,
            },
        }
    }
}
