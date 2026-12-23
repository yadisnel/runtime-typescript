//! `text::template-var` (025 FR-006): a template of `Template.compile` of `rt:text` that is known when the program is
//! checked, against the type of the variables that it is rendered with.

use std::ops::Range;

use rt_std_text::template::{Kind, Part, Variable, parts};
use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, MemberExpr, MemberProp};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::{Interner, Type, TypeId, well_known};
use rtc_types::ir::Program;

use crate::text_names::{Field, Misfit, Names, field, is_absent, is_primitive};

const MODULE: &str = "rt:text/";
const CLASS: &str = "Template";
const COMPILE: &str = "compile";
/// The name of the value of the block that a tag is in.
const THIS: &str = "this";
/// The member that lists have, and the types that a list can be seen as.
const ITERATOR: &str = "[Symbol.iterator]";

/// A call of `Template.compile`.
struct Call {
    /// What it is reported as, without its message.
    place: Misfit,
    /// Whether the module has the template written there as it is, between two quotes: each error is then at its tag.
    is_written: bool,
    template: String,
    variables: TypeId,
}

/// The calls whose template is wrong or names a variable that its type does not have, in the order of the program.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let calls = calls(&checked.program);
    let types = &mut checked.program.types;
    let mut out = Vec::new();
    for Call { place, is_written, template, variables } in calls {
        let found = match parts(&template) {
            Err(invalid) => vec![(invalid.message, invalid.at)],
            Ok(parts) => {
                let mut reader = Reader { types, scopes: vec![Some(variables)], found: Vec::new() };
                reader.read(&parts);
                reader.found
            }
        };
        let byte = |at: usize| place.at.start + 1 + u32::try_from(at).unwrap_or(0);
        out.extend(found.into_iter().map(|(message, inside)| {
            let at = if is_written { byte(inside.start)..byte(inside.end) } else { place.at.clone() };
            Misfit { at, message, ..place.clone() }
        }));
    }
    out
}

/// Reads the parts of a template with the types of the values that they name.
struct Reader<'t> {
    types: &'t mut Interner,
    /// The value of the template and those of the blocks around a part; none for one whose type does not say it.
    scopes: Vec<Option<TypeId>>,
    /// The errors, each with the bytes of the template that it is about.
    found: Vec<(String, Range<usize>)>,
}

impl Reader<'_> {
    fn read(&mut self, parts: &[Part]) {
        for part in parts {
            match part {
                Part::Value(variable) => {
                    self.value(variable);
                }
                Part::Block { kind: Kind::If, variable, parts, otherwise } => {
                    self.value(variable);
                    self.read(parts);
                    self.read(otherwise);
                }
                Part::Block { kind: Kind::Each, variable, parts, otherwise } => {
                    let list = self.value(variable);
                    let element = list.and_then(|list| self.element(list, variable));
                    self.scopes.push(element);
                    self.read(parts);
                    self.scopes.pop();
                    self.read(otherwise);
                }
            }
        }
    }

    /// The type of `variable`; none when it is not known, and also when there is no such variable, which is
    /// reported.
    fn value(&mut self, variable: &Variable) -> Option<TypeId> {
        let (first, rest) = variable.names.split_first()?;
        let mut value = if first == THIS { self.scopes.last().copied()?? } else { self.named(first, variable)? };
        for (index, name) in rest.iter().enumerate() {
            match field(self.types, Some(value), name) {
                Field::Of(ty) => value = ty,
                Field::Unknown => return None,
                Field::Missing => {
                    let (owner, shown) = (variable.names[..=index].join("."), self.types.display(value));
                    let message = format!("`{owner}` has no field `{name}`: its type is `{shown}`");
                    self.found.push((message, variable.at.clone()));
                    return None;
                }
            }
        }
        Some(value)
    }

    /// The type of `name`, the first name of `variable`, in the nearest block that has it.
    fn named(&mut self, name: &str, variable: &Variable) -> Option<TypeId> {
        for scope in self.scopes.clone().into_iter().rev() {
            match field(self.types, Some(scope?), name) {
                Field::Of(ty) => return Some(ty),
                Field::Unknown => return None,
                Field::Missing => {}
            }
        }
        self.found.push((format!("the variables of the template have no `{name}`"), variable.at.clone()));
        None
    }

    /// The type of the elements of `list`, the type of `variable`.
    fn element(&mut self, list: TypeId, variable: &Variable) -> Option<TypeId> {
        let mut elements = Vec::new();
        let expanded = self.types.expand(list);
        for member in self.types.members(expanded) {
            let member = self.types.expand(member);
            match self.types.get(member).clone() {
                _ if is_absent(member) => {}
                Type::Array { element, .. } => elements.push(element),
                Type::Tuple { elements: all, .. } => elements.extend(all),
                Type::Object { properties, .. } if properties.iter().any(|p| p.name == ITERATOR) => return None,
                Type::Object { .. } => return self.not_a_list(list, variable),
                _ if is_primitive(self.types, member) => return self.not_a_list(list, variable),
                _ => return None,
            }
        }
        Some(self.types.union(&elements)).filter(|element| *element != well_known::NEVER)
    }

    fn not_a_list(&mut self, ty: TypeId, variable: &Variable) -> Option<TypeId> {
        let (name, shown) = (variable.names.join("."), self.types.display(ty));
        self.found.push((format!("`{name}` is not an array: its type is `{shown}`"), variable.at.clone()));
        None
    }
}

/// The calls of the modules of the program with a template that is known.
fn calls(program: &Program) -> Vec<Call> {
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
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
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = &**callee else { return None };
        let class = &program.symbols[self.names.named(obj)?];
        let is_it = *name.sym == *COMPILE
            && class.name == CLASS
            && program.module(class.file).is_some_and(|module| module.name.starts_with(MODULE));
        let template = call.args.first().filter(|arg| is_it && arg.spread.is_none())?;
        let written = known_text(program, file, &template.expr)?;
        let span = template.expr.span();
        let is_literal = matches!(&*template.expr, Expr::Lit(_) | Expr::Tpl(_));
        Some(Call {
            // An escape takes more bytes than its character, and then the places are not the same.
            is_written: is_literal && (span.hi.0 - span.lo.0) as usize == written.len() + 2,
            place: Misfit::at(Code::TextTemplateVar, file, span),
            template: written,
            variables: *program.type_arguments_at(file, call.span)?.arguments.first()?,
        })
    }
}
