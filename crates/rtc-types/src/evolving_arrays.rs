//! Arrays that begin empty and without a type: `const r = []` holds what `r.push(v)`, `r.unshift(v)` and
//! `r[i] = v` put in it before a read. A read that comes before any of them, or from a nested function where that
//! cannot be followed, is TS7005 at the read and TS7034 once at the declaration. A function that is a value and is made
//! after the last assignment of a `let` follows it from what it held there.

use rtc_swc::ast::{AssignTarget, Expr, ExprOrSpread, Ident, MemberExpr, MemberProp, OptChainBase, SimpleAssignTarget};
use rtc_swc::common::{BytePos, Span};

use crate::binder::{BodyRuns, Checker, ReturnContext, SymbolKind};
use crate::codes;
use crate::intern::{Type, TypeId, well_known};

/// What an array that began empty and without a type has held.
#[derive(Clone, Debug, Default)]
pub struct Followed {
    /// The elements put in it so far.
    now: Vec<TypeId>,
    /// The elements put in all the arrays that the variable has had.
    ever: Vec<TypeId>,
    /// The other arrays that the variable was assigned.
    assigned: Vec<TypeId>,
    /// The types of the elements that its reads saw.
    seen: Vec<TypeId>,
    /// The reads where its elements were not known yet, each with its file.
    open_reads: Vec<(usize, Ident)>,
    /// The `[]` that the variable was given, each with its file.
    empties: Vec<(usize, Expr)>,
}

/// The methods that add elements to an array.
const GROWING_METHODS: [&str; 2] = ["push", "unshift"];

/// How many additions to one array the official compiler follows back from a read.
const MAX_ADDITIONS: usize = 2000;

impl Checker {
    /// The type of an array whose elements are not known yet.
    fn open_array(&mut self) -> TypeId {
        self.types.intern(Type::Array { element: well_known::ERROR, readonly: false })
    }

    /// Whether `name = init`, without an annotation, declares an array that begins empty; one a module exports there
    /// has the type of its literal.
    pub(crate) fn begins_empty(&self, name: &Ident, init: Option<&Expr>) -> bool {
        let empty =
            matches!(init.map(crate::flow::unparenthesized), Some(Expr::Array(array)) if array.elems.is_empty());
        empty && !self.declared.exported_names.contains(&(self.file, name.span.lo))
    }

    /// Follows the elements of symbol `index`, which begins as the `[]` of `init`, from here on; its declared type.
    pub(crate) fn follow_elements(&mut self, index: usize, init: Option<&Expr>) -> TypeId {
        self.declared.evolving.insert(index, Followed::default());
        self.note_empty(index, init);
        self.open_array()
    }

    /// Notes that symbol `index` is given `value`, when that is a `[]`.
    fn note_empty(&mut self, index: usize, value: Option<&Expr>) {
        let value = value.map(crate::flow::unparenthesized);
        let empty = value.filter(|value| matches!(value, Expr::Array(array) if array.elems.is_empty()));
        if let (Some(followed), Some(empty)) = (self.declared.evolving.get_mut(&index), empty) {
            followed.empties.push((self.file, empty.clone()));
        }
    }

    /// Marks the array `member` reads as one it grows or measures (`r.push`, `r.length`, `r[i] =`): that read needs
    /// no known elements.
    pub(crate) fn mark_growing(&mut self, member: &MemberExpr, assigned: bool) {
        let grows = match &member.prop {
            MemberProp::Ident(name) => &*name.sym == "length" || !assigned && GROWING_METHODS.contains(&&*name.sym),
            MemberProp::Computed(_) => assigned,
            MemberProp::PrivateName(_) => false,
        };
        if let (true, Expr::Ident(name)) = (grows, crate::flow::unparenthesized(&member.obj)) {
            self.declared.growing_read = Some(name.span.lo);
        }
    }

    /// Whether the elements of symbol `index` are followed here: in the function that declares it, in one that runs where
    /// it is written, and for a `let` in a function that is a value and is made after its last assignment.
    fn is_followed_here(&self, index: usize) -> bool {
        let symbol = &self.symbols[index];
        let runs_later = |function: &ReturnContext| function.scope > symbol.depth && function.runs != BodyRuns::Here;
        let captured = self.returns.iter().any(runs_later);
        !captured || symbol.kind == SymbolKind::Let && self.reaches_here(index)
    }

