//! The type of a variable read before the checker reaches its declaration: by a function written above it, by a
//! `typeof` in a type, or by a module of an import cycle. The declaration is checked then for its type alone; its
//! errors are reported when the checker reaches it.

use std::mem::take;
use std::sync::Arc;

use rtc_swc::ast::VarDecl;
use rtc_swc::common::Span;

use crate::Diagnostic;
use crate::binder::{Checker, ThisContext};
use crate::intern::TypeId;

/// A declared variable that the checker has not reached.
#[derive(Clone, Debug)]
pub(crate) struct LateVariable {
    /// The declaration, with this variable's declarator alone.
    declaration: Arc<VarDecl>,
    /// The module that holds it.
    module: usize,
}

impl Checker {
    /// Keeps the declaration of the variable `index`, to know its type if it is read first.
    pub(crate) fn record_late(&mut self, index: usize, declaration: &Arc<VarDecl>) {
        let late = LateVariable { declaration: Arc::clone(declaration), module: self.file };
        self.declared.late.insert(index, late);
    }

    /// Gives the variable `index` its type if its declaration has not been reached.
    pub(crate) fn type_late(&mut self, index: usize) {
        self.type_late_function(index);
        self.type_late_properties(index);
        // The value of one being declared cannot give it its type.
        if self.symbols[index].reached || self.declared.initializing.contains(&index) {
            self.declared.late.remove(&index);
            return;
        }
        // Taken out, so a variable whose value reads itself ends there.
        let Some(late) = self.declared.late.remove(&index) else { return };
        let declarator = &late.declaration.decls[0];
        let init = declarator.init.as_deref();
        let is_untyped = matches!(&declarator.name, rtc_swc::ast::Pat::Ident(name) if name.type_ann.is_none());
        let is_followed = init.is_none()
            || (late.declaration.kind == rtc_swc::ast::VarDeclKind::Let
                && crate::flow::gives_no_type(init)
                && !self.declared.exported_names.contains(&(late.module, self.symbols[index].decl.lo)));
        if is_untyped && is_followed {
            self.record_late_auto(index, init.is_some());
        } else {
            self.check_late(index, late.module, &late.declaration);
        }
    }

    /// A `let x;` that a function above it reads, or one that begins as `null` or `undefined`: its assignments cannot be
    /// followed (TS7034).
    fn record_late_auto(&mut self, index: usize, begins: bool) {
        let name = &self.symbols[index].name;
        let assigned = self.declared.auto_lets.assigned_names.iter().flatten().any(|assigned| assigned == name);
        self.declared.auto_lets.typed.insert(index, begins || assigned);
        if !begins {
            self.hold(index, crate::intern::well_known::UNDEFINED);
        }
    }

    /// Checks a declaration in the scopes that enclose it, keeping only the types it gives.
    pub(crate) fn check_late(&mut self, index: usize, module: usize, declaration: &VarDecl) {
        let mut names = Vec::new();
        crate::patterns::pattern_names(&declaration.decls[0].name, &mut names);
        let depth = self.symbols[index].depth;
        self.out_of_turn(module, depth, |checker| {
            let declared: Vec<usize> = names.iter().filter_map(|(name, _)| checker.lookup_local(name)).collect();
            checker.check_var(declaration);
            for symbol in declared {
                checker.symbols[symbol].reached = false;
            }
        });
    }

    /// Runs `check` among the first `depth` scopes of `module`, away from what the point being checked is inside of:
    /// only the types it finds are kept.
    pub(crate) fn out_of_turn(&mut self, module: usize, depth: usize, check: impl FnOnce(&mut Self)) {
        if module != self.file {
            self.in_module(module, |checker| checker.out_of_turn(module, depth, check));
            return;
        }
        let depth = depth.min(self.scopes.len());
        let inner_scopes = self.scopes.split_off(depth);
        let outside = self.returns.iter().position(|function| function.scope > depth).unwrap_or(self.returns.len());
        let inner_functions = self.returns.split_off(outside);
        // The conditions inside those functions say nothing of the declaration.
        let frames = inner_functions.first().map_or(self.narrowing.len(), |function| function.frames);
        let inner_frames = self.narrowing.split_off(frames.min(self.narrowing.len()));
        let around = self.leave_surroundings(depth == 1);
        let marks = self.declared.late_marks.replace(Vec::new());
        let outer_depth = std::mem::replace(&mut self.declared.late_depth, depth);
        let recorded = self.ir.begin_out_of_turn();
        let first_symbol = self.symbols.len();

        check(self);

        self.declared.recursive_returns.explained = !self.diagnostics.is_empty();
        self.ir.end_out_of_turn(recorded);
        self.declared.late_symbols.push(first_symbol..self.symbols.len());
        self.declared.late_depth = outer_depth;
        // What the body named last is no callee of the point being checked.
        self.declared.late_returns.named = None;
        for symbol in std::mem::replace(&mut self.declared.late_marks, marks).into_iter().flatten() {
            self.symbols[symbol].assigned = false;
        }
        self.return_surroundings(around);
        self.narrowing.extend(inner_frames);
        self.returns.extend(inner_functions);
        self.scopes.extend(inner_scopes);
    }

    /// Sets aside what the point being checked is inside of; at the top level of a module, its classes too.
    fn leave_surroundings(&mut self, top: bool) -> Surroundings {
        let classes = top.then(|| {
            (
                take(&mut self.this_types),
                take(&mut self.declared.this_symbols),
                take(&mut self.class_stack),
                take(&mut self.constructors),
            )
        });
        Surroundings {
            classes,
            diagnostics: take(&mut self.diagnostics),
            exits: take(&mut self.exits),
            uninitialized_fields: take(&mut self.uninitialized_fields),
            super_pending: take(&mut self.super_pending),
            call_expected: self.call_expected.take(),
            call_type_args: take(&mut self.call_type_args),
            call_type_args_span: self.call_type_args_span.take(),
            call_type_arg_spans: take(&mut self.call_type_arg_spans),
        }
    }

    fn return_surroundings(&mut self, around: Surroundings) {
        if let Some((this_types, this_symbols, class_stack, constructors)) = around.classes {
            self.this_types = this_types;
            self.declared.this_symbols = this_symbols;
            self.class_stack = class_stack;
            self.constructors = constructors;
        }
        self.diagnostics = around.diagnostics;
        self.exits = around.exits;
        self.uninitialized_fields = around.uninitialized_fields;
        self.super_pending = around.super_pending;
        self.call_expected = around.call_expected;
        self.call_type_args = around.call_type_args;
        self.call_type_args_span = around.call_type_args_span;
        self.call_type_arg_spans = around.call_type_arg_spans;
    }
}

/// `this`, the symbols that narrow it, the classes and the constructors around a point.
type Classes = (Vec<ThisContext>, Vec<Option<usize>>, Vec<u32>, Vec<u32>);

/// What the point being checked is inside of, set aside while a declaration elsewhere is checked.
struct Surroundings {
    classes: Option<Classes>,
    diagnostics: Vec<Diagnostic>,
    exits: crate::control_flow::Exits,
    uninitialized_fields: Vec<String>,
    super_pending: bool,
    call_expected: Option<TypeId>,
    call_type_args: Vec<TypeId>,
    call_type_args_span: Option<Span>,
    call_type_arg_spans: Vec<Span>,
}
