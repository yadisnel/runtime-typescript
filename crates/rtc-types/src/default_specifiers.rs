//! Export lists that give a module its default (`export { a as default }`) beside another default (007 FR-001): TS2323 at
//! the declaration and the first of them, and TS2528 at each default when there are more.

use rtc_swc::ast::{ExportNamedSpecifier, ExportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::modules::{DefaultExport, DefaultKind};

/// A name of an export list that is the default.
struct DefaultSpecifier {
    /// The whole of it, `a as default`.
    whole: Span,
    /// The word `default`.
    name: Span,
    /// Whether it exports a name of the module.
    is_local: bool,
}

impl Checker {
    /// Reports the defaults of a module some of which are in an export list; whether there are any.
    pub(crate) fn check_default_specifiers(&mut self, module: &Module, defaults: &[DefaultExport]) -> bool {
        let specifiers: Vec<DefaultSpecifier> = module.body.iter().flat_map(specifiers_of).collect();
        let Some(first) = specifiers.first() else { return false };
        let values: Vec<&DefaultExport> = defaults
            .iter()
            .filter(|default| !matches!(default.kind, DefaultKind::Interface | DefaultKind::Overload))
            .collect();
        if values.len() + specifiers.len() < 2 {
            return false;
        }
        // A class or a function is declared before the list is read, wherever it is.
        let comes_first = |default: &&&DefaultExport| {
            matches!(default.kind, DefaultKind::Class | DefaultKind::Function)
                || default.kind == DefaultKind::Expression && default.whole.lo < first.whole.lo
        };
        let declared = values.iter().find(comes_first).map(|default| default.span);
        if let Some(declared) = declared {
            for at in [declared, first.whole] {
                let message = "Cannot redeclare exported variable 'default'.".to_owned();
                self.report_numbered(codes::DUPLICATE, 2323, at, message);
            }
            if first.is_local {
                let message = "Export declaration conflicts with exported declaration of 'default'.".to_owned();
                self.report_official(2484, first.whole, message);
            }
        }
        if declared.is_none() || values.len() + specifiers.len() > 2 {
            let places = values.iter().map(|default| default.span).chain(specifiers.iter().map(|s| s.name));
            for at in places.collect::<Vec<Span>>() {
                let message = "A module cannot have multiple default exports.".to_owned();
                self.report_numbered(codes::DUPLICATE, 2528, at, message);
            }
        }
        true
    }
}

fn specifiers_of(item: &ModuleItem) -> Vec<DefaultSpecifier> {
    let ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(list)) = item else { return Vec::new() };
    let named = list.specifiers.iter().filter_map(|specifier| match specifier {
        ExportSpecifier::Named(named) if !list.type_only && !named.is_type_only => Some(named),
        _ => None,
    });
    named
        .filter_map(|named| default_name(named).map(|name| (named.span, name)))
        .map(|(whole, name)| DefaultSpecifier { whole, name, is_local: list.src.is_none() })
        .collect()
}

/// Where `specifier` says `default`, when that is the name it exports.
fn default_name(specifier: &ExportNamedSpecifier) -> Option<Span> {
    let exported = specifier.exported.as_ref().unwrap_or(&specifier.orig);
    let is_default = match exported {
        ModuleExportName::Ident(name) => &*name.sym == "default",
        ModuleExportName::Str(name) => name.value.to_string_lossy() == "default",
    };
    is_default.then(|| exported.span())
}