    /// The elements that each followed array holds here.
    pub(crate) fn elements_here(&self) -> Vec<(usize, Vec<TypeId>)> {
        self.declared.evolving.iter().map(|(index, followed)| (*index, followed.now.clone())).collect()
    }

    /// Goes back to the elements that [`Self::elements_here`] gave, at the end of a function that runs later.
    pub(crate) fn restore_elements(&mut self, held: Vec<(usize, Vec<TypeId>)>) {
        for (index, elements) in held {
            if let Some(followed) = self.declared.evolving.get_mut(&index) {
                followed.now = elements;
            }
        }
    }

    /// The type a read of symbol `index` sees when its elements are followed; `late` when it is in code checked out of
    /// its turn.
    pub(crate) fn evolving_read(&mut self, index: usize, ident: &Ident, late: bool) -> Option<TypeId> {
        let elements = self.declared.evolving.get(&index)?.now.clone();
        let grows = self.declared.growing_read.take_if(|at: &mut BytePos| *at == ident.span.lo).is_some();
        let deferred = late || !self.is_followed_here(index);
        let open = self.open_array();
        // Assigned another array, it has that one's type.
        if let Some(ty) = self.narrowed(index).filter(|ty| *ty != open && !deferred) {
            return Some(ty);
        }
        // On a later turn of a loop it may hold what the rest of the body adds.
        let later = || self.declared.growing_in_loops.iter().any(|grown| grown.contains(&index));
        if grows || (elements.is_empty() && !deferred && later()) {
            let file = self.file;
            if let Some(followed) = self.declared.evolving.get_mut(&index) {
                followed.open_reads.push((file, ident.clone()));
            }
            return Some(open);
        }
        if deferred || elements.is_empty() {
            self.report_unfollowed(index, ident, "any[]");
            return Some(open);
        }
        let element = self.types.union(&elements);
        if let Some(followed) =
            self.declared.evolving.get_mut(&index).filter(|followed| !followed.seen.contains(&element))
        {
            followed.seen.push(element);
        }
        Some(self.types.intern(Type::Array { element, readonly: false }))
    }

    /// Notes that the `let` of symbol `index`, which has no type, is given a value of type `ty`. One without a type has
    /// an error where it is made.
    pub(crate) fn hold(&mut self, index: usize, ty: TypeId) {
        let held = self.declared.auto_lets.held.entry(index).or_default();
        if ty != well_known::ERROR && !held.contains(&ty) {
            held.push(ty);
        }
    }

    /// What the `let` of symbol `index`, which has no type, was given in the code checked so far, if anything.
    pub(crate) fn held_so_far(&mut self, index: usize) -> Option<TypeId> {
        let held = self.declared.auto_lets.held.get(&index)?.clone();
        (!held.is_empty()).then(|| self.types.union(&held))
    }

    /// What each `let` without a type may hold.
    pub(crate) fn held_types(&mut self) -> std::collections::BTreeMap<usize, TypeId> {
        let held = std::mem::take(&mut self.declared.auto_lets.held);
        let given = held.into_iter().filter(|(_, types)| !types.is_empty());
        given.map(|(index, types)| (index, self.types.union(&types))).collect()
    }

    /// The symbol that `symbol` is in the module that declares it: a module may export what it imports. Two that import
    /// one name from each other never reach a declaration.
    pub(crate) fn declared_symbol(&self, symbol: usize) -> usize {
        let next = |at: &usize| self.symbols[*at].alias;
        std::iter::successors(Some(symbol), next).take(self.modules.len() + 1).last().unwrap_or(symbol)
    }

    /// What a read of the import `index` sees when the assignments that give `target` its type are followed in its own
    /// module alone.
    pub(crate) fn untyped_import(&mut self, index: usize, target: usize, ident: &Ident) -> Option<TypeId> {
        if self.declared.evolving.contains_key(&target) {
            self.report_unfollowed(index, ident, "any[]");
            return Some(self.open_array());
        }
        let is_untyped = self.declared.auto_lets.typed.contains_key(&target);
        is_untyped.then(|| {
            self.report_unfollowed(index, ident, "any");
            well_known::ERROR
        })
    }

