//! The types that a program asks of a path and of a query, which come as texts (033 FR-008): `route::parameter` for one
//! with a property that no text gives.

use rtc_analysis::text_forms::{NoText, text_fields};
use rtc_diag::Code;
use rtc_swc::ast::{Callee, Expr, MemberProp};
use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::intern::{Access, Interner, Property, Type, TypeId, well_known};
use rtc_types::ir::Program;
use rtc_types::{APPLICATION, Checked, Origin};

use crate::text_names::Misfit;

/// The module of `Ctx`, by its name in the program.
const MODULE: &str = "rt:web/context.ts";
const CLASS: &str = "Ctx";
const QUERY: &str = "query";

/// A type that is made of texts, and where the program says it.
struct Asked {
    /// What the texts are of.
    what: &'static str,
    ty: TypeId,
    misfit: Misfit,
}

/// The types with a property that no text gives: those of the handlers at `origins`, and then those of the queries.
pub(crate) fn misfits(checked: &Checked, origins: &[Origin]) -> Vec<Misfit> {
    let program = &checked.program;
    let mut types = program.types.clone();
    let mut out = Vec::new();
    for Asked { what, ty, misfit } in handlers(program, origins).into_iter().chain(queries(program)) {
        let Err(NoText { name, ty }) = text_fields(program, &mut types, ty) else { continue };
        // The code that calls the generic function gives the type.
        if matches!(types.get(ty), Type::Param(_)) {
            continue;
        }
        let shown = types.display(ty);
        let message = if name.is_empty() {
            format!("{what} is an object with a property for each name, and not `{shown}`")
        } else {
            format!("`{name}` of {what} is a `{shown}`, which no text gives")
        };
        out.push(Misfit { message, ..misfit });
    }
    out
}

/// The parameters that each handler declares, at its name.
fn handlers(program: &Program, origins: &[Origin]) -> Vec<Asked> {
    let Some(application) = program.modules.iter().find(|module| module.name == APPLICATION) else { return Vec::new() };
    let asked = origins.iter().filter(|origin| origin.parameters.is_some()).filter_map(|origin| {
        let call = Span { lo: BytePos(origin.call.start + 1), hi: BytePos(origin.call.end + 1) };
        let ty = *program.type_arguments_at(application.file, call)?.arguments.first()?;
        let misfit = Misfit {
            code: Code::RouteParameter,
            file: origin.file,
            at: origin.start..origin.end,
            message: String::new(),
        };
        (ty != well_known::NON_PRIMITIVE).then_some(Asked { what: "the path", ty, misfit })
    });
    asked.collect()
}

/// The types of the calls of `ctx.query` in the modules that are not of rt.
fn queries(program: &Program) -> Vec<Asked> {
    let is_ours = |file: usize| program.module(file).is_some_and(|module| module.name == MODULE);
    let Some(class) = program.classes.iter().find(|class| class.name == CLASS && is_ours(class.file)) else {
        return Vec::new();
    };
    let (mut types, mut out) = (program.types.clone(), Vec::new());
    let own = types.object_properties(class.instance).unwrap_or_default();
    let Some(own) = own.into_iter().find(|property| property.access != Access::Public) else { return Vec::new() };
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { program, types: &mut types, file: module.file, own: &own, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    program: &'p Program,
    file: usize,
    types: &'o mut Interner,
    /// A private member of `Ctx`, which no other class has.
    own: &'o Property,
    out: &'o mut Vec<Asked>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr
            && let Callee::Expr(callee) = &call.callee
            && let Expr::Member(member) = &**callee
            && matches!(&member.prop, MemberProp::Ident(name) if &*name.sym == QUERY)
            && self.is_context(&member.obj)
        {
            let given = self.program.type_arguments_at(self.file, call.span);
            let span = call.type_args.as_ref().map_or_else(|| member.prop.span(), |written| written.span);
            let misfit = Misfit::at(Code::RouteParameter, self.file, span);
            let ty = given.and_then(|given| given.arguments.first().copied());
            self.out.extend(ty.map(|ty| Asked { what: "the query", ty, misfit }));
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    fn is_context(&mut self, object: &Expr) -> bool {
        let Some(ty) = self.program.type_of(self.file, object) else { return false };
        let members = self.types.object_properties(ty).unwrap_or_default();
        members.iter().any(|member| member.name == self.own.name && member.access == self.own.access)
    }
}
