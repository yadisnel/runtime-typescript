//! The types and the parameters of the members of a decorated class, as text.

use rtc_swc::ast::{Class, Function, Pat};
use rtc_swc::common::{Span, Spanned};

use super::class::Rewriter;
use super::member::{Member, MemberKey};
use crate::intern::{Type, TypeId};

/// A parameter of a function that calls another with the same ones.
pub(super) struct Passed {
    pub declared: String,
    pub given: String,
}

impl Rewriter<'_, '_> {
    /// The text of the type that a setter takes.
    pub(super) fn setter_type(&mut self, function: &Function) -> String {
        function.params.first().map(|param| self.type_text(&param.pat)).unwrap_or_default()
    }

    /// The parameters of `function` for one that passes them on.
    pub(super) fn passed(&mut self, function: &Function) -> Vec<Passed> {
        let is_required = |pat: &Pat| match pat {
            Pat::Ident(name) => !name.id.optional,
            Pat::Array(array) => !array.optional,
            Pat::Object(object) => !object.optional,
            Pat::Rest(_) | Pat::Assign(_) => false,
            _ => true,
        };
        let last = function.params.iter().rposition(|param| is_required(&param.pat));
        let mut out = Vec::new();
        for (index, param) in function.params.iter().enumerate() {
            let ty = self.type_text(&param.pat);
            let name = match &param.pat {
                Pat::Ident(name) => name.id.sym.to_string(),
                _ => format!("$a{index}"),
            };
            out.push(match &param.pat {
                Pat::Rest(_) => Passed { declared: format!("...{name}: {ty}"), given: format!("...{name}") },
                pat if is_required(pat) => Passed { declared: format!("{name}: {ty}"), given: name },
                _ if last.is_some_and(|last| index < last) => {
                    Passed { declared: format!("{name}: ({ty}) | undefined"), given: name }
                }
                _ => Passed { declared: format!("{name}?: {ty}"), given: name },
            });
        }
        out
    }

    /// The type of what `pat` takes, as the program writes it or else as the checker shows it.
    pub(super) fn type_text(&mut self, pat: &Pat) -> String {
        let written = match pat {
            Pat::Ident(name) => name.type_ann.as_ref(),
            Pat::Array(array) => array.type_ann.as_ref(),
            Pat::Object(object) => object.type_ann.as_ref(),
            Pat::Rest(rest) => rest.type_ann.as_ref(),
            Pat::Assign(assign) => return self.type_text(&assign.left),
            _ => None,
        };
        if let Some(written) = written {
            return self.text_of(written.type_ann.span()).to_owned();
        }
        let Pat::Ident(name) = pat else { return "unknown".to_owned() };
        let symbol = self.program.symbols.iter().find(|s| s.file == self.file && s.decl == name.id.span);
        symbol.map_or_else(|| "unknown".to_owned(), |symbol| self.program.types.display(symbol.ty))
    }

    /// The type of a field or an accessor of `class`.
    pub(super) fn field_type(&mut self, member: &Member<'_>, class: &Class) -> String {
        if let Some(written) = member.annotation {
            return self.text_of(written.type_ann.span()).to_owned();
        }
        let name = match member.key {
            MemberKey::Private(name) => format!("#{name}"),
            MemberKey::Public(key) => crate::classes::prop_name(key).unwrap_or_default(),
        };
        let within = |decl: Span| class.span.lo <= decl.lo && decl.hi <= class.span.hi;
        let found = self.program.classes.iter().find(|one| one.file == self.file && within(one.decl));
        let Some((instance, statics)) = found.map(|one| (one.instance, one.statics.clone())) else {
            return "unknown".to_owned();
        };
        let ty = if member.is_static {
            statics.iter().find(|one| one.name == name).map(|one| one.ty)
        } else {
            self.member_of(instance, &name)
        };
        ty.map_or_else(|| "unknown".to_owned(), |ty| self.program.types.display(ty))
    }

    pub(super) fn member_of(&mut self, instance: TypeId, name: &str) -> Option<TypeId> {
        let opened = self.program.types.expand(instance);
        let Type::Object { properties, .. } = self.program.types.get(opened) else { return None };
        properties.iter().find(|one| one.name == name).map(|one| one.ty)
    }
}