    /// TS7005 at a read of symbol `index`, of the type `ty`, where its assignments are not followed, and TS7034 once at
    /// its declaration.
    pub(crate) fn report_unfollowed(&mut self, index: usize, ident: &Ident, ty: &str) {
        let name = &ident.sym;
        let message = format!("Variable '{name}' implicitly has an '{ty}' type.");
        self.report_numbered(codes::IMPLICIT_ANY, 7005, ident.span, message);
        self.report_undetermined(index, ty);
    }

    /// TS7034, once, at the declaration of symbol `index`, which has the type `ty` where its assignments are not followed.
    pub(crate) fn report_undetermined(&mut self, index: usize, ty: &str) {
        let name = self.symbols[index].name.clone();
        let decl = self.symbols[index].decl;
        // The diagnostics of a declaration read before its turn are dropped, and it is checked again.
        let (file, start) = (self.file, crate::binder::offset(decl.lo));
        if !self.diagnostics.iter().any(|d| d.official == 7034 && d.file == file && d.start == start) {
            let message = format!(
                "Variable '{name}' implicitly has type '{ty}' in some locations where its type cannot be determined."
            );
            self.report_numbered(codes::IMPLICIT_ANY, 7034, decl, message);
        }
    }

    /// The symbol of `expr` when its elements are followed.
    fn followed(&self, expr: &Expr) -> Option<usize> {
        let Expr::Ident(name) = crate::flow::unparenthesized(expr) else { return None };
        self.lookup(&name.sym).filter(|index| self.declared.evolving.contains_key(index))
    }

    /// At the head of a loop: the followed arrays its body adds elements to.
    pub(crate) fn enter_growing_loop(&mut self, body: &rtc_swc::ast::Stmt) {
        let mut grown = GrownNames(Vec::new());
        crate::walk::Visit::stmt(&mut grown, body);
        let grown = grown.0.iter().filter_map(|name| self.lookup(name)).collect();
        self.declared.growing_in_loops.push(grown);
    }

    /// At the end of the body [`Self::enter_growing_loop`] entered.
    pub(crate) fn leave_growing_loop(&mut self) {
        self.declared.growing_in_loops.pop();
    }

    /// Notes an element of type `ty` put in the array `index`. One that a function puts where the array is not followed
    /// is in no read, and the place of the array has room for it.
    fn add_element(&mut self, index: usize, ty: TypeId) {
        let widened = self.types.widen(ty);
        let is_followed = self.is_followed_here(index);
        if let Some(followed) = self.declared.evolving.get_mut(&index) {
            if is_followed {
                followed.now.push(widened);
            }
            if !followed.ever.contains(&widened) {
                followed.ever.push(widened);
            }
            if followed.now.len() == MAX_ADDITIONS {
                self.report_too_large();
            }
        }
    }

    /// TS2563 at the first statement of the function or the module being checked.
    fn report_too_large(&mut self) {
        let start = self.returns.last().map_or(self.declared.module_start, |function| function.start);
        let at = Span { lo: start, hi: start + BytePos(1) };
        let message = "The containing function or module body is too large for control flow analysis.";
        self.report_official(2563, at, message.to_owned());
    }

