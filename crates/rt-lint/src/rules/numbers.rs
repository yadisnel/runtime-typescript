//! `lint::number-for-index` and `lint::money-float`.

use std::collections::HashSet;

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{
    Accessibility, Class, ClassMember, Decl, DefaultDecl, ExportSpecifier, Expr, Function, Lit, ModuleDecl,
    ModuleExportName, ModuleItem, ParamOrTsParamProp, Pat, Stmt, VarDecl,
};

use crate::module::{Module, bare};
use crate::nodes::{Slot, is_number};
use crate::words;

/// The last words of the names of positions and counts.
const POSITIONS: [&str; 3] = ["index", "count", "len"];
/// The last words of the names of amounts of money.
const MONEY: [&str; 5] = ["price", "amount", "total", "importe", "precio"];

/// The parameters of public functions that are a position or a count and a `number`.
pub fn positions(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    let mut public = Public { module, out };
    let listed = listed(module);
    for item in &module.ast.body {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => public.decl(&export.decl, None),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
                DefaultDecl::Fn(function) => public.function(&function.function),
                DefaultDecl::Class(class) => public.class(&class.class),
                DefaultDecl::TsInterfaceDecl(_) => {}
            },
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => public.value(&export.expr),
            ModuleItem::Stmt(Stmt::Decl(decl)) => public.decl(decl, Some(&listed)),
            _ => {}
        }
    }
}

/// The names of `export { name }`.
fn listed<'a>(module: &Module<'a>) -> HashSet<&'a str> {
    let exports = module.ast.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) if export.src.is_none() => Some(&export.specifiers),
        _ => None,
    });
    let names = exports.flatten().filter_map(|specifier| match specifier {
        ExportSpecifier::Named(named) => match &named.orig {
            ModuleExportName::Ident(ident) => Some(&*ident.sym),
            ModuleExportName::Str(_) => None,
        },
        _ => None,
    });
    names.collect()
}

struct Public<'m, 'a, 'o> {
    module: &'m Module<'a>,
    out: &'o mut Vec<Diagnostic>,
}

impl Public<'_, '_, '_> {
    /// A declaration; with `only`, if its name is one of them.
    fn decl(&mut self, decl: &Decl, only: Option<&HashSet<&str>>) {
        let is_public = |name: &str| only.is_none_or(|names| names.contains(name));
        match decl {
            Decl::Fn(function) if is_public(&function.ident.sym) => self.function(&function.function),
            Decl::Class(class) if is_public(&class.ident.sym) => self.class(&class.class),
            Decl::Var(var) => self.var(var, &is_public),
            _ => {}
        }
    }

    fn var(&mut self, var: &VarDecl, is_public: &dyn Fn(&str) -> bool) {
        for declarator in &var.decls {
            if let (Pat::Ident(ident), Some(init)) = (&declarator.name, &declarator.init)
                && is_public(&ident.id.sym)
            {
                self.value(init);
            }
        }
    }

    fn value(&mut self, value: &Expr) {
        match bare(value) {
            Expr::Arrow(arrow) => arrow.params.iter().for_each(|param| self.param(param)),
            Expr::Fn(function) => self.function(&function.function),
            Expr::Class(class) => self.class(&class.class),
            _ => {}
        }
    }

    fn function(&mut self, function: &Function) {
        function.params.iter().for_each(|param| self.param(&param.pat));
    }

    fn class(&mut self, class: &Class) {
        let open = |access: Option<Accessibility>| access.is_none_or(|access| access == Accessibility::Public);
        for member in &class.body {
            match member {
                ClassMember::Method(method) if open(method.accessibility) => self.function(&method.function),
                ClassMember::Constructor(constructor) if open(constructor.accessibility) => {
                    for param in &constructor.params {
                        if let ParamOrTsParamProp::Param(param) = param {
                            self.param(&param.pat);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn param(&mut self, param: &Pat) {
        let pat = if let Pat::Assign(assign) = param { assign.left.as_ref() } else { param };
        let Pat::Ident(ident) = pat else { return };
        let name = &*ident.id.sym;
        let is_position = name == "i" || ends_in(name, &POSITIONS);
        if is_position && ident.type_ann.as_ref().is_some_and(|ann| is_number(&ann.type_ann)) {
            let message = format!("the parameter `{name}` is a position or a count, and its type admits 1.5");
            let label = "`i64` or `i32`";
            self.out.push(self.module.finding(Code::LintNumberForIndex, message, ident.id.span, label));
        }
    }
}

fn ends_in(name: &str, list: &[&str]) -> bool {
    words::of_name(name).last().is_some_and(|last| list.contains(&last.as_str()))
}

/// The amounts of money that are a `number`.
pub fn money(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for slot in module.nodes.slots.iter().filter(|slot| ends_in(slot.name, &MONEY) && is_float(module, slot)) {
        let message = format!("`{}` is an amount of money and a `number`", slot.name);
        out.push(module.finding(Code::LintMoneyFloat, message, slot.span, "it loses cents"));
    }
}

/// Whether the type is written `number`, or there is none and the first value has decimals.
fn is_float(module: &Module<'_>, slot: &Slot<'_>) -> bool {
    match (slot.ty, slot.init) {
        (Some(ty), _) => is_number(ty),
        (None, Some(init)) => {
            matches!(module.held(init), Expr::Lit(Lit::Num(number)) if number.value.fract() != 0.0)
        }
        (None, None) => false,
    }
}
