//! Grammar errors the official compiler reports while it checks (007 FR-001): empty type parameter and argument
//! lists (TS1098, TS1099), an empty `extends` list (TS1097), a setter's optional parameter (TS1051), a reserved word
//! as an enum's name (TS1359) and the export of a name that is no declaration (TS2661).

use rtc_swc::ast::{Ident, Pat, TsEnumDecl, TsInterfaceDecl, TsTypeParamDecl, TsTypeParamInstantiation};
use rtc_swc::common::{BytePos, Span};

use crate::binder::Checker;

/// The words an enum cannot take as its name.
const RESERVED_ENUM_NAMES: [&str; 5] = ["void", "null", "true", "false", "this"];

impl Checker {
    /// TS1099 for `f<>()`, at its `<`.
    pub(crate) fn check_type_arguments(&mut self, args: Option<&TsTypeParamInstantiation>) {
        if let Some(args) = args.filter(|a| a.params.is_empty()) {
            self.report_official(1099, args.span, "Type argument list cannot be empty.".to_owned());
        }
    }

    /// TS1098 for `class C<> {}`, at its `<`.
    pub(crate) fn check_type_parameters(&mut self, params: Option<&TsTypeParamDecl>) {
        if let Some(params) = params.filter(|p| p.params.is_empty()) {
            self.report_official(1098, params.span, "Type parameter list cannot be empty.".to_owned());
        }
    }

    /// TS1097 for `interface I extends { }`, just after its `extends`.
    pub(crate) fn check_extends_list(&mut self, interface: &TsInterfaceDecl) {
        if !interface.extends.is_empty() {
            return;
        }
        let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
        // The search starts after the type parameters, whose constraints say `extends` too.
        let after = interface.type_params.as_ref().map_or(interface.id.span.hi, |p| p.span.hi);
        let (from, to) =
            (crate::binder::offset(after) as usize, crate::binder::offset(interface.body.span.lo) as usize);
        let Some(found) = text.get(from..to).and_then(|between| between.find("extends")) else { return };
        let end = after.0 + u32::try_from(found + "extends".len()).unwrap_or(0);
        let at = Span { lo: BytePos(end), hi: BytePos(end) };
        self.report_official(1097, at, "'extends' list cannot be empty.".to_owned());
    }

    /// TS1051 for a setter whose parameter is optional.
    pub(crate) fn check_setter_parameter(&mut self, param: &Pat) {
        if let Pat::Ident(binding) = param
            && binding.id.optional
        {
            // At its `?`, just after the name.
            let question = binding.id.span.hi;
            let at = Span { lo: question, hi: question + BytePos(1) };
            let message = "A 'set' accessor cannot have an optional parameter.".to_owned();
            self.report_official(1051, at, message);
        }
    }

    /// TS1359 for an enum named with a reserved word (`enum void {}`).
    pub(crate) fn check_enum_name(&mut self, decl: &TsEnumDecl) {
        let name = &*decl.id.sym;
        if RESERVED_ENUM_NAMES.contains(&name) {
            let message = format!("Identifier expected. '{name}' is a reserved word that cannot be used here.");
            self.report_official(1359, decl.id.span, message);
        }
    }

    /// TS2661 for `export { undefined }`: a name the module does not declare is no export of it.
    pub(crate) fn check_exported_global(&mut self, ident: &Ident) -> bool {
        if &*ident.sym != "undefined" || self.lookup(&ident.sym).is_some() {
            return false;
        }
        let message = "Cannot export 'undefined'. Only local declarations can be exported from a module.".to_owned();
        self.report_official(2661, ident.span, message);
        true
    }
}