    /// After `r.push(…)`: what the call adds.
    pub(crate) fn grow_by_call(&mut self, arguments: &[ExprOrSpread], callee: &Expr) {
        let member = match callee {
            Expr::Member(member) => member,
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => member,
                OptChainBase::Call(_) => return,
            },
            _ => return,
        };
        let MemberProp::Ident(name) = &member.prop else { return };
        if !GROWING_METHODS.contains(&&*name.sym) {
            return;
        }
        let Some(index) = self.followed(&member.obj) else { return };
        for argument in arguments {
            for ty in self.added(argument) {
                self.add_element(index, ty);
            }
        }
    }

    /// The types of the elements that `argument` adds: `...[a, b]` those of its values, which are arguments themselves.
    fn added(&mut self, argument: &ExprOrSpread) -> Vec<TypeId> {
        if argument.spread.is_some()
            && let Expr::Array(array) = crate::flow::unparenthesized(&argument.expr)
        {
            return array.elems.iter().flatten().flat_map(|element| self.added(element)).collect();
        }
        let ty = self.ir.type_of(self.file, &argument.expr).unwrap_or(well_known::ERROR);
        vec![if argument.spread.is_some() { self.element_of(ty) } else { ty }]
    }

    /// After `r[i] = value`, with a numeric `i`: the element it adds.
    pub(crate) fn grow_by_index(&mut self, target: &AssignTarget, value: TypeId) {
        let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = target else { return };
        let MemberProp::Computed(key) = &member.prop else { return };
        let Some(index) = self.followed(&member.obj) else { return };
        if self.ir.type_of(self.file, &key.expr).is_some_and(|ty| self.assignable(ty, well_known::NUMBER)) {
            self.add_element(index, value);
        }
    }

    /// The symbol of `target` when it is a variable whose elements are followed.
    pub(crate) fn follows(&self, target: &AssignTarget) -> Option<usize> {
        let AssignTarget::Simple(SimpleAssignTarget::Ident(name)) = target else { return None };
        self.lookup(&name.id.sym).filter(|index| self.declared.evolving.contains_key(index))
    }

    /// The type of `value`, assigned at `at` to the followed variable `index`: any array fits, with the elements that it
    /// writes.
    pub(crate) fn assign_followed(&mut self, index: usize, value: &Expr, (open, at): (TypeId, Span)) -> TypeId {
        self.note_empty(index, Some(value));
        let ty = self.check_expr(value, None);
        if !self.assignable(ty, open) {
            self.report_not_fitting(ty, open, at, false);
        }
        ty
    }

    /// After `r = value`: an empty array begins again; whether `value` is one and `index` follows its elements.
    pub(crate) fn begin_again(&mut self, index: usize, value: TypeId) -> bool {
        let open = self.open_array();
        let Some(followed) = self.declared.evolving.get_mut(&index) else { return false };
        let empty = matches!(self.types.get(value), Type::Array { element, .. } if *element == well_known::NEVER);
        if empty {
            followed.now.clear();
        }
        let ty = if empty { open } else { self.types.widen(value) };
        if !empty {
            followed.assigned.push(ty);
        }
        self.narrow_to(index, ty);
        true
    }

    /// Once the program is read: gives each followed variable the type of all that it holds, which is the one that its
    /// place in memory has. The reads that added to it before it was known have that type too: as an array of `any`, the
    /// promise in `r.push(promise)` went to the array as one of another value, which the array refused.
    pub(crate) fn settle_elements(&mut self) {
        for (index, Followed { ever, mut assigned, seen, open_reads, empties, .. }) in
            std::mem::take(&mut self.declared.evolving)
        {
            if !ever.is_empty() {
                let element = self.types.union(&ever);
                self.ir.has_narrow_lists |= seen.iter().any(|seen| *seen != element);
                let grown = self.types.intern(Type::Array { element, readonly: false });
                // The variable also has lists that do not take what is put in this one.
                for (file, empty) in empties.iter().filter(|_| !assigned.is_empty()) {
                    self.ir.expression(*file, empty, grown);
                }
                assigned.push(grown);
            }
            if let [whole] = assigned[..] {
                for (file, ident) in open_reads {
                    self.ir.expression(file, &Expr::Ident(ident), whole);
                }
            }
            if !assigned.is_empty() {
                self.symbols[index].ty = self.types.union(&assigned);
            }
        }
    }
}

/// The names of the arrays some statements add elements to.
struct GrownNames(Vec<String>);

impl<'a> crate::walk::Visit<'a> for GrownNames {
    fn expr(&mut self, expr: &'a Expr) {
        let grown = match expr {
            Expr::Call(call) => match &call.callee {
                rtc_swc::ast::Callee::Expr(callee) => match callee.as_ref() {
                    Expr::Member(member) => Some(member).filter(
                        |m| matches!(&m.prop, MemberProp::Ident(name) if GROWING_METHODS.contains(&&*name.sym)),
                    ),
                    _ => None,
                },
                _ => None,
            },
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Member(member)) => {
                    Some(member).filter(|m| matches!(m.prop, MemberProp::Computed(_)))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(Expr::Ident(name)) = grown.map(|member| crate::flow::unparenthesized(&member.obj)) {
            self.0.push(name.sym.to_string());
        }
        crate::walk::walk_expr(self, expr);
    }
}
