//! The types that the calls of `rt:validate`, of `rt:json` and of `msgpack.decode` are given:
//! `validate::type` for one that no value can be checked against, and `validate::pattern` for one with a `Pattern`
//! that is no regular expression.

use rt_std_text::dfa;
use rtc_analysis::validated::{Classes, DATE, Kind, reached_with};
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, MemberExpr, MemberProp};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::Program;

use crate::text_names::{Misfit, Names};

/// The module of `rt:validate`, by its name in the program. It takes some of what it exports from others.
const MODULE: &str = "rt:validate/mod.ts";
/// Its functions that make a validator of their type argument.
const FUNCTIONS: [&str; 5] = ["validate", "tryValidate", "is", "validator", "jsonSchema"];
/// The object of `rt:json` whose functions read a text as their type argument, by its module and its name.
const JSON: (&str, &str) = ("rt:json/mod.ts", "json");
const READERS: [&str; 4] = ["parse", "tryParse", "parseLines", "codec"];
/// The module and the function that read `MessagePack`.
const MSGPACK: (&str, &str) = ("rt:encoding/msgpack.ts", "decode");
/// The module and the classes whose objects a text of JSON writes.
const TIME: &str = "rt:time/";
const TIMES: [&str; 6] = ["Duration", "PlainDate", "PlainDateTime", "PlainTime", "Timestamp", ZONED];
/// The one whose text names a time zone.
const ZONED: &str = "ZonedDateTime";
/// The class of the bytes that `MessagePack` gives.
const BYTES: (&str, &str) = ("rt:bytes/bytes.ts", "Bytes");

/// A type that a call asks a validator or a decoder of.
struct Asked {
    file: usize,
    span: Span,
    ty: TypeId,
    /// Whether the call reads a text, where a `decimal` keeps its digits.
    reads_text: bool,
    /// Whether the value may have objects of some classes.
    classes: Classes,
}

/// The types of the program that have no validator, in the order of their calls.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let mut types = program.types.clone();
    let mut out = Vec::new();
    for Asked { file, span, ty, reads_text, classes } in asked(program) {
        let mut report = |code: Code, message: String| out.push(Misfit { message, ..Misfit::at(code, file, span) });
        let inside = reached_with(program, &mut types, ty, classes).and_then(|inside| {
            let is_known = |ty| if reads_text { written_class(program, ty).is_some() } else { is_packed(program, ty) };
            let other = inside.iter().find(|one| matches!(one.kind, Kind::Instance(ty) if !is_known(ty)));
            other.map_or(Ok(()), |other| Err(other.ty)).map(|()| inside)
        });
        match inside {
            // The code that calls the generic function gives the type.
            Err(wrong) if is_given(&types, wrong) => {}
            Err(wrong) => {
                report(Code::ValidateType, format!("no value can be validated as a `{}`", types.display(wrong)));
            }
            // A value of `JSON.parse` has its numbers rounded; `rt:json` reads them from the text.
            Ok(inside) if !reads_text && inside.iter().any(|one| one.kind == Kind::Decimal) => {
                report(Code::ValidateType, "no value can be validated as a `decimal`".to_owned());
            }
            Ok(inside) => {
                for pattern in inside.iter().flat_map(|one| &one.refinements.patterns) {
                    if dfa::compile(pattern.as_bytes(), b"u").is_err() {
                        report(Code::ValidatePattern, format!("`{pattern}` is not a regular expression"));
                    }
                }
            }
        }
    }
    out
}

/// The name of the class of `rt:time` whose objects have the type `ty`, when a text of JSON writes them.
fn written_class(program: &Program, ty: TypeId) -> Option<&str> {
    let class = &program.classes[program.class_of_instance(ty)?];
    let is_of_time = program.module(class.file).is_some_and(|module| module.name.starts_with(TIME));
    Some(class.name.as_str()).filter(|name| is_of_time && TIMES.contains(name))
}

/// Whether the program reads from JSON a text that may name any time zone.
pub(crate) fn reads_zones(checked: &Checked) -> bool {
    let program = &checked.program;
    let mut types = program.types.clone();
    asked(program).into_iter().filter(|one| one.reads_text).any(|Asked { ty, .. }| {
        match reached_with(program, &mut types, ty, Classes::Taken) {
            Ok(inside) => inside
                .iter()
                .any(|one| matches!(one.kind, Kind::Instance(ty) if written_class(program, ty) == Some(ZONED))),
            // The code that calls the generic function gives the type, which may be one of those.
            Err(wrong) => is_given(&types, wrong),
        }
    })
}

/// Whether `MessagePack` gives objects of the type `ty`: data and instants.
pub(crate) fn is_packed(program: &Program, ty: TypeId) -> bool {
    let Some(class) = program.class_of_instance(ty) else {
        return program.library_interface(ty).is_some_and(|(name, _)| name == DATE);
    };
    let class = &program.classes[class];
    let module = program.module(class.file).map(|module| module.name.as_str());
    module == Some(BYTES.0) && class.name == BYTES.1
}

/// Whether the type arguments of a generic function decide what `ty` is: its parameter, or a type computed from it.
fn is_given(types: &Interner, ty: TypeId) -> bool {
    !matches!(types.get(ty), Type::Object { .. } | Type::Tuple { .. }) && types.mentions_param(ty)
}

fn asked(program: &Program) -> Vec<Asked> {
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    out: &'o mut Vec<Asked>,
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
    fn call(&self, call: &CallExpr) -> Option<Asked> {
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        let reads_text = self.reads_text(callee);
        let classes = if reads_text { Classes::Taken } else { self.classes_of(callee)? };
        let ty = *program.type_arguments_at(file, call.span)?.arguments.first()?;
        let span = call.type_args.as_ref().map_or_else(|| callee.span(), |written| written.span);
        Some(Asked { file, span, ty, reads_text, classes })
    }

    /// What `callee` does with the objects of a class; none when it is no function that makes a validator.
    fn classes_of(&self, callee: &Expr) -> Option<Classes> {
        if self.home_of(callee)? == MSGPACK {
            return Some(Classes::Taken);
        }
        self.is_validating(callee).then_some(Classes::Refused)
    }

    /// Whether `callee` is one of [`FUNCTIONS`], wherever the module takes it from.
    fn is_validating(&self, callee: &Expr) -> bool {
        let Names { program, .. } = self.names;
        let Some(module) = program.modules.iter().find(|module| module.name == MODULE) else { return false };
        let named = self.names.named(callee);
        let own = module.export_symbols.iter().filter(|(name, _)| FUNCTIONS.contains(&name.as_str()));
        own.map(|(_, symbol)| self.names.exported(*symbol)).any(|symbol| symbol == named)
    }

    /// Whether `callee` is a function of `json` that reads a text.
    fn reads_text(&self, callee: &Expr) -> bool {
        let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = callee else { return false };
        READERS.contains(&&*name.sym) && self.home_of(obj) == Some(JSON)
    }

    /// The module that declares what `expr` names, and its name there.
    fn home_of(&self, expr: &Expr) -> Option<(&str, &str)> {
        let program = self.names.program;
        let symbol = &program.symbols[self.names.named(expr)?];
        Some((&program.module(symbol.file)?.name, &symbol.name))
    }
}
