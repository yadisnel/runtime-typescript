//! Types reached through a module's name (007 T016, FR-001): `import("./m").Name` with its type arguments, and the
//! generic types a module imports, which keep their type parameters.

use rtc_swc::ast::{Ident, TsEntityName, TsImportType, TsType};
use rtc_swc::common::Spanned;

use crate::binder::{Checker, Generic};
use crate::intern::{Type, TypeId, well_known};
use crate::links::Links;
use crate::modules::Export;

impl Checker {
    /// `typeof import("./m")`, the object of the module, or the type of a value in it.
    pub(crate) fn import_value(&mut self, import: &TsImportType) -> TypeId {
        let Some(module) = self.resolve_source(&import.arg) else { return well_known::ERROR };
        let object = self.namespace_type(module);
        import.qualifier.as_ref().map_or(object, |path| self.value_at(object, path))
    }

    /// The type of the value a path names in `object`.
    fn value_at(&mut self, object: TypeId, path: &TsEntityName) -> TypeId {
        let (object, name) = match path {
            TsEntityName::Ident(name) => (object, &*name.sym),
            TsEntityName::TsQualifiedName(path) => (self.value_at(object, &path.left), &*path.right.sym),
        };
        self.property(object, name).unwrap_or(well_known::ERROR)
    }

    /// `import("./m").Name<…>`: TS2307 for a module that is not in the program, TS1340 without a name, TS2694 for a
    /// name the module does not export as a type. The names before the last one go through modules exported as
    /// objects, and may end in a namespace or an enum.
    pub(crate) fn import_type(&mut self, import: &TsImportType) -> TypeId {
        let Some(mut module) = self.resolve_source(&import.arg) else { return well_known::ERROR };
        let source = import.arg.value.to_string_lossy();
        let Some(qualifier) = &import.qualifier else {
            let message = format!(
                "Module '{source}' does not refer to a type, but is used as a type here. Did you mean 'typeof import('{source}')'?"
            );
            self.report_official(1340, import.span, message);
            return well_known::ERROR;
        };
        let names = names_of(qualifier);
        let Some((name, mut owners)) = names.split_last() else { return well_known::ERROR };
        while let Some((first, rest)) = owners.split_first()
            && let Some(inner) = self.module_object(module, &first.sym)
        {
            (module, owners) = (inner, rest);
        }
        let found = match owners {
            [] => self.exported(module, &name.sym, 0).and_then(|found| found.ty),
            [owner] => self.member_type(module, &owner.sym, &name.sym),
            _ => None,
        };
        let Some(ty) = found else {
            let owner = names[..names.len() - 1].last().map_or(format!("\"{source}\""), |owner| owner.sym.to_string());
            let message = format!("Namespace '{owner}' has no exported member '{}'.", name.sym);
            self.report_official(2694, name.span, message);
            return well_known::ERROR;
        };
        let args: Vec<&TsType> = import.type_args.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let resolved: Vec<TypeId> = args.iter().map(|a| self.resolve(a)).collect();
        match self.exported_generic(module, &name.sym).filter(|_| owners.is_empty()) {
            Some(generic) => {
                let spans: Vec<_> = args.iter().map(Spanned::span).collect();
                self.instantiate_generic(&name.sym, &generic, &resolved, &spans, import.span)
            }
            None => ty,
        }
    }

    /// The module that `module` exports as the object `name` (`export * as name from`).
    fn module_object(&self, module: usize, name: &str) -> Option<usize> {
        let value = self.exported(module, name, 0)?.value?;
        self.declared.namespace_exports.get(&value).copied()
    }

    /// The type `name` of a namespace or an enum that `module` exports as `owner`.
    fn member_type(&self, module: usize, owner: &str, name: &str) -> Option<TypeId> {
        if let Some(index) = self.modules[module].namespaces.get(owner) {
            return self.namespaces[*index].get(name).and_then(|named| named.ty);
        }
        let members = self.types.members(self.exported(module, owner, 0)?.ty?);
        members.into_iter().find(|m| matches!(self.types.get(*m), Type::EnumMember { name: own, .. } if own == name))
    }

    /// The type parameters of the generic type `module` exports as `name`, following its re-exports.
    pub(crate) fn exported_generic(&self, module: usize, name: &str) -> Option<Generic> {
        let (mut module, mut name) = (module, name.to_owned());
        for _ in 0..=self.modules.len() {
            match self.modules[module].exports.get(&name) {
                Some(Export::From { module: next, name: next_name, .. }) => {
                    (module, name) = (*next, next_name.clone());
                }
                Some(Export::Local { .. }) => {
                    let local = self.modules[module].local_names.get(&name).unwrap_or(&name);
                    return if module == self.file {
                        self.lookup_named_generic(local)
                    } else {
                        self.modules[module].scope.as_ref()?.generic(local)
                    };
                }
                None => {
                    let stars = self.modules[module].star.iter().chain(&self.modules[module].type_star);
                    module = *stars.into_iter().find(|m| self.exported(**m, &name, 0).is_some())?;
                }
            }
        }
        None
    }
}

/// The names of a path, from the first.
fn names_of(path: &TsEntityName) -> Vec<Ident> {
    match path {
        TsEntityName::Ident(name) => vec![Ident::clone(name)],
        TsEntityName::TsQualifiedName(path) => {
            let last = Ident { span: path.right.span, sym: path.right.sym.clone(), ..Ident::default() };
            names_of(&path.left).into_iter().chain([last]).collect()
        }
    }
}

/// The modules the `import("…")` types of the module `from` lead to.
pub(crate) fn imported_by_types(module: &rtc_swc::ast::Module, links: &Links, from: usize) -> Vec<usize> {
    let written = rtc_syntax::imports::import_types(module).into_iter();
    written.filter_map(|import| links.target(from, &import.arg.value.to_string_lossy())).collect()
}
