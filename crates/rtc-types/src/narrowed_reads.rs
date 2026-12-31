//! The reads of a name or of a property that a condition or an assignment before them left with fewer types than its
//! declaration gives. TypeScript keeps the narrower type through the calls and the waits in between, which
//! may give the place a value of another one, so the analysis needs both types.

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, Expr, MemberProp, ObjectLit, Prop, PropOrSpread, SimpleAssignTarget,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Property, TypeId, well_known};
use crate::ir::Narrowed;
use crate::untyped_reads::Taker;

impl Checker {
    /// The type of the read at `span` of a place declared with the type `declared`: `narrowed` where something left it
    /// one. The last check of a read counts.
    pub(crate) fn read_as_narrowed(&mut self, span: Span, declared: TypeId, narrowed: Option<TypeId>) -> TypeId {
        let read = narrowed.filter(|narrowed| *narrowed != declared).map(|narrowed| Narrowed {
            declared: self.opened(declared),
            narrowed: self.opened(narrowed),
            passes: false,
        });
        self.ir.narrowed_read(self.file, span, read);
        narrowed.unwrap_or(declared)
    }

    /// Gives `expr`, a value that goes to a `target`, the type that its place is declared with, when the target takes
    /// it: the value goes there as it is, also when it is no longer of the narrower type. A variable that nothing assigns
    /// again is always of the narrower one, but for one that got such a value.
    /// Says whether it does, or may do: what an inner function assigns to a variable without a type is known later.
    pub(crate) fn pass_declared(&mut self, expr: &Expr, target: TypeId) -> bool {
        if self.note_taker(expr, Taker::Place(target)) {
            return true;
        }
        let bare = crate::flow::unparenthesized(expr);
        let may_change = match bare {
            Expr::Ident(name) => !self.is_steady(&name.sym) || self.ir.given_as_is.contains(&*name.sym),
            Expr::Member(_) | Expr::SuperProp(_) => true,
            _ => false,
        };
        may_change && self.take_as_is(expr, target)
    }

    /// Gives `expr` the type that its place is declared with, when `target` takes it. Says whether it does.
    pub(crate) fn take_as_is(&mut self, expr: &Expr, target: TypeId) -> bool {
        let bare = crate::flow::unparenthesized(expr);
        let Some(read) = self.ir.narrowed_at(self.file, bare.span()) else { return false };
        if read.declared == well_known::ERROR || !self.assignable(read.declared, target) {
            return false;
        }
        self.ir.narrowed_read(self.file, bare.span(), Some(Narrowed { passes: true, ..read }));
        for value in [bare, expr] {
            self.ir.expression(self.file, value, read.declared);
            self.record_any(value, read.declared, target);
        }
        self.record_function_value(bare, read.declared, target);
        true
    }

    /// The same for the value of `assign`, whose target is a variable or a property with the type `target`.
    pub(crate) fn pass_assigned(&mut self, assign: &AssignExpr, target: TypeId) {
        let AssignTarget::Simple(place) = &assign.left else { return };
        let name = match place {
            SimpleAssignTarget::Ident(binding) => binding.id.sym.to_string(),
            SimpleAssignTarget::Member(member) => match &member.prop {
                MemberProp::Ident(name) => name.sym.to_string(),
                MemberProp::PrivateName(name) => format!("#{}", name.name),
                MemberProp::Computed(_) => return,
            },
            _ => return,
        };
        // A variable without a type holds what the value is read as, so the read is checked here.
        if target == well_known::ERROR {
            return;
        }
        if self.pass_declared(&assign.right, target) {
            self.ir.given_as_is.insert(name);
        }
    }

    /// The same for `part`, a part of a template, which takes any value. One that may be an object is converted by its
    /// narrower type.
    pub(crate) fn pass_declared_text(&mut self, part: &Expr) {
        if self.note_taker(part, Taker::Template) {
            return;
        }
        let read = self.ir.narrowed_at(self.file, crate::flow::unparenthesized(part).span());
        if read.is_some_and(|read| self.is_primitive(read.declared)) {
            self.pass_declared(part, well_known::UNKNOWN);
        }
    }

    /// The same for the values of `object`, a literal that is an object with `properties`.
    pub(crate) fn pass_declared_parts(&mut self, object: &ObjectLit, properties: &[Property]) {
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Prop::KeyValue(pair) = &**prop else { continue };
            let Some(name) = crate::classes::prop_name(&pair.key) else { continue };
            if let Some(property) = properties.iter().find(|property| property.name == name) {
                self.pass_declared(&pair.value, property.ty);
            }
        }
    }

    /// Records what `target op= value` reads from its target, which an assignment before it may have narrowed.
    pub(crate) fn note_narrowed_target(&mut self, assign: &AssignExpr) {
        if assign.op == AssignOp::Assign {
            return;
        }
        let Some(symbol) = self.target_symbol(&assign.left) else { return };
        let (declared, narrowed) = (self.symbols[symbol].ty, self.narrowed(symbol));
        self.read_as_narrowed(assign.left.span(), declared, narrowed);
    }
}
