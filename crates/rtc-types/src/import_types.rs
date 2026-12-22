//! Types reached through a module's name (007 T016, FR-001): `import("./m").Name` with its type arguments, and the
//! generic types a module imports, which keep their type parameters.

use rtc_swc::ast::{TsEntityName, TsImportType, TsType};
use rtc_swc::common::Spanned;

use crate::binder::{Checker, Generic};
use crate::intern::{TypeId, well_known};
use crate::modules::{Export, resolve_specifier};
use crate::walk::{Visit, walk_type};

impl Checker {
    /// `import("./m").Name<…>`: TS2307 for a module that is not in the program, TS1340 without a name, TS2694 for a
    /// name the module does not export as a type.
    pub(crate) fn import_type(&mut self, import: &TsImportType) -> TypeId {
        let args: Vec<&TsType> = import.type_args.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let Some(module) = self.resolve_source(&import.arg) else { return well_known::ERROR };
        let source = import.arg.value.to_string_lossy().into_owned();
        let name = match &import.qualifier {
            Some(TsEntityName::Ident(name)) => name,
            // A member of a namespace or of an enum of the module.
            Some(TsEntityName::TsQualifiedName(_)) => return well_known::ERROR,
            None => {
                let message = format!(
                    "Module '{source}' does not refer to a type, but is used as a type here. Did you mean 'typeof import('{source}')'?"
                );
                self.report_official(1340, import.span, message);
                return well_known::ERROR;
            }
        };
        let resolved: Vec<TypeId> = args.iter().map(|a| self.resolve(a)).collect();
        let Some(ty) = self.exported(module, &name.sym, 0).and_then(|found| found.ty) else {
            let message = format!("Namespace '\"{source}\"' has no exported member '{}'.", name.sym);
            self.report_official(2694, name.span, message);
            return well_known::ERROR;
        };
        match self.exported_generic(module, &name.sym) {
            Some(generic) => {
                let spans: Vec<_> = args.iter().map(Spanned::span).collect();
                self.instantiate_generic(&name.sym, &generic, &resolved, &spans, import.span)
            }
            None => ty,
        }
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

/// The modules the `import("…")` types of a module name, among `names`.
pub(crate) fn imported_by_types(module: &rtc_swc::ast::Module, names: &[String], from: &str) -> Vec<usize> {
    struct Sources(Vec<String>);
    impl<'a> Visit<'a> for Sources {
        fn ts_type(&mut self, ty: &'a TsType) {
            if let TsType::TsImportType(import) = ty {
                self.0.push(import.arg.value.to_string_lossy().into_owned());
            }
            walk_type(self, ty);
        }
    }
    let mut sources = Sources(Vec::new());
    crate::walk::walk_module(&mut sources, module);
    sources.0.iter().filter_map(|s| resolve_specifier(names, from, s)).collect()
}
