//! Checking of expressions: the type of each expression, with contextual typing of arrows and
//! literals, member access, calls, operators and assignments, and the elaboration of object and array literals that
//! puts an error on the part that does not fit, as the official compiler does.

use std::collections::BTreeMap;

use rtc_swc::ast::{
    ArrowFunctionBody, AssignOp, AssignTarget, BinaryOp, Callee, ComputedPropName, Expr, Ident, Lit, MemberExpr,
    MemberProp, ObjectLit, Pat, Prop, PropOrSpread, SimpleAssignTarget, UnaryOp,
};
use rtc_swc::common::{Span, Spanned, SyntaxContext};

use crate::binder::{BodyRuns, Checker, SymbolKind, key_name, suggestion};
use crate::builtins;
use crate::check_decl::Body;
use crate::classes::prop_name;
use crate::codes;
use crate::function_members::is_fixed_in_functions;
use crate::intern::{Interner, Place, Property, Signature, Type, TypeId, is_construct_key, well_known};
use crate::library_classes::PROTOTYPE;
use crate::thenables::Awaiting;
use crate::truthiness::Guarded;
use crate::tuples::TupleShape;

impl Checker {
    /// The type of `expr`; `expected` is the type the context expects, which types arrows and literals.
    pub fn check_expr(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypeId {
        let ty = self.expr_type(expr, expected);
        let ty = self.opened(ty);
        self.ir.expression(self.file, expr, ty);
        ty
    }

    /// The type of `expr`, checking it.
    fn expr_type(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypeId {
        match expr {
            Expr::Lit(lit) => self.native_literal(expr, expected).unwrap_or_else(|| self.literal_type(lit)),
            Expr::Ident(ident) => self.enum_member_read(ident).unwrap_or_else(|| self.read_name(ident)),
            Expr::Paren(paren) => self.check_expr(&paren.expr, expected),
            Expr::Array(array) => {
                let ty = self.array_literal(array, expected);
                self.literal_given(ty)
            }
            Expr::Object(object) => {
                let ty = self.object_literal(object, expected);
                self.literal_given(ty)
            }
            Expr::Member(member) => self.member(member),
            Expr::Call(call) => match &call.callee {
                Callee::Expr(callee) => self.call_expr(call, callee, expected),
                Callee::Super(_) => self.super_call(call),
                Callee::Import(_) => self.import_call(call),
            },
            Expr::Bin(binary) => self.binary(binary, expected),
            Expr::Unary(unary) => {
                let own = self.unary(unary);
                self.native_literal(expr, expected).unwrap_or(own)
            }
            Expr::Update(update) => self.update(update),
            Expr::Assign(assign) => self.assign(assign),
            Expr::Cond(cond) => self.conditional(cond, expected),
            Expr::Arrow(arrow) => self.arrow(arrow, expected),
            _ => self.other_expr(expr, expected),
        }
    }

    fn unary(&mut self, unary: &rtc_swc::ast::UnaryExpr) -> TypeId {
        let operand = if unary.op == UnaryOp::Bang {
            self.check_condition(&unary.arg)
        } else {
            self.check_expr(&unary.arg, None)
        };
        match unary.op {
            UnaryOp::Bang | UnaryOp::Delete => well_known::BOOLEAN,
            UnaryOp::TypeOf => self.type_names(),
            UnaryOp::Void => well_known::UNDEFINED,
            // Arithmetic reads its operand: it may not be null or undefined; `-` and `~` keep a bigint a bigint.
            UnaryOp::Minus | UnaryOp::Plus | UnaryOp::Tilde => {
                if self.check_symbol_operand(unary.op.as_str(), &unary.arg, operand) {
                    return well_known::NUMBER;
                }
                if let Some(literal) = self.signed_literal(unary) {
                    return literal;
                }
                let operand = self.defined(&unary.arg, operand);
                if let Some(native) = self.native_unary(Some(unary.op), operand) {
                    return native;
                }
                if unary.op == UnaryOp::Plus {
                    self.check_plus(operand, unary.arg.span());
                    return well_known::NUMBER;
                }
                self.signed(operand)
            }
        }
    }

    /// `-1`, `+1` and `-1n` have the literal type of the number they write.
    fn signed_literal(&mut self, unary: &rtc_swc::ast::UnaryExpr) -> Option<TypeId> {
        let n = match unary.arg.as_ref() {
            Expr::Lit(Lit::Num(n)) => n,
            Expr::Lit(Lit::BigInt(n)) if unary.op == UnaryOp::Minus => return Some(self.types.big_literal(n, true)),
            _ => return None,
        };
        let value = match unary.op {
            UnaryOp::Minus => -n.value,
            UnaryOp::Plus => n.value,
            _ => return None,
        };
        Some(self.types.intern(Type::NumberLiteral(value.to_bits())))
    }

    /// Assertions, function expressions, `this`, optional chains, sequences and `new`.
    fn other_expr(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypeId {
        match expr {
            Expr::Tpl(template) => self.template(template, expected),
            Expr::TaggedTpl(tagged) => self.tagged_template(tagged),
            Expr::Await(wait) => {
                self.check_enum_await(wait.span);
                // What is awaited gives the value itself or a promise of it.
                let context = expected.filter(|e| *e != well_known::ERROR).map(|value| {
                    let promise = self.library_instance("PromiseLike", vec![value]);
                    self.types.union(&[value, promise])
                });
                let ty = self.check_expr(&wait.arg, context);
                self.awaited_at(ty, wait.span, Awaiting::Operand)
            }
            // A target of the error type (an auto-typed `let`) types nothing.
            Expr::Yield(value) => self.yield_expr(value, expected.filter(|e| *e != well_known::ERROR)),
            Expr::JSXElement(_) | Expr::JSXFragment(_) => self.jsx(expr),
            Expr::TsAs(assertion) => self.assertion(assertion),
            Expr::TsTypeAssertion(assertion) => self.cast(&assertion.expr, &assertion.type_ann, assertion.span),
            Expr::TsConstAssertion(assertion) => {
                let ty = self.const_context(&assertion.expr, expected);
                self.check_const_assertion(&assertion.expr, ty);
                ty
            }
            Expr::TsSatisfies(satisfies) => self.satisfies(satisfies),
            Expr::TsNonNull(non_null) => self.non_null_assertion(non_null, expected),
            Expr::TsInstantiation(value) => self.instantiated_value(value),
            Expr::Fn(function) => {
                let reported = self.diagnostics.len();
                let ty = self.function_expression(function, expected);
                if function.function.return_type.is_none() {
                    self.check_own_result(expr.span(), ty, reported);
                }
                ty
            }
            Expr::This(this) => self.this_value(this.span),
            Expr::MetaProp(meta) => self.meta_property(meta),
            Expr::SuperProp(prop) => {
                let declared = self.super_member(prop);
                let narrowed = self.narrowed_super(prop);
                self.read_as_narrowed(prop.span, declared, narrowed)
            }
            Expr::Class(class) => self.class_expr(class, expected),
            Expr::OptChain(chain) => self.on_chain(expr, chain, |c| c.optional_chain(chain, expected)),
            Expr::Seq(seq) => self.sequence(seq, expected),
            Expr::New(new) => self.new_instance(new, expected),
            _ => well_known::ERROR,
        }
    }

    /// A `function` expression; its own name, if it has one, is read in its body.
    fn function_expression(&mut self, function: &rtc_swc::ast::FnExpr, expected: Option<TypeId>) -> TypeId {
        let required = required_parameters(function.function.params.iter().map(|p| &p.pat));
        let contextual = expected.and_then(|e| self.contextual_signature(e, required));
        self.push_scope();
        if let Some(name) = &function.ident {
            let ty = self.declared_signature(&function.function);
            self.declare(&name.sym, ty, SymbolKind::Function, name.span);
        }
        let ty = self.check_function_value(&function.function, contextual.as_ref(), true);
        self.pop_scope();
        let ids = self.type_param_list(function.function.type_params.as_deref());
        self.generic_signature(ty, ids)
    }

    /// `value!`: a name before the `!` counts as assigned.
    fn non_null_assertion(&mut self, assertion: &rtc_swc::ast::TsNonNullExpr, expected: Option<TypeId>) -> TypeId {
        let unassigned = match assertion.expr.as_ref() {
            Expr::Ident(name) => self.lookup(&name.sym).filter(|index| self.needs_assignment(*index)),
            _ => None,
        };
        if let Some(index) = unassigned {
            self.symbols[index].assigned = true;
        }
        let ty = self.check_expr(&assertion.expr, expected);
        if let Some(index) = unassigned {
            self.symbols[index].assigned = false;
        }
        let there = self.non_null(ty);
        // A variable that holds nothing else here is taken for a value of its declared type.
        if there == well_known::NEVER
            && ty != well_known::NEVER
            && let Expr::Ident(name) = crate::flow::unparenthesized(&assertion.expr)
            && let Some(index) = self.lookup(&name.sym)
        {
            return self.non_null(self.declared_type(index));
        }
        there
    }

    /// `a?.b` and `f?.()`: the chain stops at `null` or `undefined`, which joins the result's type.
    fn optional_chain(&mut self, chain: &rtc_swc::ast::OptChainExpr, expected: Option<TypeId>) -> TypeId {
        use rtc_swc::ast::OptChainBase;
        let (object, result) = match chain.base.as_ref() {
            OptChainBase::Member(member) => {
                if let MemberProp::PrivateName(name) = &member.prop {
                    let message = "An optional chain cannot contain private identifiers.".to_owned();
                    self.report_official(18030, name.span, message);
                }
                self.mark_growing(member, false);
                let object = self.check_expr(&member.obj, None);
                let defined = self.defined_part(object);
                let there = self.link_facts(&member.obj, chain.optional);
                let read = self.on_link(&member.obj, there, |c| c.member_of(member, defined));
                let narrowed = self.narrowed_path(member).and_then(|symbol| self.narrowed(symbol));
                (object, self.read_as_narrowed(member.span, read, narrowed))
            }
            OptChainBase::Call(call) => {
                let written = call.type_args.as_deref();
                self.check_type_arguments(written);
                let given = written.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
                let callee = self.check_expr(&call.callee, None);
                let defined = self.non_null(callee);
                let there = self.link_facts(&call.callee, chain.optional);
                let expected = expected.map(|ty| self.non_null(ty));
                let result = self.on_link(&call.callee, there, |c| {
                    c.give_type_arguments(given, written);
                    c.written_call(call.span, (&call.callee, defined), &call.args, expected)
                });
                (callee, result)
            }
        };
        // Where the chain may stop, the result may be `undefined`; a link without `?.` reads an object that already
        // carries the `undefined` of the links before it.
        let may_stop = object != well_known::UNKNOWN && self.defined_part(object) != object;
        if may_stop { self.types.union(&[result, well_known::UNDEFINED]) } else { result }
    }

    /// An expression read for its truth (a condition, an operand of `&&`, `||` or `!`): TS2872 when its kind is
    /// always truthy (an object, an array, a function, a class, a regular expression, a non-empty string), TS2873
    /// when always falsy (`null`, `undefined`, `void`, the empty string), as the official compiler reads it; `0` and
    /// `1` stay allowed.
    pub(crate) fn check_condition(&mut self, expr: &Expr) -> TypeId {
        self.check_condition_in(expr, None)
    }

    /// [`Self::check_condition`] of an expression whose value the context types as `expected`.
    fn check_condition_in(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypeId {
        let ty = self.check_expr(expr, expected);
        let truth = match strip_parens(expr) {
            Expr::Object(_)
            | Expr::Array(_)
            | Expr::Arrow(_)
            | Expr::Fn(_)
            | Expr::Class(_)
            | Expr::Lit(Lit::Regex(_)) => Some(true),
            Expr::Lit(Lit::Str(s)) => Some(!s.value.to_string_lossy().is_empty()),
            Expr::Tpl(template) if template.exprs.is_empty() => {
                Some(template.quasis.iter().any(|q| q.cooked.as_ref().is_some_and(|c| !c.to_string_lossy().is_empty())))
            }
            Expr::Lit(Lit::Null(_)) => Some(false),
            // `0` and `1` are written on purpose (`while (1)`); another number literal is always truthy.
            Expr::Lit(Lit::Num(n)) if ![0.0_f64, 1.0].iter().any(|v| v.to_bits() == n.value.to_bits()) => Some(true),
            Expr::Ident(ident) if &*ident.sym == "undefined" => Some(false),
            Expr::Unary(unary) if unary.op == UnaryOp::Void => Some(false),
            _ => None,
        };
        match truth {
            Some(true) => {
                self.report_official(2872, expr.span(), "This kind of expression is always truthy.".to_owned());
            }
            Some(false) => {
                self.report_official(2873, expr.span(), "This kind of expression is always falsy.".to_owned());
            }
            // A member of an enum has one value: as a condition it always gives the same answer (TS2845).
            None if matches!(self.types.get(ty), Type::EnumMember { .. }) => {
                if let Type::EnumMember { value, .. } = self.types.get(ty).clone() {
                    let truthy = match self.types.get(value) {
                        Type::NumberLiteral(bits) => !matches!(
                            f64::from_bits(*bits).classify(),
                            std::num::FpCategory::Zero | std::num::FpCategory::Nan
                        ),
                        Type::StringLiteral(text) => !text.is_empty(),
                        _ => return ty,
                    };
                    let message = format!("This condition will always return '{truthy}'.");
                    self.report_official(2845, expr.span(), message);
                }
            }
            None if ty == well_known::VOID => {
                let message = "An expression of type 'void' cannot be tested for truthiness.".to_owned();
                self.report_official(1345, expr.span(), message);
            }
            None => {}
        }
        ty
    }

    /// `test ? cons : alt`, each branch under what the test tells.
    fn conditional(&mut self, cond: &rtc_swc::ast::CondExpr, expected: Option<TypeId>) -> TypeId {
        let ty = self.each_branch(cond, |c, branch| c.check_expr(branch, expected));
        let types = [&cond.cons, &cond.alt].map(|branch| self.ir.type_of(self.file, branch));
        let [Some(yes), Some(no)] = types else { return ty };
        let (yes, no) = (self.taken_beside(&cond.cons, yes, no), self.taken_beside(&cond.alt, no, yes));
        let joined = self.join_types(&[(&cond.cons, yes), (&cond.alt, no)], expected);
        self.types.union(&joined)
    }

    /// The type of `test ? cons : alt`, whose branches `check` checks.
    pub(crate) fn each_branch(
        &mut self,
        cond: &rtc_swc::ast::CondExpr,
        mut check: impl FnMut(&mut Self, &Expr) -> TypeId,
    ) -> TypeId {
        self.check_condition(&cond.test);
        self.check_known_truthy(&cond.test, &[Guarded::Expr(&cond.cons)]);
        let (yes, no) = (self.facts(&cond.test, true), self.facts(&cond.test, false));
        let (a, b) = self.checked_on_both((yes, no), |c, is_first| {
            let branch = if is_first { &cond.cons } else { &cond.alt };
            let given = c.assigned_when(&cond.test, is_first);
            c.on_operand(branch, &given, |c| check(c, branch))
        });
        self.assign_from_branches(cond);
        self.types.union(&[a, b])
    }

    /// An arrow, its parameters typed by the signature `expected` has, if any.
    fn arrow(&mut self, arrow: &rtc_swc::ast::ArrowExpr, expected: Option<TypeId>) -> TypeId {
        let reported = self.diagnostics.len();
        let required = required_parameters(arrow.params.iter());
        let contextual = expected.and_then(|e| self.contextual_signature(e, required));
        let params: Vec<&Pat> = arrow.params.iter().collect();
        let body = match arrow.body.as_ref() {
            ArrowFunctionBody::FunctionBody(body) => Body::Block(&body.stmts),
            ArrowFunctionBody::Expr(expr) => Body::Expr(expr),
        };
        let ty = self.with_type_params(arrow.type_params.as_deref(), |c| {
            c.function_kind =
                crate::lib_types::FunctionKind { is_async: arrow.is_async, is_generator: false, is_expression: true };
            c.check_callable(&params, Some(body), arrow.return_type.as_deref(), contextual.as_ref())
        });
        if arrow.return_type.is_none() {
            self.check_own_result(arrow.span, ty, reported);
        }
        let ids = self.type_param_list(arrow.type_params.as_deref());
        self.generic_signature(ty, ids)
    }

    /// A name `export type { … }` lists: one the module declares as a type or a value, or one of the library;
    /// otherwise `type::unknown-name` (TS2304, or TS2552 with the closest type or value).
    pub(crate) fn export_type_name(&mut self, ident: &Ident) {
        if self.check_exported_global(ident) {
            return;
        }
        let name: &str = &ident.sym;
        let known = self.lookup(name).is_some()
            || self.lookup_type_name(name).is_some()
            || self.lookup_namespace(name).is_some()
            || builtins::lib_type(name)
            || builtins::lib_value(name);
        if known {
            return;
        }
        let mut candidates = self.type_names_in_scope();
        candidates.extend(self.names_in_scope());
        let message = match suggestion(name, candidates.iter().map(String::as_str)) {
            Some(close) => format!("Cannot find name '{name}'. Did you mean '{close}'?"),
            None => format!("Cannot find name '{name}'."),
        };
        self.report(codes::UNKNOWN_NAME, ident.span, message);
    }

    /// A read of a name no scope binds: a global, a name of the library, or `type::unknown-name`.
    pub(crate) fn unbound_name(&mut self, ident: &Ident) -> TypeId {
        let name: &str = &ident.sym;
        if let Some(ty) = builtins::global(&mut self.types, name) {
            return ty;
        }
        if let Some(ty) = self.error_class(ident).or_else(|| self.library_value(name)) {
            return ty;
        }
        // The globals of Node.js are not in an rt project's library: the official compiler suggests its types.
        if NODE_GLOBALS.contains(&name) {
            let message = format!(
                "Cannot find name '{name}'. Do you need to install type definitions for node? Try `npm i --save-dev @types/node` and then add 'node' to the types field in your tsconfig."
            );
            self.report_numbered(codes::UNKNOWN_NAME, 2591, ident.span, message);
            return well_known::ERROR;
        }
        // `globalThis`, and `arguments` in a function, are values of every program; their uses are strict-mode
        // errors (`strict::global-write`, `strict::arguments`).
        if name == "globalThis" || (name == "arguments" && !self.returns.is_empty()) {
            return well_known::ERROR;
        }
        if builtins::lib_value(name) {
            self.report_missing_value(ident);
            return well_known::ERROR;
        }
        if self.is_type_only_name(name) {
            self.report_type_as_value(ident, false);
            return well_known::ERROR;
        }
        let mut candidates = self.names_in_scope();
        candidates.extend(builtins::GLOBALS.iter().map(|g| (*g).to_owned()));
        let message = match suggestion(name, candidates.iter().map(String::as_str)) {
            Some(close) => format!("Cannot find name '{name}'. Did you mean '{close}'?"),
            None => format!("Cannot find name '{name}'."),
        };
        self.report(codes::UNKNOWN_NAME, ident.span, message);
        well_known::ERROR
    }

    /// Whether a read of `name` here runs before its declaration.
    pub(crate) fn is_early_read(&self, name: &str) -> bool {
        self.lookup(name).is_some_and(|index| !self.symbols[index].reached && !self.runs_later(index))
    }

    /// Whether the code being checked runs after the scope of the symbol `index` is whole: in a function called later,
    /// or in the value of an instance field.
    fn runs_later(&self, index: usize) -> bool {
        let symbol = &self.symbols[index];
        let out_of_turn = self.declared.late_marks.is_some() && symbol.depth <= self.declared.late_depth;
        out_of_turn
            || self.declared.field_scopes.iter().any(|scope| symbol.depth < *scope)
            || self.returns.iter().any(|function| symbol.depth < function.scope && function.runs != BodyRuns::Here)
    }

    /// A read of a class, an enum, a `let` or a `const` that runs before its declaration.
    fn report_early_read(&mut self, ident: &Ident, index: usize) {
        let name: &str = &ident.sym;
        let kind = self.symbols[index].kind;
        // A variable read before its declaration is also read before any assignment (TS2454).
        if kind == SymbolKind::Class {
            self.report_official(2449, ident.span, format!("Class '{name}' used before its declaration."));
        } else if kind == SymbolKind::Enum {
            self.report_official(2450, ident.span, format!("Enum '{name}' used before its declaration."));
        } else {
            self.report_before_declaration(ident);
            // What a function called there does with it, other than returning it, says nothing of its type.
            let depth = self.symbols[index].depth;
            let own = self.returns.iter().filter(|function| depth < function.scope).all(|f| f.returning);
            if own {
                self.declared.early_reads.insert(index);
            }
            // A variable read for its own type has none yet: it needs no assignment.
            let untyped = own && self.declared.initializing.contains(&index);
            if !self.symbols[index].assigned && !untyped {
                let message = format!("Variable '{name}' is used before being assigned.");
                self.report(codes::UNASSIGNED, ident.span, message);
            }
        }
    }

    /// TS2448 at a use of a `let` or a `const` that runs before its declaration.
    fn report_before_declaration(&mut self, ident: &Ident) {
        let message = format!("Block-scoped variable '{}' used before its declaration.", ident.sym);
        self.report_official(2448, ident.span, message);
    }

    /// The type of the value that the shorthand property `ident` takes, a read of that name.
    pub(crate) fn shorthand_type(&mut self, ident: &Ident) -> TypeId {
        let ty = self.read_name(ident);
        self.ir.expression(self.file, &Expr::Ident(ident.clone()), ty);
        ty
    }

    /// The type of a read of `ident`: `type::unknown-name` when nothing binds it (TS2304, or TS2552 with a
    /// suggestion), and `type::unassigned` when a `let` is read before every path assigns it (TS2454).
    pub fn read_name(&mut self, ident: &Ident) -> TypeId {
        let name: &str = &ident.sym;
        if let Some(ty) = self.later_parameter(ident) {
            return ty;
        }
        let Some(index) = self.lookup(name) else {
            return self.unbound_name(ident);
        };
        self.ir.reference(self.file, ident, index);
        if self.reads_type_only(index, ident) {
            return well_known::ERROR;
        }
        if let Some(target) = self.symbols[index].alias {
            let declared = self.declared_symbol(target);
            self.type_late(declared);
            if let Some(ty) = self.untyped_import(index, declared, ident) {
                return ty;
            }
            let (ty, narrowed) = (self.symbols[declared].ty, self.narrowed(index));
            return self.read_as_narrowed(ident.span, ty, narrowed);
        }
        self.type_late(index);
        let symbol = &self.symbols[index];
        // A read inside a function of a name declared outside it happens when the function is called: neither the
        // declaration's point nor the assignments before it apply, as in the official compiler.
        // A declaration checked before its turn, and the value of an instance field, run later too.
        let out_of_turn = self.declared.late_marks.is_some() && symbol.depth <= self.declared.late_depth;
        let late = out_of_turn || self.declared.field_scopes.iter().any(|s| symbol.depth < *s);
        let deferred = late || self.returns.last().is_some_and(|function| symbol.depth < function.scope);
        // While types are built (an interface's computed key), the program's order does not apply.
        let in_types = self.building_types && symbol.kind == SymbolKind::Enum;
        // The body of a function called where it is written runs there.
        let runs_later = self.runs_later(index);
        if !symbol.reached && !runs_later && !in_types {
            self.report_early_read(ident, index);
            let symbol = &self.symbols[index];
            return if symbol.kind == SymbolKind::Class { symbol.ty } else { well_known::ERROR };
        }
        if let Some(&assigned) = self.declared.auto_lets.typed.get(&index) {
            return self.auto_typed_read(index, ident, assigned, deferred);
        }
        if let Some(ty) = self.evolving_read(index, ident, late) {
            return ty;
        }
        let symbol = &self.symbols[index];
        let ty = symbol.ty;
        if self.needs_assignment(index)
            && let Some(here) = self.unassigned_read(index, ident, deferred)
        {
            return here;
        }
        let narrowed = self.narrowed(index);
        self.read_as_narrowed(ident.span, ty, narrowed)
    }

    /// TS2454 at a read of a `let` not assigned on every path to it, unless a condition that leaves `undefined` out
    /// tells that it was; the type a narrowed one has there. In a function that runs later, the error waits for an
    /// assignment anywhere.
    fn unassigned_read(&mut self, index: usize, ident: &Ident, deferred: bool) -> Option<TypeId> {
        let here = self.narrowed(index);
        if here.is_some_and(|here| !self.types.members(here).contains(&well_known::UNDEFINED)) {
            return Some(self.read_as_narrowed(ident.span, self.symbols[index].ty, here));
        }
        if deferred {
            self.declared.deferred_reads.push((index, self.file, ident.span));
            return None;
        }
        let message = format!("Variable '{}' is used before being assigned.", ident.sym);
        self.report(codes::UNASSIGNED, ident.span, message);
        // What the variable holds is not known there: its declared type says what it may.
        Some(self.symbols[index].ty)
    }

    /// Whether symbol `index` is a `let` not yet assigned here whose type leaves `undefined` out: reading it is TS2454.
    pub(crate) fn needs_assignment(&self, index: usize) -> bool {
        let symbol = &self.symbols[index];
        // `any`, `unknown` and a type with `undefined` need no assignment before a read, as in the official compiler, and
        // code that never runs reads nothing.
        symbol.kind == SymbolKind::Let
            && !symbol.assigned
            && !self.exits.dead
            && symbol.ty != well_known::ERROR
            && symbol.ty != well_known::UNKNOWN
            && !self.types.members(symbol.ty).contains(&well_known::UNDEFINED)
            && !self.declared.auto_lets.typed.contains_key(&index)
    }

    /// The type that symbol `index` was declared with; an import has that of what it is of.
    pub(crate) fn declared_type(&self, index: usize) -> TypeId {
        self.symbols[self.declared_symbol(index)].ty
    }

    /// The type symbol `index` holds here: narrowed, or declared, with `undefined` while it is not assigned.
    pub(crate) fn type_here(&mut self, index: usize) -> TypeId {
        let ty = self.narrowed(index);
        let declared = self.declared_type(index);
        let ty = match ty {
            Some(ty) => ty,
            None if self.needs_assignment(index) => self.types.union(&[declared, well_known::UNDEFINED]),
            None => declared,
        };
        self.opened(ty)
    }

    /// Whether a read of symbol `index` reads a name that is a type only: imported with `import type`, here or by
    /// the module it is re-exported from (TS1361), or exported with `export type` (TS1362).
    fn reads_type_only(&mut self, index: usize, ident: &Ident) -> bool {
        let name = &ident.sym;
        let target_kind = self.symbols[index].alias.map(|target| self.symbols[target].kind);
        if self.symbols[index].kind == SymbolKind::TypeImport || target_kind == Some(SymbolKind::TypeImport) {
            let message = format!("'{name}' cannot be used as a value because it was imported using 'import type'.");
            self.report_official(1361, ident.span, message);
            return true;
        }
        if self.symbols[index].kind == SymbolKind::TypeExport {
            let message = format!("'{name}' cannot be used as a value because it was exported using 'export type'.");
            self.report_official(1362, ident.span, message);
            return true;
        }
        false
    }

    /// A call of an expression, with the type arguments it writes and what its context expects of its result.
    fn call_expr(&mut self, call: &rtc_swc::ast::CallExpr, callee: &Expr, expected: Option<TypeId>) -> TypeId {
        self.check_type_arguments(call.type_args.as_deref());
        if let [argument] = call.args.as_slice()
            && argument.spread.is_none()
            && self.is_object_freeze(callee)
        {
            self.check_expr(callee, None);
            return self.frozen(&argument.expr, expected);
        }
        let given: Vec<TypeId> = call.type_args.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
        let callee_type = self.callee_type(callee, &call.args, expected);
        self.give_type_arguments(given, call.type_args.as_deref());
        let ty = self.written_call(call.span, (callee, callee_type), &call.args, expected);
        self.record_instantiated_callee(callee, call.span);
        self.build_result(callee, call.span, ty)
    }

    /// The result of a call with the type arguments that it has got, which are of no other call.
    fn written_call(
        &mut self,
        span: Span,
        (callee, callee_type): (&Expr, TypeId),
        args: &[rtc_swc::ast::ExprOrSpread],
        expected: Option<TypeId>,
    ) -> TypeId {
        self.note_parameters(callee, args);
        self.call_expected = expected;
        let ty = self.call_type(span, callee, callee_type, args);
        self.check_option_result(ty, span);
        self.grow_by_call(args, callee);
        self.call_type_args.clear();
        self.call_type_args_span = None;
        self.call_type_arg_spans.clear();
        ty
    }

    /// The type arguments the next call checked is written with, and where.
    pub(crate) fn give_type_arguments(
        &mut self,
        given: Vec<TypeId>,
        written: Option<&rtc_swc::ast::TsTypeParamInstantiation>,
    ) {
        self.call_type_args = given;
        self.call_type_args_span = crate::type_argument_counts::written_at(written);
        self.call_type_arg_spans = written.iter().flat_map(|a| &a.params).map(Spanned::span).collect();
    }

    /// Whether `callee` is `Object.freeze` of the library.
    fn is_object_freeze(&self, callee: &Expr) -> bool {
        let Expr::Member(member) = callee else { return false };
        let (Expr::Ident(object), MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop) else { return false };
        &*object.sym == "Object" && &*name.sym == "freeze" && self.lookup("Object").is_none()
    }

    pub(crate) fn first_signature(&mut self, ty: TypeId) -> Option<Signature> {
        let ty = self.apparent_callee(ty);
        match self.types.get(ty) {
            Type::Object { calls, .. } => calls.first().cloned(),
            // `Error("…")` makes an error, as `new` does.
            Type::Class(id) if self.is_library_class(*id) => Some(self.classes[*id as usize].construct.clone()),
            _ => None,
        }
    }

    /// What a call reads the signatures of: the type expanded, and a type parameter's constraint.
    pub(crate) fn apparent_callee(&mut self, ty: TypeId) -> TypeId {
        let ty = self.types.expand(ty);
        match self.types.get(ty).clone() {
            Type::Param(param) => match self.types.constraint(param) {
                Some(constraint) if constraint != ty => self.apparent_callee(constraint),
                _ => ty,
            },
            Type::Union(members) => self.union_callee(&members).unwrap_or(ty),
            Type::Utility { .. } => match self.read_as(ty) {
                known if known != ty => self.apparent_callee(known),
                _ => ty,
            },
            Type::Intersection(members) => {
                let known: Vec<TypeId> = members.into_iter().map(|member| self.read_as(member)).collect();
                match self.types.constrained(&known) {
                    known if known != ty => self.apparent_callee(known),
                    _ => ty,
                }
            }
            _ => ty,
        }
    }

    /// The type of a property read, with `type::no-property` when the object's type has no such member (TS2339, or
    /// TS2551 with a suggestion) and `type::possibly-undefined` when the object may be `undefined`.
    fn member(&mut self, member: &MemberExpr) -> TypeId {
        self.check_enum_self_read(member);
        self.mark_growing(member, false);
        if let Some(ty) = self.global_object_member(member) {
            return ty;
        }
        let object = self.check_expr(&member.obj, None);
        let object = self.read_literals(&member.obj, object);
        let object = self.defined(&member.obj, object);
        let ty = self.member_of(member, object);
        if self.is_endless_mapped(ty) {
            self.report_endless(&[], member.span);
        }
        // A condition may have narrowed this very read (`if (a.b) { a.b }`).
        let narrowed = self.narrowed_path(member).and_then(|symbol| self.narrowed(symbol));
        self.read_as_narrowed(member.span, ty, narrowed)
    }

    /// What `globalThis.name` reads: the global of that name, or TS7017 when the library declares none.
    fn global_object_member(&mut self, member: &MemberExpr) -> Option<TypeId> {
        let (Expr::Ident(object), MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop) else { return None };
        if &*object.sym != "globalThis" || self.lookup("globalThis").is_some() {
            return None;
        }
        let ident = Ident::from(name.clone());
        let known = builtins::global(&mut self.types, &name.sym).or_else(|| self.error_class(&ident));
        if let Some(ty) = known.or_else(|| self.library_value(&name.sym)) {
            return Some(ty);
        }
        if builtins::lib_value(&name.sym) {
            self.report_missing_value(&ident);
        } else if &*name.sym != "globalThis" {
            let message =
                "Element implicitly has an 'any' type because type 'typeof globalThis' has no index signature.";
            self.report_numbered(codes::IMPLICIT_ANY, 7017, name.span, message.to_owned());
        }
        Some(well_known::ERROR)
    }

    /// The property `member` reads from a value of type `object`.
    fn member_of(&mut self, member: &MemberExpr, object: TypeId) -> TypeId {
        match &member.prop {
            MemberProp::Ident(name) => {
                let found = if self.names_const_enum(&member.obj) {
                    self.own_property(object, &name.sym)
                } else {
                    self.property(object, &name.sym)
                };
                if found.is_some() {
                    self.check_access(object, name);
                    self.check_abstract_read(&member.obj, &name.sym, name.span);
                    self.check_field_order(member, name);
                    self.record_method_receiver(member, object, &name.sym);
                }
                found.or_else(|| self.member_of_any_name(object)).unwrap_or_else(|| {
                    self.missing_property(object, &name.sym, name.span);
                    well_known::ERROR
                })
            }
            MemberProp::Computed(computed) => {
                let index = self.check_key(&computed.expr);
                let index = self.as_index(index);
                if let Some(ty) = self.symbol_keyed_member(object, &computed.expr) {
                    return ty;
                }
                // A numeric enum's object takes a member's name or a number (TS7015 for another string).
                if self.numeric_enum_objects.contains(&object)
                    && let Type::StringLiteral(key) = self.types.get(index)
                    && self.own_property(object, &key.clone()).is_none()
                {
                    return self.report_not_number(computed.expr.span());
                }
                if self.misuses_index(object, index, &computed.expr, member.span) {
                    return well_known::ERROR;
                }
                self.check_tuple_indexes(object, index, computed.expr.span());
                if matches!(crate::flow::unparenthesized(&member.obj), Expr::Object(literal) if self.has_known_keys(literal))
                    && let Some(ty) = self.literal_element(object, index, member.span)
                {
                    return ty;
                }
                match self.keyed(object, index, &computed.expr, member.span) {
                    Some(ty) => ty,
                    None => self.indexed(object, index, computed.expr.span()),
                }
            }
            MemberProp::PrivateName(name) => {
                self.check_private_read(object, member, name);
                self.check_private_field_order(member, name);
                self.private_member(object, &name.name, name.span)
            }
        }
    }

    /// TS2493 for an element read past the end of a tuple, at a whole index.
    pub(crate) fn check_tuple_index(&mut self, object: TypeId, position: f64, at: Span) {
        let expanded = self.types.expand(object);
        if let Type::Union(members) = self.types.get(expanded).clone() {
            self.check_union_index(object, &members, position, at);
            return;
        }
        let Type::Tuple { elements, shape, .. } = self.types.get(expanded).clone() else { return };
        let length = elements.len();
        if shape.rest {
            return;
        }
        let past_end = u32::try_from(length).is_ok_and(|n| position >= f64::from(n)) && position.fract() == 0.0;
        if past_end {
            let shown = self.types.display(object);
            let message = format!("Tuple type '{shown}' of length '{length}' has no element at index '{position}'.");
            self.report_official(2493, at, message);
        }
    }

    /// TS2339 for an element past the end of every tuple of a union.
    fn check_union_index(&mut self, object: TypeId, members: &[TypeId], position: f64, at: Span) {
        let members: Vec<TypeId> = members.iter().map(|member| self.types.expand(*member)).collect();
        let is_past = |member: &TypeId| match self.types.get(*member) {
            Type::Tuple { elements, shape, .. } => {
                !shape.rest && u32::try_from(elements.len()).is_ok_and(|n| position >= f64::from(n))
            }
            _ => false,
        };
        if position.fract() == 0.0 && members.iter().all(is_past) {
            let shown = self.types.display(object);
            self.report(codes::NO_PROPERTY, at, format!("Property '{position}' does not exist on type '{shown}'."));
        }
    }

    /// Whether `expr` names a `const` enum.
    fn names_const_enum(&self, expr: &Expr) -> bool {
        let Expr::Ident(ident) = expr else { return false };
        self.lookup(&ident.sym)
            .is_some_and(|index| self.const_enum_names.contains(&(self.symbols[index].file, self.symbols[index].decl)))
    }

    /// The type of a property an object type declares itself, without the members every object has.
    pub(crate) fn own_property(&self, object: TypeId, name: &str) -> Option<TypeId> {
        match self.types.get(object) {
            Type::Object { properties, .. } => properties.iter().find(|p| p.name == name).map(|p| p.ty),
            _ => None,
        }
    }

    /// The type of `object[index]`: an element of a tuple at a literal index, or an array or string element that
    /// may be `undefined` (`noUncheckedIndexedAccess`).
    pub(crate) fn indexed(&mut self, object: TypeId, index: TypeId, at: Span) -> TypeId {
        // A numeric enum's object reads a member's name by its value.
        if self.numeric_enum_objects.contains(&object)
            && matches!(self.types.get(index), Type::Number | Type::NumberLiteral(_))
        {
            return self.types.union(&[well_known::STRING, well_known::UNDEFINED]);
        }
        if let Type::StringLiteral(name) = self.types.get(index).clone()
            && matches!(
                self.types.get(object),
                Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::Template { .. } | Type::StringLiteral(_)
            )
        {
            return self.indexed_by_name(object, &name, at);
        }
        let is_list = matches!(self.types.get(object), Type::Array { .. } | Type::Tuple { .. });
        if matches!(self.types.get(index), Type::String | Type::Template { .. })
            && (is_list || self.types.get(object).is_text())
        {
            return self.report_not_number(at);
        }
        match self.types.get(object).clone() {
            Type::Tuple { elements, shape, .. } => self.indexed_tuple(&elements, shape, index),
            Type::Array { element, .. } => self.types.union(&[element, well_known::UNDEFINED]),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => {
                self.types.union(&[well_known::STRING, well_known::UNDEFINED])
            }
            // A type parameter is indexed as its constraint.
            Type::Param(param) => match self.types.constraint(param) {
                _ if self.types.mentions_param(index) => self.known_indexed(object, index),
                Some(constraint) if constraint != object => self.indexed(constraint, index, at),
                _ => well_known::ERROR,
            },
            Type::Object { .. } | Type::Utility { .. } if self.types.mentions_param(index) => {
                self.known_indexed(object, index)
            }
            Type::Object { properties, .. } => self.indexed_member(object, &properties, index),
            Type::Utility { .. } => {
                let known = self.apparent_utility(object);
                let is_list = matches!(self.types.get(known), Type::Array { .. } | Type::Tuple { .. });
                match self.mapped_at(object, index).filter(|_| !is_list) {
                    Some(ty) => ty,
                    None if known != object => self.indexed(known, index, at),
                    None => well_known::ERROR,
                }
            }
            Type::Intersection(members) => match self.types.constrained(&members) {
                known if known != object => self.indexed(known, index, at),
                _ => well_known::ERROR,
            },
            Type::Union(members) => self.indexed_union(&members, index, at),
            _ => well_known::ERROR,
        }
    }

    /// `tuple[index]`: the element at a literal position, or at each one of a union of them; any element for another
    /// index.
    fn indexed_tuple(&mut self, elements: &[TypeId], shape: TupleShape, index: TypeId) -> TypeId {
        // One literal, or a union of them.
        let mut read = Vec::new();
        for member in self.types.members(index) {
            let Type::NumberLiteral(bits) = self.types.get(member) else { break };
            let bits = *bits;
            let position = |i: usize| u32::try_from(i).is_ok_and(|i| f64::from(i).to_bits() == bits);
            // A whole index past the elements the type names is one of its rest.
            let past = f64::from_bits(bits) >= 0.0 && f64::from_bits(bits).fract() == 0.0;
            let at = (0..elements.len()).find(|i| position(*i)).or_else(|| past.then_some(elements.len()));
            let element = at.and_then(|at| self.tuple_element(elements, shape, at));
            read.push(element.unwrap_or(well_known::UNDEFINED));
        }
        if read.len() == self.types.members(index).len() {
            return self.types.union(&read);
        }
        let union = self.types.union(elements);
        self.types.union(&[union, well_known::UNDEFINED])
    }

    /// `text["length"]`: the member of that name, or the element when the name is a position (`pair["0"]`); TS7015 for
    /// any other name.
    fn indexed_by_name(&mut self, object: TypeId, name: &str, at: Span) -> TypeId {
        if let Some(position) = name.parse::<f64>().ok().filter(|_| crate::enum_constants::is_number_name(name)) {
            let position = self.types.intern(Type::NumberLiteral(position.to_bits()));
            return self.indexed(object, position, at);
        }
        self.property(object, name).unwrap_or_else(|| self.report_not_number(at))
    }

    /// `object[index]` of an object: the property a literal names, or what an index signature gives.
    fn indexed_member(&mut self, object: TypeId, properties: &[Property], index: TypeId) -> TypeId {
        if let Some(name) = self.literal_name(index)
            && let Some(ty) = self.own_property(object, &name)
        {
            let optional = properties.iter().any(|p| p.name == name && p.optional);
            return if optional { self.types.union(&[ty, well_known::UNDEFINED]) } else { ty };
        }
        let found = self.indexed_by_signature(object, index);
        found.map_or(well_known::ERROR, |ty| self.types.union(&[ty, well_known::UNDEFINED]))
    }

    /// The type of the property `name` of a value of type `object`, `None` when it has no such property.
    pub fn property(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let object = self.types.expand(object);
        let declared = self.declared_property(object, name);
        if name == PROTOTYPE && declared == Some(well_known::ERROR) && self.is_object_constructor(object) {
            // `Object` says nothing of its members: those of any object.
            return Some(well_known::NON_PRIMITIVE);
        }
        // A member without a type written has the one its body gives.
        if declared.is_some_and(|ty| !self.has_error(ty)) {
            return declared;
        }
        self.inferred_member(object, name).or_else(|| self.type_late_property(object, name)).or(declared)
    }

    /// Whether `ty`, without its name, is the type of the global `Object`.
    fn is_object_constructor(&mut self, ty: TypeId) -> bool {
        self.library_value("Object").is_some_and(|constructor| self.types.expand(constructor) == ty)
    }

    /// The member `name` of the interface `interface` of the library.
    fn library_member(&mut self, interface: &str, name: &str) -> Option<TypeId> {
        let interface = self.library_type(interface)?;
        self.own_property(interface, name)
    }

    /// The member `name` that every function has, when a type with `properties` and `calls` is one: a value that only
    /// `new` calls is a function too.
    fn member_of_function(&mut self, (properties, calls): (&[Property], &[Signature]), name: &str) -> Option<TypeId> {
        let is_function = !calls.is_empty() || properties.iter().any(|p| is_construct_key(&p.name));
        if is_function { self.types.function_member(calls, name) } else { None }
    }

    /// The same as the type of `object` says it.
    pub(crate) fn declared_property(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        match self.types.get(object).clone() {
            // A member of `unknown` is `strict::unknown-use` (the official TS18046), reported at the value.
            Type::Error | Type::Unknown => Some(well_known::ERROR),
            Type::Union(members) => {
                let mut found = Vec::new();
                for member in members {
                    found.push(self.property(member, name)?);
                }
                Some(self.types.union(&found))
            }
            Type::Object { properties, calls } => {
                let own = properties
                    .iter()
                    .find(|p| p.name == name)
                    .map(|p| if p.optional { self.types.union(&[p.ty, well_known::UNDEFINED]) } else { p.ty });
                own.or_else(|| self.index_member(&properties, name))
                    .or_else(|| self.member_of_function((&properties, &calls), name))
                    .or_else(|| builtins::object_member(&mut self.types, name))
            }
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => {
                let string = self.library_type("String")?;
                self.own_property(string, name).or_else(|| builtins::object_member(&mut self.types, name))
            }
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) if name == LOCALE_TEXT => {
                self.library_member("Number", name)
            }
            Type::BigInt | Type::BigIntLiteral(_) if name == LOCALE_TEXT => self.library_member("BigInt", name),
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) => builtins::number_member(&mut self.types, name),
            Type::BigInt | Type::BigIntLiteral(_) => builtins::bigint_member(&mut self.types, name),
            Type::Boolean | Type::BooleanLiteral(_) => builtins::boolean_member(&mut self.types, name),
            // A member of an enum has the members of its value.
            Type::EnumMember { value, .. } => self.property(value, name),
            Type::Symbol => builtins::symbol_member(&mut self.types, name),
            Type::Array { element, readonly } => self.list_member((element, readonly), object, name),
            Type::NonPrimitive => builtins::object_member(&mut self.types, name),
            // A class value is a function: it has its statics, and the members of a function and of any object.
            Type::Class(id) => self
                .static_member(id, name)
                .or_else(|| if name == "prototype" { Some(self.classes[id as usize].instance) } else { None })
                .or_else(|| self.types.function_member(&[], name))
                .or_else(|| builtins::object_member(&mut self.types, name)),
            Type::Intersection(members) => self.intersection_property(object, &members, name),
            // A member of a type parameter is a member of its constraint.
            Type::Param(param) => self.constraint_member(param, object, name),
            // A member of a utility over type parameters is a member of the utility over their constraints.
            Type::Utility { .. } => self.waiting_member(object, name),
            Type::Tuple { elements, shape, .. } if name == "length" => {
                Some(self.types.tuple_length(elements.len(), shape))
            }
            Type::Tuple { elements, readonly, .. } => {
                let element = self.types.union(&elements);
                self.tuple_member(object, (element, readonly), name)
            }
            _ => None,
        }
    }

    /// The member `name` of a value of a type parameter, read from its constraint.
    fn constraint_member(&mut self, param: u32, object: TypeId, name: &str) -> Option<TypeId> {
        let mut constraint = self.types.constraint(param)?;
        // `U extends T` with `T extends C`: `this` in the members of `C` is `U`.
        while let Type::Param(outer) = *self.types.get(constraint) {
            constraint = self.types.constraint(outer)?;
        }
        match self.types.get(constraint).clone() {
            Type::Array { element, readonly } => self.list_member((element, readonly), object, name),
            Type::Tuple { elements, readonly, .. } if name != "length" => {
                let element = self.types.union(&elements);
                self.list_member((element, readonly), object, name)
            }
            _ => {
                let seen = self.seen_from(constraint, object);
                self.property(seen, name)
            }
        }
    }

    /// What the index signature of an object that takes `name`, a property it does not declare, gives it, `undefined`
    /// included.
    fn index_member(&mut self, properties: &[Property], name: &str) -> Option<TypeId> {
        if crate::intern::is_signature_key(name) {
            return None;
        }
        let index = self.types.index_for(properties, name)?.ty;
        Some(self.types.union(&[index, well_known::UNDEFINED]))
    }

    pub(crate) fn missing_property(&mut self, object: TypeId, name: &str, at: Span) {
        let object = self.receiver(object);
        let names: Vec<String> = match self.types.get(object) {
            Type::Object { properties, .. } => properties
                .iter()
                .filter(|p| !crate::intern::is_signature_key(&p.name))
                .map(|p| p.name.clone())
                .collect(),
            text if text.is_text() => builtins::STRING_MEMBERS.iter().map(|m| (*m).to_owned()).collect(),
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) => {
                builtins::NUMBER_MEMBERS.iter().map(|m| (*m).to_owned()).collect()
            }
            Type::Array { readonly: true, .. } | Type::Tuple { readonly: true, .. } => {
                builtins::READONLY_ARRAY_MEMBERS.iter().map(|m| (*m).to_owned()).collect()
            }
            Type::Array { .. } | Type::Tuple { .. } => builtins::READONLY_ARRAY_MEMBERS
                .iter()
                .chain(builtins::MUTATING_ARRAY_MEMBERS)
                .map(|m| (*m).to_owned())
                .collect(),
            _ => Vec::new(),
        };
        let shown = self.types.display(object);
        if let Some(text) = crate::annex_b::undeclared(shown == "Date", name) {
            return self.report_labelled(crate::annex_b::ANNEX_B, 2339, at, text);
        }
        if let Some(version) = crate::library::added_later(&shown, name) {
            let message = format!(
                "Property '{name}' does not exist on type '{shown}'. Do you need to change your target library? Try changing the 'lib' compiler option to '{version}' or later."
            );
            self.report_numbered(codes::NO_PROPERTY, 2550, at, message);
            return;
        }
        // An instance read for a static of its class.
        let public = !name.starts_with('#');
        let class = self
            .classes
            .iter()
            .filter(|_| public)
            .find(|c| c.instance == object && c.statics.iter().any(|p| p.name == name));
        if let Some(class) = class {
            let message = format!(
                "Property '{name}' does not exist on type '{shown}'. Did you mean to access the static member '{}.{name}' instead?",
                class.name
            );
            return self.report_numbered(codes::NO_PROPERTY, 2576, at, message);
        }
        let message = match suggestion(name, names.iter().map(String::as_str)) {
            Some(close) => format!("Property '{name}' does not exist on type '{shown}'. Did you mean '{close}'?"),
            None => format!("Property '{name}' does not exist on type '{shown}'."),
        };
        self.report(codes::NO_PROPERTY, at, message);
    }

    /// `ty` without `undefined`, reporting `type::possibly-undefined` at `expr` when it had it: TS18048 with the
    /// expression's name for a name or a property read, TS2532 otherwise.
    pub(crate) fn defined(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        let members = self.types.members(ty);
        // What a type parameter may hold and is `null` or `undefined` too, `T & null`, counts as them.
        let is = |types: &Interner, member: TypeId, value| types.conjuncts(member).contains(&value);
        let null = members.iter().any(|m| is(&self.types, *m, well_known::NULL));
        let undefined = members.iter().any(|m| is(&self.types, *m, well_known::UNDEFINED));
        if !null && !undefined {
            return self.known(expr, ty);
        }
        let nullish = |m: &TypeId| is(&self.types, *m, well_known::NULL) || is(&self.types, *m, well_known::UNDEFINED);
        let rest: Vec<TypeId> = members.into_iter().filter(|m| !nullish(m)).collect();
        let rest = self.types.union(&rest);
        let rest = if rest == well_known::NEVER { well_known::ERROR } else { rest };
        // The literal itself cannot be used (TS18050); a name or an expression may be null or undefined.
        let literal = match strip_parens(expr) {
            Expr::Lit(Lit::Null(_)) => Some("null"),
            // By its name, as the official compiler checks it, even where a parameter takes that name.
            Expr::Ident(ident) if &*ident.sym == "undefined" => Some("undefined"),
            _ => None,
        };
        let code = if null && !undefined { codes::POSSIBLY_NULL } else { codes::POSSIBLY_UNDEFINED };
        if let Some(value) = literal {
            let message = format!("The value '{value}' cannot be used here.");
            self.report_numbered(code, 18050, expr.span(), message);
            return rest;
        }
        let (what, named, unnamed) = match (null, undefined) {
            (true, false) => ("'null'", 18047, 2531),
            (false, true) => ("'undefined'", 18048, 2532),
            _ => ("'null' or 'undefined'", 18049, 2533),
        };
        let (official, message) = match entity_name(expr) {
            Some(name) => (named, format!("'{name}' is possibly {what}.")),
            None => (unnamed, format!("Object is possibly {what}.")),
        };
        self.report_numbered(code, official, expr.span(), message);
        rest
    }

    /// An expression in a place the official compiler gives a contextual type rt does not describe, such as the
    /// argument of `import()` or a decorator: a `yield` there has a type to take (no TS7057).
    pub(crate) fn check_in_context(&mut self, expr: &Expr) -> TypeId {
        match expr {
            Expr::Paren(paren) => {
                let ty = self.check_in_context(&paren.expr);
                self.ir.expression(self.file, expr, ty);
                ty
            }
            Expr::Yield(value) => {
                let ty = self.yield_expr(value, Some(well_known::ERROR));
                self.ir.expression(self.file, expr, ty);
                ty
            }
            _ => self.check_expr(expr, None),
        }
    }

    /// The arguments of a call that has no signature to fit them to, checked as expressions.
    pub(crate) fn check_args_alone(&mut self, args: &[rtc_swc::ast::ExprOrSpread]) {
        for arg in args {
            self.check_expr(&arg.expr, None);
        }
    }

    /// The signature the call `span` of a generic function uses, with its type arguments recorded.
    fn generic_call(
        &mut self,
        span: Span,
        callee: &Expr,
        signature: &Signature,
        given: &[TypeId],
        args: &[rtc_swc::ast::ExprOrSpread],
    ) -> Signature {
        self.declared.call_receiver = signature.this.map(|_| self.given_receiver(callee));
        let instantiated = self.instantiate_at_call(signature, given, args);
        self.declared.call_receiver = None;
        self.record_type_arguments(span);
        let arguments = std::mem::take(&mut self.last_type_arguments);
        self.record_instantiation(callee, span, arguments, !given.is_empty());
        instantiated
    }

    /// TS2349 for a call of a `callee` without call signatures, at its name when it is a member; TS6234 when it is an
    /// accessor called without arguments, which was meant to be read.
    fn report_not_callable(&mut self, callee: &Expr, ty: TypeId, is_bare: bool) {
        if self.report_missing_callee(callee, ty) {
            return;
        }
        let shown = self.types.display(ty);
        let member = match callee {
            Expr::Member(member) => Some(member),
            Expr::OptChain(chain) => match chain.base.as_ref() {
                rtc_swc::ast::OptChainBase::Member(member) => Some(member),
                rtc_swc::ast::OptChainBase::Call(_) => None,
            },
            _ => None,
        };
        let name = member.and_then(|member| match &member.prop {
            MemberProp::Ident(name) => Some((member, name)),
            _ => None,
        });
        let at = name.map_or_else(|| callee.span(), |(_, name)| name.span);
        let object = name.and_then(|(member, _)| self.ir.type_of(self.file, &member.obj));
        let is_accessor = is_bare
            && object.zip(name).is_some_and(|(object, (_, name))| {
                let object = self.receiver(object);
                // A method can be called: what cannot, on a prototype, is what a getter gives.
                self.property_info(object, &name.sym).is_some_and(|property| property.place == Place::Prototype)
            });
        if is_accessor {
            let message = format!(
                "This expression is not callable because it is a 'get' accessor. Did you mean to use it without '()'?\n  Type '{shown}' has no call signatures."
            );
            self.report_numbered(codes::NOT_CALLABLE, 6234, at, message);
        } else {
            let message = format!("This expression is not callable.\n  Type '{shown}' has no call signatures.");
            self.report(codes::NOT_CALLABLE, at, message);
        }
    }

    /// TS2721, TS2722 or TS2723 for a call of a function that may be `null` or `undefined`, an optional method for one;
    /// false when `ty` is not one.
    fn report_missing_callee(&mut self, callee: &Expr, ty: TypeId) -> bool {
        let members = self.types.members(ty);
        let (missing, present): (Vec<TypeId>, Vec<TypeId>) =
            members.into_iter().partition(|m| [well_known::NULL, well_known::UNDEFINED].contains(m));
        let present = self.types.union(&present);
        if missing.is_empty() || present != well_known::NEVER && self.first_signature(present).is_none() {
            return false;
        }
        let (code, official, shown) = match missing.as_slice() {
            [well_known::NULL] => (codes::POSSIBLY_NULL, 2721, "'null'"),
            [well_known::UNDEFINED] => (codes::POSSIBLY_UNDEFINED, 2722, "'undefined'"),
            _ => (codes::POSSIBLY_UNDEFINED, 2723, "'null' or 'undefined'"),
        };
        let message = format!("Cannot invoke an object which is possibly {shown}.");
        self.report_numbered(code, official, callee.span(), message);
        true
    }

    /// The first signature of a callee of type `callee_type`, or nothing when it has none or no call may be of it, which
    /// is reported.
    fn called_signature(
        &mut self,
        callee: &Expr,
        callee_type: TypeId,
        args: &[rtc_swc::ast::ExprOrSpread],
    ) -> Option<Signature> {
        let Some(signature) = self.first_signature(callee_type) else {
            self.report_not_callable(callee, callee_type, args.is_empty());
            return None;
        };
        if self.is_sql_concatenation(&signature, callee) {
            (self.call_expected, self.call_type_args_span) = (None, None);
            self.call_type_args.clear();
            self.check_args_alone(args);
            return None;
        }
        Some(signature)
    }

    /// A call of a callee of type `callee_type`.
    pub(crate) fn call_type(
        &mut self,
        span: Span,
        callee: &Expr,
        callee_type: TypeId,
        args: &[rtc_swc::ast::ExprOrSpread],
    ) -> TypeId {
        let own = self.returns_itself(callee_type, span);
        let callee_type = self.needs_callee(callee_type);
        let callee_type = self.known(callee, callee_type);
        if own || callee_type == well_known::ERROR {
            self.check_args_alone(args);
            return if own { well_known::NEVER } else { well_known::ERROR };
        }
        let callee_type = self.member_of_arrays(callee, callee_type);
        let Some(signature) = self.called_signature(callee, callee_type, args) else { return well_known::ERROR };
        let apparent = self.apparent_callee(callee_type);
        if let Type::Object { calls, .. } = self.types.get(apparent)
            && calls.len() > 1
        {
            let calls = calls.clone();
            let given = self.overloaded_call((span, called_at(callee, span)), &calls, args);
            if let Some(chosen) = self.ir.overload_at(self.file, span).and_then(|index| calls.get(index)) {
                self.check_receiver(chosen, callee, span);
            }
            return given;
        }
        let expanded = self.types.expand(callee_type);
        let resolved = match self.types.get(expanded) {
            Type::Union(_) => crate::ir::Callee::Union { signature: apparent },
            _ => self.resolved_callee(callee),
        };
        self.ir.call(self.file, span, resolved);
        let given = std::mem::take(&mut self.call_type_args);
        let return_context = self.call_expected.take();
        if let Some(at) = self.call_type_args_span.take()
            && !self.type_argument_count_fits(&signature.type_params, given.len(), at)
        {
            return self.miscounted_call(&signature, &given, args);
        }
        let inferring: Vec<bool> = signature.params.iter().map(|p| self.is_bare_parameter(p.ty)).collect();
        let is_generic = !signature.type_params.is_empty();
        let signature = if signature.type_params.is_empty() {
            signature
        } else {
            self.call_expected = return_context;
            self.generic_call(span, callee, &signature, &given, args)
        };
        self.check_receiver(&signature, callee, span);
        if is_generic && self.misses_arguments((span, callee), &signature, args) {
            // Inference has checked them.
            return signature.ret;
        }
        self.fit_arguments((span, callee), &signature, args, &inferring)
    }

    /// The result of a call through `signature`, its arguments checked against the parameters.
    fn fit_arguments(
        &mut self,
        (span, callee): (Span, &Expr),
        signature: &Signature,
        args: &[rtc_swc::ast::ExprOrSpread],
        inferring: &[bool],
    ) -> TypeId {
        let signature = &self.types.spread_params(signature);
        if signature.params.iter().any(|param| self.is_endless_mapped(param.ty)) {
            self.report_endless(&[], span);
            self.check_args_alone(args);
            return signature.ret;
        }
        let spreads_rest = signature.params.last().is_some_and(|last| last.rest && self.takes_by_place(last.ty));
        if spreads_rest || args.iter().any(|a| a.spread.is_some()) {
            return self.spread_call(called_at(callee, span), signature, args);
        }
        if self.misses_arguments((span, callee), signature, args) {
            self.check_args_alone(args);
            return signature.ret;
        }
        self.check_arguments(signature, args, inferring);
        signature.ret
    }

    /// Whether a call passes fewer arguments than `signature` takes, or more, which it reports.
    fn misses_arguments(
        &mut self,
        (span, callee): (Span, &Expr),
        signature: &Signature,
        args: &[rtc_swc::ast::ExprOrSpread],
    ) -> bool {
        let signature = self.types.spread_params(signature);
        let (min, max) = (self.types.least_arguments(&signature), signature.max_args());
        let fits = args.len() >= min && max.is_none_or(|max| args.len() <= max);
        if fits || args.iter().any(|a| a.spread.is_some()) {
            return false;
        }
        self.report_arity(called_at(callee, span), args, min, max);
        true
    }

    /// What a call of `callee`, with one signature, calls: a declared function, a method of its receiver, or a value.
    fn resolved_callee(&self, callee: &Expr) -> crate::ir::Callee {
        match callee {
            Expr::Paren(paren) => self.resolved_callee(&paren.expr),
            Expr::TsInstantiation(value) => self.resolved_callee(&value.expr),
            Expr::Ident(ident) => match self.lookup(&ident.sym) {
                Some(index) => {
                    let target = self.symbols[index].alias.unwrap_or(index);
                    if self.symbols[target].kind == SymbolKind::Function {
                        crate::ir::Callee::Function(target)
                    } else {
                        crate::ir::Callee::Closure
                    }
                }
                None => crate::ir::Callee::Closure,
            },
            Expr::Member(member) => crate::ir::Callee::Method {
                receiver: self.ir.type_of(self.file, &member.obj).unwrap_or(well_known::ERROR),
            },
            _ => crate::ir::Callee::Closure,
        }
    }

    /// What an argument for a parameter may be: its type, and `undefined` when the parameter is optional.
    pub(crate) fn argument_type(&mut self, param: &crate::intern::Parameter) -> TypeId {
        if param.optional { self.types.union(&[param.ty, well_known::UNDEFINED]) } else { param.ty }
    }

    /// The arguments of a call against the parameters of its signature: the official compiler reports the first
    /// argument that does not fit, and checks the others as expressions.
    pub(crate) fn check_arguments(
        &mut self,
        signature: &Signature,
        args: &[rtc_swc::ast::ExprOrSpread],
        inferring: &[bool],
    ) {
        let inferred = if inferring.contains(&true) { self.inferred_lost() } else { None };
        let mut failed = false;
        for (i, arg) in args.iter().enumerate() {
            let param = signature.params.get(i).or_else(|| signature.params.last());
            let target = match param {
                Some(p) if p.rest => self.element_of(p.ty),
                Some(p) => self.argument_type(p),
                None => well_known::ERROR,
            };
            if failed {
                self.check_expr(&arg.expr, Some(target));
                continue;
            }
            let before = self.diagnostics.len();
            if inferring.get(i).copied().unwrap_or(false) {
                let ty = self.check_expr(&arg.expr, Some(target));
                if self.told_by_others(&arg.expr, ty, target) {
                    self.check_against(&arg.expr, target, arg.expr.span(), true);
                } else if self.assignable(ty, target) {
                    self.record_any(&arg.expr, ty, target);
                } else {
                    self.report_misfit(&arg.expr, ty, target, arg.expr.span(), true);
                }
            } else {
                self.check_against(&arg.expr, target, arg.expr.span(), true);
            }
            failed = self.diagnostics[before..].iter().any(|d| d.code == codes::NOT_ASSIGNABLE);
            self.pass_declared(&arg.expr, target);
        }
        if let Some(lost) = inferred {
            self.record_inferred(args, lost);
        }
    }

    /// Whether a parameter's declared type is a bare type parameter: its argument infers it, and the official compiler
    /// checks it without looking for excess properties.
    pub(crate) fn is_bare_parameter(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Param(_))
    }

    /// The first argument that does not fit its parameter of `signature`, with its type and the parameter's.
    pub(crate) fn first_misfit(
        &mut self,
        signature: &Signature,
        arg_types: &[TypeId],
    ) -> Option<(usize, TypeId, TypeId)> {
        self.misfit_by(signature, arg_types, Self::assignable)
    }

    /// The first argument that `fits` says that does not fit its parameter of `signature`.
    pub(crate) fn misfit_by(
        &mut self,
        signature: &Signature,
        arg_types: &[TypeId],
        fits: fn(&mut Self, TypeId, TypeId) -> bool,
    ) -> Option<(usize, TypeId, TypeId)> {
        let signature = self.types.spread_params(signature);
        arg_types.iter().enumerate().find_map(|(i, ty)| {
            let param = signature.params.get(i).or_else(|| signature.params.last().filter(|p| p.rest))?;
            let target = if param.rest { self.element_of(param.ty) } else { self.argument_type(param) };
            (!fits(self, *ty, target)).then_some((i, *ty, target))
        })
    }

    /// `type::wrong-arity`: TS2554 with the count or the range the call takes, TS2555 with the least when a rest
    /// parameter takes any more; at the call, or the member it calls, for too few, at the first argument too many.
    pub(crate) fn report_arity(
        &mut self,
        span: Span,
        args: &[rtc_swc::ast::ExprOrSpread],
        min: usize,
        max: Option<usize>,
    ) {
        let got = args.len();
        let at = if got < min { span } else { args[max.unwrap_or(min)].expr.span() };
        self.report_count(at, got, min, max);
    }

    /// TS2554, or TS2555 for a function without a most, at a call with `got` arguments.
    pub(crate) fn report_count(&mut self, at: Span, got: usize, min: usize, max: Option<usize>) {
        let (official, expected) = match max {
            None => (2555, format!("at least {min}")),
            Some(max) if max != min => (2554, format!("{min}-{max}")),
            Some(_) => (2554, min.to_string()),
        };
        let message = format!("Expected {expected} arguments, but got {got}.");
        self.report_numbered(codes::WRONG_ARITY, official, at, message);
    }

    /// Checks that `expr` fits `target`. An object or array literal is checked part by part, so an error sits on the
    /// property or the element that does not fit; any other expression reports `type::not-assignable` at `at`
    /// (TS2345 for an argument, TS2322 otherwise).
    pub fn check_against(&mut self, expr: &Expr, target: TypeId, at: Span, argument: bool) -> TypeId {
        // The context keeps the name of a generic type, whose arguments inference reads; a union, its members.
        let named = target;
        let target = self.types.expand(target);
        let target = self.put_together(target);
        let context = if matches!(self.types.get(target), Type::Union(_)) { target } else { named };
        if let Expr::Object(object) = expr {
            self.ir.context(self.file, object.span, context);
            if let Some((name, key)) = self.mapped_excess(object, target) {
                self.report_excess(&name, key, target);
                return target;
            }
        }
        match (expr, self.types.get(target).clone()) {
            (Expr::Paren(paren), _) => {
                let ty = self.check_against(&paren.expr, target, at, argument);
                self.ir.expression(self.file, expr, ty);
                return ty;
            }
            (Expr::Object(object), Type::Union(members)) if !members.contains(&well_known::NON_PRIMITIVE) => {
                let reported = self.diagnostics.len();
                if let Some(member) = self.against_union(expr, object, (target, &members), at, argument) {
                    // One that does not fit is of no member.
                    return if self.diagnostics.len() == reported { member } else { target };
                }
            }
            // Any object fits `{}`, whatever its properties.
            (Expr::Object(object), Type::Object { properties, calls })
                if calls.is_empty() && !properties.is_empty() =>
            {
                let reported = self.diagnostics.len();
                self.elaborate_object(object, &properties, target, at);
                if self.diagnostics.len() == reported {
                    self.check_spreads((expr, object), target, at, argument);
                }
                let methods = self.check_methods(object, target, Some(target));
                self.check_method_returns(&methods, &properties);
                let is_numbered = properties.iter().any(|p| p.name == crate::intern::NUMBER_INDEX_KEY);
                if is_numbered && self.diagnostics.len() == reported {
                    // The type names none of the places that the literal gives a value: it has its own fields.
                    self.check_expr(expr, Some(context));
                } else {
                    self.pass_declared_parts(object, &properties);
                    self.ir.expression(self.file, expr, target);
                }
                return target;
            }
            (Expr::Array(array), _) => {
                if let Some(ty) = self.array_against(expr, array, target, at, argument) {
                    return ty;
                }
            }
            _ => {}
        }
        self.check_whole(expr, target, context, at, argument)
    }

    /// [`Self::check_against`] for an expression checked as a whole.
    fn check_whole(&mut self, expr: &Expr, target: TypeId, context: TypeId, at: Span, argument: bool) -> TypeId {
        let ty = self.check_expr(expr, Some(context));
        if let Expr::Object(object) = expr
            && self.excess_in_union(object, target)
        {
            return ty;
        }
        if self.assignable(ty, target) {
            self.record_function_value(expr, ty, target);
            self.record_any(expr, ty, target);
            self.record_iterated_tuples(expr, target);
            return ty;
        }
        // The part that gives an assignment or a sequence its value explains the error.
        if let Some(given) = given_part(expr) {
            return self.check_against(given, target, at, argument);
        }
        let in_union = matches!(expr, Expr::Object(object) if self.elaborate_in_union(object, ty, target));
        if !in_union {
            self.report_misfit(expr, ty, target, at, argument);
        }
        ty
    }

    /// Checks an object literal against the one member of a union it can be: the one its discriminant selects, or the
    /// only object type among primitives (`Props | number`), its excess properties included. Gives that member.
    fn against_union(
        &mut self,
        expr: &Expr,
        object: &ObjectLit,
        (target, members): (TypeId, &[TypeId]),
        at: Span,
        argument: bool,
    ) -> Option<TypeId> {
        if let Some(member) = self.against_discriminated(expr, object, target, at, argument) {
            return Some(member);
        }
        let expanded: Vec<TypeId> = members.iter().map(|m| self.types.expand(*m)).collect();
        let mut objects = expanded
            .into_iter()
            .filter(|m| matches!(self.types.get(*m), Type::Object { .. }) && !self.is_array_like(*m));
        let only = objects.next().filter(|_| objects.next().is_none())?;
        self.declared.union_context = Some(target);
        self.check_against(expr, only, at, argument);
        self.declared.union_context = None;
        Some(only)
    }

    /// The error of a value that does not fit `target`: at each part that explains it, or at `at`.
    pub(crate) fn report_misfit(&mut self, expr: &Expr, ty: TypeId, target: TypeId, at: Span, argument: bool) {
        let parts = self.misfits(expr, ty, target);
        if parts.is_empty() {
            self.report_not_fitting(ty, target, at, argument);
        }
        for (source, wanted, place) in parts {
            self.report_not_fitting(source, wanted, place, false);
        }
    }

    /// `type::not-assignable` for `ty` where `target` is expected: TS4104 for a readonly array where a mutable one is
    /// expected, TS2820 for a string literal close to one of the union the target is, TS2322 or TS2345 otherwise.
    pub(crate) fn report_not_fitting(&mut self, ty: TypeId, target: TypeId, at: Span, argument: bool) {
        if self.report_narrowing(ty, target, at) || self.report_unknown_href(ty, target, at) {
            return;
        }
        if !argument && self.only_readonly_differs(ty, target) {
            let (s, t) = (self.types.display(ty), self.types.display(target));
            let message = format!("The type '{s}' is 'readonly' and cannot be assigned to the mutable type '{t}'.");
            self.report_numbered(codes::NOT_ASSIGNABLE, 4104, at, message);
            return;
        }
        if let Some(message) = self.nothing_in_common(ty, target) {
            self.report_numbered(codes::NOT_ASSIGNABLE, 2559, at, message);
            return;
        }
        let message = self.not_assignable(ty, target, argument);
        match self.literal_suggestion(ty, target).filter(|_| !argument) {
            Some(close) => {
                let message = format!("{message} Did you mean '\"{close}\"'?");
                self.report_numbered(codes::NOT_ASSIGNABLE, 2820, at, message);
            }
            None => self.report(codes::NOT_ASSIGNABLE, at, message),
        }
    }

    /// Whether `source` is a readonly array or tuple and `target` a mutable one (TS4104): the official compiler
    /// checks the `readonly` mark before the elements.
    fn only_readonly_differs(&self, source: TypeId, target: TypeId) -> bool {
        matches!(self.types.get(source), Type::Array { readonly: true, .. } | Type::Tuple { readonly: true, .. })
            && matches!(
                self.types.get(target),
                Type::Array { readonly: false, .. } | Type::Tuple { readonly: false, .. }
            )
    }

    /// The string literal of `target` spelled closest to the string literal `source`, when one is close enough.
    fn literal_suggestion(&self, source: TypeId, target: TypeId) -> Option<String> {
        let Type::StringLiteral(text) = self.types.get(source) else { return None };
        let mut members = self.types.members(target);
        members.retain(|m| *m != well_known::UNDEFINED && *m != well_known::NULL);
        // Only a union has a member to suggest: one literal alone is what the message already names.
        if members.len() < 2 {
            return None;
        }
        let mut candidates: Vec<&str> = members
            .iter()
            .filter_map(|m| match self.types.get(*m) {
                Type::StringLiteral(candidate) => Some(candidate.as_str()),
                _ => None,
            })
            .collect();
        candidates.sort_unstable();
        suggestion(text, candidates).map(str::to_owned)
    }

    /// The message of `type::not-assignable` for `source` where `target` is expected. As in the official compiler,
    /// a literal source shows as its primitive when the target cannot hold a literal: `Type 'number' is not
    /// assignable to type 'string'`, but `Type '3' is not assignable to type '1 | 2'`.
    pub fn not_assignable(&mut self, source: TypeId, target: TypeId, argument: bool) -> String {
        if let Some(message) = self.excessive_comparison(source, target) {
            return message;
        }
        let target = self.shown_target(source, target);
        let shown_source = if holds_literals(&self.types, target) { source } else { self.types.widen(source) };
        let (source, wanted) = (self.types.display(shown_source), self.types.display(target));
        if argument {
            format!("Argument of type '{source}' is not assignable to parameter of type '{wanted}'.")
        } else {
            format!("Type '{source}' is not assignable to type '{wanted}'.")
        }
    }

    /// The target a message names: `null` and `undefined` are left out for a source that is neither, when one type is left.
    fn shown_target(&mut self, source: TypeId, target: TypeId) -> TypeId {
        let nullish = [well_known::NULL, well_known::UNDEFINED];
        let expanded = self.types.expand(source);
        let open = nullish.contains(&source) || matches!(self.types.get(expanded), Type::Union(_) | Type::Param(_));
        if open || matches!(self.types.get(expanded), Type::Void | Type::Unknown | Type::Error | Type::Never) {
            return target;
        }
        let kept: Vec<TypeId> = self.types.members(target).into_iter().filter(|m| !nullish.contains(m)).collect();
        match kept.as_slice() {
            [only] if *only != well_known::BOOLEAN => *only,
            _ => target,
        }
    }

    /// The names of the properties a spread brings, reported at those of `written` that they replace; `None` when rt does
    /// not know the shape of what it spreads.
    fn spread_names(
        &mut self,
        expr: &Expr,
        target: TypeId,
        written: &mut BTreeMap<String, Span>,
    ) -> Option<Vec<String>> {
        let ty = self.check_expr(expr, Some(target));
        let ty = self.receiver(ty);
        self.report_replaced(written, ty);
        let copied = self.copied_properties(ty, true)?;
        Some(copied.into_iter().map(|property| property.name).collect())
    }

    /// The name, the key's span and what an object literal's property gives; `None` for `{ a = 1 }`, valid only as
    /// a destructuring target, which the parser reports.
    fn supplied<'p>(&mut self, prop: &'p Prop) -> Option<(Option<String>, Span, Supplied<'p>)> {
        Some(match prop {
            Prop::KeyValue(kv) => {
                let name = self.literal_key_name(&kv.key, true);
                let computed =
                    prop_name(&kv.key).is_none() && !matches!(kv.value.as_ref(), Expr::Object(_) | Expr::Array(_));
                let value = kv.value.as_ref();
                let value = if computed { Supplied::Computed(value) } else { Supplied::Value(value) };
                (name, kv.key.span(), value)
            }
            Prop::Shorthand(ident) => (Some(ident.sym.to_string()), ident.span, Supplied::Shorthand),
            Prop::Method(method) => {
                let ty = self.declared_signature(&method.function);
                (self.literal_key_name(&method.key, true), method.key.span(), Supplied::Typed(ty))
            }
            // An accessor supplies its property: a getter with its declared type, a setter with any.
            Prop::Getter(getter) => {
                let ty = getter.function.return_type.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
                (prop_name(&getter.key), getter.key.span(), Supplied::Typed(ty))
            }
            Prop::Setter(setter) => (prop_name(&setter.key), setter.key.span(), Supplied::Typed(well_known::ERROR)),
            Prop::Assign(_) => return None,
        })
    }

    fn elaborate_object(&mut self, object: &ObjectLit, properties: &[Property], target: TypeId, at: Span) {
        let mut seen = Vec::new();
        // The properties a spread brings count as given; a spread whose shape rt does not know gives any.
        let mut spread_names: Vec<String> = Vec::new();
        let mut open = false;
        let union = self.declared.union_context.take();
        let mut keys = crate::literal_keys::WrittenKeys::default();
        let mut overwritten: Vec<(String, Span)> = Vec::new();
        let mut excess: Option<(String, Span)> = None;
        let mut misfits = false;
        for (position, prop) in object.props.iter().enumerate() {
            let prop = match prop {
                PropOrSpread::Spread(spread) => {
                    match self.spread_names(&spread.expr, target, &mut keys.values) {
                        Some(names) => spread_names.extend(names),
                        None => open = true,
                    }
                    continue;
                }
                PropOrSpread::Prop(prop) => prop,
            };
            let Some((Some(name), key_span, value)) = self.supplied(prop) else {
                // A key whose value is not known may name any property.
                open |= self.elaborate_index(prop, properties, target, at);
                continue;
            };
            self.duplicate_key(prop, &mut keys);
            // The last property of a name is the one the literal has: only its value is held against the target.
            if is_overwritten(&name, prop, &object.props[position + 1..]) {
                self.check_overwritten(value, properties, &name);
                overwritten.push((name.clone(), key_span));
                seen.push(name);
                continue;
            }
            if !self.lacks_context(union, &name, value) {
                let reported = self.diagnostics.len();
                if self.elaborate_property(&name, key_span, value, properties) {
                    misfits |= self.has_misfit(reported, key_span, value);
                    self.repeat_misfit(reported, key_span, overwritten.iter().filter(|(key, _)| *key == name));
                } else {
                    excess.get_or_insert((name.clone(), key_span));
                }
            }
            seen.push(name);
        }
        if let Some((name, key)) = excess {
            if !misfits {
                self.report_excess(&name, key, target);
            }
            return;
        }
        if !open {
            self.report_missing_property(properties, (seen, spread_names), target, at);
        }
    }

    /// Whether the value of property `name` is a function the members of `union` give no context, not even the one object
    /// among them: it is then checked without one.
    fn lacks_context(&mut self, union: Option<TypeId>, name: &str, value: Supplied<'_>) -> bool {
        if let (Some(union), Supplied::Value(part)) = (union, value)
            && crate::overloads::needs_context(part)
            && let Some(given) = self.contextual_property(union, name)
            && self.contextual_signature(given, written_parameters(part)).is_none()
        {
            self.check_expr(part, None);
            return true;
        }
        false
    }

    /// Whether what was reported from `reported` on says that the property at `key`, whose value is `value`, does not fit:
    /// an error in the body of a function is its own.
    fn has_misfit(&self, reported: usize, key: Span, value: Supplied<'_>) -> bool {
        let has_body = match value {
            Supplied::Value(Expr::Arrow(arrow)) => matches!(*arrow.body, ArrowFunctionBody::FunctionBody(_)),
            Supplied::Value(Expr::Fn(_)) => true,
            _ => false,
        };
        self.diagnostics[reported..].iter().any(|error| {
            [codes::NOT_ASSIGNABLE, codes::EXCESS_PROPERTY].contains(&error.code)
                && (!has_body || error.start == crate::binder::offset(key.lo))
        })
    }

    /// TS2353 at the first property of a literal, called `name`, that `target` does not know.
    pub(crate) fn report_excess(&mut self, name: &str, key: Span, target: TypeId) {
        let shown = self.types.display(target);
        let message =
            format!("Object literal may only specify known properties, and '{name}' does not exist in type '{shown}'.");
        self.report(codes::EXCESS_PROPERTY, key, message);
    }

    /// Repeats the misfit reported from `reported` on at the key `at` of a property at the keys of the ones it overwrites.
    fn repeat_misfit<'k>(&mut self, reported: usize, at: Span, overwritten: impl Iterator<Item = &'k (String, Span)>) {
        let is_misfit = |error: &&crate::Diagnostic| {
            error.code == codes::NOT_ASSIGNABLE && error.start == crate::binder::offset(at.lo)
        };
        let Some(message) = self.diagnostics[reported..].iter().find(is_misfit).map(|error| error.message.clone())
        else {
            return;
        };
        for (_, key) in overwritten {
            self.report(codes::NOT_ASSIGNABLE, *key, message.clone());
        }
    }

    /// The value of a property that a later one of its name replaces, checked where the target wants `properties`.
    fn check_overwritten(&mut self, value: Supplied<'_>, properties: &[Property], name: &str) {
        if let Supplied::Value(value) | Supplied::Computed(value) = value {
            let wanted = self.wanted_property(properties, name).map(|wanted| wanted.ty);
            self.check_expr(value, wanted);
        }
    }

    /// The first of `properties` that a literal must have and does not, among those it writes, `seen`, and those its
    /// spreads bring; none when it writes one the target does not know, which is said instead.
    fn report_missing_property(
        &mut self,
        properties: &[Property],
        (mut seen, spread): (Vec<String>, Vec<String>),
        target: TypeId,
        at: Span,
    ) {
        if seen.iter().any(|name| self.wanted_property(properties, name).is_none()) {
            return;
        }
        seen.extend(spread);
        let missing = properties
            .iter()
            .filter(|p| !p.optional && !crate::intern::is_index_key(&p.name))
            .filter(|p| !seen.contains(&p.name));
        // What every object has (`toString`) is there without being written.
        let absent = missing
            .into_iter()
            .find(|p| builtins::object_member(&mut self.types, &p.name).is_none_or(|own| !self.assignable(own, p.ty)));
        if let Some(first) = absent {
            let shown = self.types.display(target);
            let message =
                format!("Property '{}' is missing in type '{{}}' but required in type '{shown}'.", missing_name(first));
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
    }

    /// One property of an object literal checked against the target's property of that name: TS2322 at its key when
    /// its value does not fit. `false` when the target has no such property: its value has no context then.
    fn elaborate_property(&mut self, name: &str, key_span: Span, value: Supplied<'_>, properties: &[Property]) -> bool {
        let Some(wanted) = self.wanted_property(properties, name) else {
            if let Supplied::Value(value) | Supplied::Computed(value) = value {
                self.check_expr(value, None);
            }
            return false;
        };
        let ty = match value {
            // The type of an optional property is a union with `undefined`, whose misfit is the whole function.
            Supplied::Value(value) if wanted.optional && matches!(value, Expr::Arrow(_)) => {
                let ty = self.check_expr(value, Some(wanted.ty));
                self.record_any(value, ty, wanted.ty);
                ty
            }
            Supplied::Value(value) => {
                self.check_part(value, wanted.ty, key_span);
                return true;
            }
            Supplied::Typed(ty) => ty,
            Supplied::Computed(value) => {
                let ty = self.check_expr(value, Some(wanted.ty));
                if !self.assignable(ty, wanted.ty) {
                    let (shown, target) = (self.types.display(ty), self.types.display(wanted.ty));
                    let message = format!(
                        "Type of computed property's value is '{shown}', which is not assignable to type '{target}'."
                    );
                    self.report_numbered(codes::NOT_ASSIGNABLE, 2418, key_span, message);
                }
                self.record_any(value, ty, wanted.ty);
                return true;
            }
            Supplied::Shorthand => {
                let ident = Ident { span: key_span, ctxt: SyntaxContext::default(), sym: name.into(), optional: false };
                let ty = self.shorthand_type(&ident);
                self.record_any(&Expr::Ident(ident), ty, wanted.ty);
                ty
            }
        };
        if !self.assignable(ty, wanted.ty) {
            let message = self.not_assignable(ty, wanted.ty, false);
            self.report(codes::NOT_ASSIGNABLE, key_span, message);
        }
        true
    }

    /// A binary operation: operands that may be `undefined` in arithmetic and relations (TS18048, TS2532), and
    /// equality between types with no overlap, `type::comparison` (TS2367).
    fn binary(&mut self, binary: &rtc_swc::ast::BinExpr, expected: Option<TypeId>) -> TypeId {
        let left = match binary.op {
            BinaryOp::LogicalAnd => self.check_condition(&binary.left),
            BinaryOp::LogicalOr => self.check_condition_in(&binary.left, expected),
            BinaryOp::NullishCoalescing => self.check_expr(&binary.left, expected),
            op => self.check_expr(&binary.left, self.operand_context(op, expected)),
        };
        // The context types what a logical operator gives; without one, the left operand types the right one's
        // functions and literals (`handler || (e => …)`).
        let context = match binary.op {
            BinaryOp::LogicalAnd => expected,
            BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => {
                expected.or_else(|| Some(self.non_null(left)).filter(|ty| *ty != well_known::NEVER))
            }
            op => self.operand_context(op, expected),
        };
        let right = match self.operand_paths(binary) {
            Some(paths) => {
                let given = self.assigned_by_left(binary);
                self.checked_on_path(&binary.right, paths, |c| {
                    c.on_operand(&binary.right, &given, |c| c.check_expr(&binary.right, context))
                })
            }
            None => self.check_expr(&binary.right, context),
        };
        let (left, right) = self.beside_native(binary, left, right);
        match binary.op {
            BinaryOp::EqEq | BinaryOp::NotEq | BinaryOp::EqEqEq | BinaryOp::NotEqEq => {
                self.equality_type(binary, left, right)
            }
            BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => {
                let values = [(binary.left.as_ref(), left), (binary.right.as_ref(), right)];
                let joins = binary.op != BinaryOp::LogicalAnd;
                let right = if joins { self.join_types(&values, expected)[1] } else { right };
                self.logical(binary.op, left, right)
            }
            BinaryOp::InstanceOf => {
                self.check_instance_test(binary, left, right);
                well_known::BOOLEAN
            }
            BinaryOp::In => {
                self.check_in_key(&binary.left, left);
                let right = self.known(&binary.right, right);
                self.check_in_operand(right, &binary.right);
                self.record_global_test(binary);
                well_known::BOOLEAN
            }
            _ => self.arithmetic(binary, left, right),
        }
    }

    /// An arithmetic or relational operator: its operands may not be `null` or `undefined` unless `+` joins strings,
    /// and a relational one compares numbers or overlapping types.
    fn arithmetic(&mut self, binary: &rtc_swc::ast::BinExpr, left: TypeId, right: TypeId) -> TypeId {
        if self.check_symbol_addition(binary, left, right) {
            return well_known::ERROR;
        }
        // `+` with a string turns the other side into text, `null` and `undefined` included.
        if binary.op == BinaryOp::Add && (self.is_string_like(left) || self.is_string_like(right)) {
            return well_known::STRING;
        }
        let left = self.defined(&binary.left, left);
        let right = self.defined(&binary.right, right);
        match binary.op {
            BinaryOp::Lt | BinaryOp::LtEq | BinaryOp::Gt | BinaryOp::GtEq => {
                self.check_relational(binary, left, right);
                well_known::BOOLEAN
            }
            _ => {
                let operands = [(left, &binary.left), (right, &binary.right)]
                    .map(|(ty, written)| crate::arithmetic::Operand { ty, at: written.span() });
                self.operate(crate::arithmetic::of_binary(binary), operands[0], operands[1])
            }
        }
    }

    /// TS2365 for `<`, `<=`, `>` or `>=` between operands that are not both numbers (or bigints) and do not
    /// overlap.
    fn check_relational(&mut self, binary: &rtc_swc::ast::BinExpr, left: TypeId, right: TypeId) {
        let (wide_left, wide_right) = (self.types.widen(left), self.types.widen(right));
        if [wide_left, wide_right].contains(&well_known::ERROR) {
            return;
        }
        let numeric = self.types.union(&[well_known::NUMBER, well_known::BIGINT]);
        // An `i64` or a `u64` is no `number`, and is ordered like one.
        let both_numeric = [wide_left, wide_right].into_iter().all(|ty| {
            let ty = self.constraint_of(ty);
            let members = self.types.members(ty);
            members.into_iter().all(|member| self.is_native_number(member) || self.assignable(member, numeric))
        });
        if both_numeric || self.comparable(wide_left, wide_right) {
            return;
        }
        let (a, b) = (self.types.display(left), self.types.display(wide_right));
        let message = format!("Operator '{}' cannot be applied to types '{a}' and '{b}'.", binary.op.as_str());
        self.report_official(2365, binary.span, message);
    }

    /// A template: a string, or the string literal it always makes when each of its parts has a literal type, as
    /// the official compiler types it (`abc${0}` is `"abc0"`). Where a literal is expected it is of its template type.
    fn template(&mut self, template: &rtc_swc::ast::Tpl, expected: Option<TypeId>) -> TypeId {
        let parts: Vec<TypeId> = template.exprs.iter().map(|part| self.check_expr(part, None)).collect();
        for (part, ty) in template.exprs.iter().zip(&parts) {
            self.check_template_part(part, *ty);
            self.pass_declared_text(part);
        }
        if expected.is_some_and(|ty| self.expects_text_literal(ty)) {
            let cooked = template.quasis.iter().map(|q| Some(q.cooked.as_ref()?.to_string_lossy().into_owned()));
            let texts: Option<Vec<String>> = cooked.collect();
            return texts.and_then(|t| self.types.text_template(&t, &parts)).unwrap_or(well_known::STRING);
        }
        let mut text = String::new();
        for (i, quasi) in template.quasis.iter().enumerate() {
            let Some(cooked) = &quasi.cooked else { return well_known::STRING };
            text.push_str(&cooked.to_string_lossy());
            let Some(part) = parts.get(i) else { continue };
            let Some(value) = self.types.literal_text(*part) else { return well_known::STRING };
            text.push_str(&value);
        }
        self.types.intern(Type::StringLiteral(text))
    }

    /// The type of the key between brackets of a member access, where a template has its template type.
    pub(crate) fn check_key(&mut self, key: &Expr) -> TypeId {
        let context = match key {
            Expr::Tpl(_) => Some(self.types.intern(Type::StringLiteral(String::new()))),
            _ => None,
        };
        let ty = self.check_expr(key, context);
        let is_place = matches!(key, Expr::Ident(name)
            if self.lookup(&name.sym).is_some_and(|name| self.declared.place_names.contains(&name)));
        if is_place { well_known::NUMBER } else { ty }
    }

    /// Whether a context asks for the texts a template makes: a literal or a template literal type, or a type parameter
    /// whose constraint is made of texts.
    fn expects_text_literal(&mut self, context: TypeId) -> bool {
        let context = self.types.expand(context);
        self.types.members(context).into_iter().any(|member| match self.types.get(member) {
            Type::StringLiteral(_) | Type::Template { .. } => true,
            Type::Param(param) => self.types.constraint(*param).is_some_and(|constraint| {
                self.types.members(constraint).iter().any(|m| {
                    matches!(self.types.get(*m), Type::String | Type::Template { .. } | Type::StringLiteral(_))
                })
            }),
            _ => false,
        })
    }

    /// Whether a value of type `ty` is a primitive in every member.
    pub(crate) fn is_primitive(&self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| {
            self.types.conjuncts(*m).iter().any(|part| {
                matches!(
                    self.types.get(*part),
                    Type::String
                        | Type::Template { .. }
                        | Type::StringLiteral(_)
                        | Type::Number
                        | Type::Native(_)
                        | Type::NumberLiteral(_)
                        | Type::Boolean
                        | Type::BooleanLiteral(_)
                        | Type::BigInt
                        | Type::BigIntLiteral(_)
                        | Type::Symbol
                        | Type::Null
                        | Type::Undefined
                        | Type::Void
                        | Type::EnumMember { .. }
                )
            })
        })
    }

    /// TS2322 for a right operand of `in` that may be a primitive: it must be an object.
    fn check_in_operand(&mut self, right: TypeId, operand: &Expr) {
        if right == well_known::ERROR {
            return;
        }
        if self.may_be_primitive(right, operand) {
            let shown = self.types.display(right);
            let message = format!(
                "Type '{shown}' may represent a primitive value, which is not permitted as the right operand of the 'in' operator."
            );
            self.report_official(2638, operand.span(), message);
            return;
        }
        if self.is_object_like(right) {
            return;
        }
        let at = operand.span();
        let shown = self.types.display(right);
        self.report(codes::NOT_ASSIGNABLE, at, format!("Type '{shown}' is not assignable to type 'object'."));
    }

    /// Whether a condition took no more than `null` and `undefined` from an `unknown` operand, which leaves `{}`: a
    /// primitive has that type too.
    fn may_be_primitive(&mut self, ty: TypeId, operand: &Expr) -> bool {
        let empty = self.empty_object();
        ty == empty
            && self.reference(operand).is_some_and(|(symbol, _)| self.declared_type(symbol) == well_known::UNKNOWN)
    }

    /// Whether every value of type `ty` is an object: an object type, an array, a tuple or a class, or a type
    /// parameter constrained to one.
    pub(crate) fn is_object_like(&self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| match self.types.get(*m) {
            Type::Object { .. }
            | Type::NonPrimitive
            | Type::Array { .. }
            | Type::Tuple { .. }
            | Type::Class(_)
            | Type::Instance { .. }
            | Type::Error
            | Type::Utility { .. } => true,
            Type::Param(param) => self.types.constraint(*param).is_some_and(|c| c != *m && self.is_object_like(c)),
            Type::Intersection(members) => members.iter().any(|part| self.is_object_like(*part)),
            _ => false,
        })
    }

    /// An equality: a fresh object, array, function or regular expression never equals another value (TS2839), and
    /// operands that cannot overlap are `type::comparison` (TS2367).
    fn equality_type(&mut self, binary: &rtc_swc::ast::BinExpr, left: TypeId, right: TypeId) -> TypeId {
        // What the expression makes is never the same object as another value.
        let fresh = |e: &Expr| {
            let made = strip_parens(e);
            matches!(made, Expr::Object(_) | Expr::Array(_) | Expr::Fn(_) | Expr::Class(_) | Expr::Lit(Lit::Regex(_)))
        };
        if fresh(&binary.left) || fresh(&binary.right) {
            let equal = matches!(binary.op, BinaryOp::EqEq | BinaryOp::EqEqEq);
            let message = format!(
                "This condition will always return '{}' since JavaScript compares objects by reference, not value.",
                !equal
            );
            self.report_official(2839, binary.span, message);
            return well_known::BOOLEAN;
        }
        if !self.comparable(left, right) {
            let (a, b) = (self.types.display(left), self.types.display(right));
            let message = format!(
                "This comparison appears to be unintentional because the types '{a}' and '{b}' have no overlap."
            );
            self.report(codes::COMPARISON, binary.span, message);
        }
        well_known::BOOLEAN
    }

    fn is_string_like(&self, ty: TypeId) -> bool {
        self.types
            .conjuncts(ty)
            .iter()
            .any(|m| matches!(self.types.get(*m), Type::String | Type::Template { .. } | Type::StringLiteral(_)))
    }

    /// Whether two operands of an equality may be equal, as the official compiler's comparable relation says: some
    /// member of one fits some member of the other (a type parameter by the members of its constraint), or one is
    /// `null` or `undefined`, which strict null checks let any operand meet. Two different literals do not overlap.
    pub(crate) fn comparable(&mut self, left: TypeId, right: TypeId) -> bool {
        let nullish = |id: TypeId| id == well_known::NULL || id == well_known::UNDEFINED;
        if nullish(left) || nullish(right) {
            return true;
        }
        let is_param =
            |c: &Self, ty: TypeId| matches!(c.types.get(ty), Type::Param(_)) && c.itself_of_this(ty).is_none();
        if is_param(self, left) && is_param(self, right) {
            return self.reaches(left, right) || self.reaches(right, left);
        }
        let (lefts, rights) = (self.compared_members(left), self.compared_members(right));
        lefts.iter().any(|l| rights.iter().any(|r| self.meets(*l, *r) || self.meets(*r, *l)))
    }

    /// Whether the constraint of the type parameter `from` leads to the type parameter `to`, by some member of a union.
    fn reaches(&self, from: TypeId, to: TypeId) -> bool {
        let Type::Param(param) = self.types.get(from) else { return false };
        let constraint = self.types.constraint(*param).filter(|constraint| *constraint != from);
        from == to || constraint.is_some_and(|c| self.types.members(c).into_iter().any(|m| self.reaches(m, to)))
    }

    /// Whether a value of `left` may be one of `right`: a marked primitive meets what the primitive does.
    fn meets(&mut self, left: TypeId, right: TypeId) -> bool {
        let parts = self.types.conjuncts(left);
        let is_param = |ty: TypeId| matches!(self.types.get(ty), Type::Param(_));
        // Nothing is known of a parameter without a constraint, which any value but that of another parameter meets.
        if is_param(left) && !is_param(right) {
            return true;
        }
        if self.compares_natives(left, right) {
            return true;
        }
        parts.into_iter().any(|part| {
            // Two objects with nothing in common may still be the same one.
            self.assignable(part, right)
                || (self.is_primitive(part) && self.assignable(right, part))
                || (!self.is_unit(part) && crate::relate::Relations::shares_nothing(&mut self.types, part, right))
        })
    }

    /// The members an operand of an equality is compared by: a type parameter's are its constraint's, and those of
    /// `keyof T` are the types of any key.
    pub(crate) fn compared_members(&mut self, ty: TypeId) -> Vec<TypeId> {
        let mut out = Vec::new();
        for member in self.types.members(ty) {
            match self.types.get(member) {
                Type::Param(param) => match self.types.constraint(*param) {
                    Some(constraint) if constraint != member && constraint != well_known::UNKNOWN => {
                        out.extend(self.compared_members(constraint));
                    }
                    _ => out.push(member),
                },
                Type::Intersection(members) => {
                    let members = members.clone();
                    let known = self.types.constrained(&members);
                    out.push(if known == well_known::UNKNOWN { member } else { known });
                }
                Type::Utility { name, .. } if name == crate::type_ops::KEYOF => {
                    out.extend([well_known::STRING, well_known::NUMBER, well_known::SYMBOL]);
                }
                _ => out.push(member),
            }
        }
        out
    }

    /// `(a satisfies T) = v`: the official compiler reads `a` there (TS2454 before it is assigned), then assigns it.
    pub(crate) fn assign_satisfies(&mut self, satisfies: &rtc_swc::ast::TsSatisfiesExpr) -> TypeId {
        let ty = self.satisfies(satisfies);
        if let Expr::Ident(ident) = crate::flow::unparenthesized(&satisfies.expr)
            && let Some(index) = self.lookup(&ident.sym)
        {
            self.mark_assigned(index);
        }
        ty
    }

    /// `(a as T) = v` and `a! = v`: the value is checked against the asserted type, and `a` is assigned.
    pub(crate) fn assign_asserted(&mut self, target: &Expr) -> TypeId {
        let ty = self.check_expr(target, None);
        if let Expr::Ident(name) = asserted(target) {
            self.assign_name(name);
            if let Some(index) = self.lookup(&name.sym) {
                self.mark_assigned(index);
            }
        }
        ty
    }

    /// TS2364 at the left side of an assignment that is no variable or property.
    pub(crate) fn report_no_target(&mut self, at: Span) -> TypeId {
        let message = "The left-hand side of an assignment expression must be a variable or a property access.";
        self.report_official(2364, at, message.to_owned());
        well_known::ERROR
    }

    /// The type an assignment's target holds, with what writing it reports.
    fn assign_target(&mut self, left: &AssignTarget) -> TypeId {
        match left {
            AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => self.assign_name(&binding.id),
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.assign_member(member),
            AssignTarget::Simple(SimpleAssignTarget::TsSatisfies(satisfies)) => self.assign_satisfies(satisfies),
            AssignTarget::Simple(SimpleAssignTarget::Paren(paren)) => match crate::flow::unparenthesized(&paren.expr) {
                Expr::TsSatisfies(satisfies) => self.assign_satisfies(satisfies),
                Expr::Ident(ident) => self.assign_name(ident),
                Expr::Member(member) => self.assign_member(member),
                asserted @ (Expr::TsAs(_) | Expr::TsNonNull(_) | Expr::TsTypeAssertion(_)) => {
                    self.assign_through(asserted).unwrap_or(well_known::ERROR)
                }
                value => {
                    self.check_expr(value, None);
                    self.report_no_target(paren.span)
                }
            },
            AssignTarget::Simple(SimpleAssignTarget::TsNonNull(inner)) => {
                self.assign_through(&inner.expr).unwrap_or(well_known::ERROR)
            }
            // `f<T> = v` assigns to no variable or property (TS2364); `f` is read.
            AssignTarget::Simple(SimpleAssignTarget::TsInstantiation(instantiation)) => {
                self.check_expr(&instantiation.expr, None);
                self.report_no_target(instantiation.span)
            }
            AssignTarget::Simple(SimpleAssignTarget::TsAs(assertion)) => {
                self.assign_asserted(&Expr::TsAs(assertion.clone()))
            }
            AssignTarget::Simple(SimpleAssignTarget::TsTypeAssertion(assertion)) => {
                self.assign_asserted(&Expr::TsTypeAssertion(assertion.clone()))
            }
            _ => well_known::ERROR,
        }
    }

    /// An assignment: to a constant (TS2588), to a readonly property (TS2540) or a readonly element (TS2542), and the
    /// value checked against the target's type.
    fn assign(&mut self, assign: &rtc_swc::ast::AssignExpr) -> TypeId {
        // `[a, b] = value` and `({ a } = value)` assign the names of the pattern from the value.
        if let AssignTarget::Pat(pattern) = &assign.left {
            return self.assign_parts(&Pat::from(pattern.clone()), &assign.right);
        }
        self.declared.compound_target = assign.op != AssignOp::Assign;
        let target = self.assign_target(&assign.left);
        let target = self.compound_target(assign, target);
        let read = self.accessor_read(&assign.left);
        self.record_target(assign, read.unwrap_or(target));
        self.note_narrowed_target(assign);
        let optional = self.writes_optional_property(&assign.left);
        let value = if assign.op == AssignOp::Assign && optional {
            self.assign_optional(&assign.right, target, assign.left.span())
        } else if let Some(index) = self.follows(&assign.left).filter(|_| assign.op == AssignOp::Assign) {
            self.assign_followed(index, &assign.right, (target, assign.left.span()))
        } else if assign.op == AssignOp::Assign {
            self.check_against(&assign.right, target, assign.left.span(), false)
        } else {
            match self.assign_compound(assign, target) {
                Ok(value) => value,
                Err(text) => return text,
            }
        };
        self.grow_by_index(&assign.left, value);
        self.record_field_write(assign, value);
        let is_arithmetic =
            !matches!(assign.op, AssignOp::Assign | AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign);
        if !is_arithmetic {
            self.narrow_written_property(assign, value);
        }
        if let AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) = &assign.left
            && let Some(index) = self.lookup(&binding.id.sym)
        {
            self.forget_paths(index);
            self.mark_assigned(index);
            // `x ??= y` and the other logical assignments leave the variable with what they give.
            if !is_arithmetic {
                self.note_freshness(index, &assign.right);
                self.narrow_assigned(index, value);
            }
        }
        self.note_midway();
        if self.declared.lone_assignment == Some(assign.span) && assign.op == AssignOp::Assign {
            self.pass_assigned(assign, target);
        }
        value
    }

    /// An assignment to a property narrows the reads of it to the `value` that is assigned.
    fn narrow_written_property(&mut self, assign: &rtc_swc::ast::AssignExpr, value: TypeId) {
        if let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left
            && let Some(symbol) = self.assigned_path(member)
        {
            self.note_freshness(symbol, &assign.right);
            self.narrow_assigned(symbol, value);
        }
        if assign.op == AssignOp::Assign
            && let Some(symbol) = self.written_symbol(&assign.left)
        {
            self.narrow_assigned(symbol, value);
        }
    }

    /// Records the type of what `target op= value` reads, which the conversion of an object to text depends on.
    fn record_target(&mut self, assign: &rtc_swc::ast::AssignExpr, ty: TypeId) {
        let (true, AssignTarget::Simple(target)) = (assign.op != AssignOp::Assign, &assign.left) else { return };
        match target {
            SimpleAssignTarget::Ident(binding) => {
                self.ir.expression(self.file, &Expr::Ident(binding.id.clone()), ty);
            }
            SimpleAssignTarget::Member(member) => self.ir.expression(self.file, &Expr::Member(member.clone()), ty),
            SimpleAssignTarget::SuperProp(prop) => {
                self.ir.expression(self.file, &Expr::SuperProp(prop.clone()), ty);
            }
            SimpleAssignTarget::Paren(paren) => self.ir.expression(self.file, &paren.expr, ty),
            SimpleAssignTarget::TsNonNull(inner) => self.ir.expression(self.file, &inner.expr, ty),
            _ => {}
        }
    }

    /// What `target op= value` reads and what its result must fit: for an arithmetic operator, the type the target is
    /// narrowed to, with its literals widened, which is also the type it has afterwards.
    fn compound_target(&mut self, assign: &rtc_swc::ast::AssignExpr, declared: TypeId) -> TypeId {
        let is_logical = matches!(assign.op, AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign);
        if assign.op == AssignOp::Assign && reads_as_compound(assign) {
            return self.types.widen(declared);
        }
        let is_untyped = matches!(&assign.left, AssignTarget::Simple(SimpleAssignTarget::Ident(binding))
            if self.untyped_value(&binding.id).is_some());
        let has_none = declared == well_known::ERROR && !is_untyped;
        let is_fixed = assign.op == AssignOp::Assign || is_logical || has_none;
        if is_fixed || self.accessor_read(&assign.left).is_some() {
            return declared;
        }
        let symbol = self.target_symbol(&assign.left);
        let Some((symbol, narrowed)) = symbol.and_then(|s| self.narrowed(s).map(|ty| (s, ty))) else {
            return match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) if is_untyped => {
                    self.check_expr(&Expr::Ident(binding.id.clone()), None)
                }
                _ => self.types.widen(declared),
            };
        };
        let read = self.types.widen(narrowed);
        self.narrow_to(symbol, read);
        read
    }

    /// What `target op= value` assigns; the type of the whole as the error when a symbol is joined to a string.
    fn assign_compound(&mut self, assign: &rtc_swc::ast::AssignExpr, target: TypeId) -> Result<TypeId, TypeId> {
        // An arithmetic compound assignment reads its target: it may not be null or undefined, unless `+=` joins a text.
        let arithmetic = !matches!(assign.op, AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign);
        let accessor = self.accessor_read(&assign.left);
        let value = if arithmetic { self.check_expr(&assign.right, None) } else { self.logical_value(assign, target) };
        let is_text = assign.op == AssignOp::AddAssign && self.is_string_like(value);
        let read = match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) if arithmetic && !is_text => {
                self.defined(&Expr::Ident(binding.id.clone()), target)
            }
            AssignTarget::Simple(SimpleAssignTarget::TsNonNull(_)) => self.non_null(target),
            _ => accessor.unwrap_or(target),
        };
        if assign.op == AssignOp::AddAssign
            && self.is_string_like(read)
            && self.check_symbol_operand("+=", &assign.right, value)
        {
            return Err(well_known::STRING);
        }
        // Its value may not be null or undefined either, unless `+=` joins strings.
        let member = if arithmetic { self.member_read(&assign.left, target) } else { None };
        let left = member.as_ref().map_or(read, |(_, held)| *held);
        let joins = assign.op == AssignOp::AddAssign && (self.is_string_like(left) || self.is_string_like(value));
        let present = member.filter(|_| !joins).map(|(member, held)| self.defined(&member, held));
        let value = if arithmetic && !joins { self.defined(&assign.right, value) } else { value };
        // A logical one reads what the target holds there and takes all its type does.
        let held = if arithmetic { present } else { self.target_symbol(&assign.left).and_then(|s| self.narrowed(s)) };
        // An accessor takes what its setter does, whatever its getter gives.
        let taken = if accessor.is_some() || target == well_known::ERROR { target } else { read };
        let written = if arithmetic { self.written_symbol(&assign.left) } else { None };
        let taken = written.and_then(|symbol| self.narrowed(symbol)).map_or(taken, |last| self.types.widen(last));
        Ok(self.compound(assign, (held.unwrap_or(read), taken), value))
    }

    /// What the property or the element `left` holds when an arithmetic assignment reads it, which its target of type
    /// `target` does not say: it may be missing.
    fn member_read(&mut self, left: &AssignTarget, target: TypeId) -> Option<(Expr, TypeId)> {
        let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = left else { return None };
        if target == well_known::ERROR || matches!(member.prop, MemberProp::PrivateName(_)) {
            return None;
        }
        let read = Expr::Member(member.clone());
        let recorded = self.ir.type_of(self.file, &read);
        // The object and the key were checked as part of the target.
        let reported = self.diagnostics.len();
        let held = self.check_expr(&read, None);
        self.diagnostics.truncate(reported);
        self.ir.expression(self.file, &read, recorded.unwrap_or(target));
        Some((read, held))
    }

    /// What a `let` without a type or a value holds where a compound assignment reads it.
    fn untyped_value(&self, name: &Ident) -> Option<TypeId> {
        let index = self.lookup(&name.sym)?;
        let is_untyped = self.declared.auto_lets.typed.contains_key(&index);
        is_untyped.then(|| self.narrowed(index).unwrap_or(well_known::UNDEFINED))
    }

    /// The value of a logical assignment, checked where the target has the value that makes it run (`x &&= …` runs when
    /// `x` is truthy).
    fn logical_value(&mut self, assign: &rtc_swc::ast::AssignExpr, target: TypeId) -> TypeId {
        let read = match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => Some(Expr::Ident(binding.id.clone())),
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => Some(Expr::Member(member.clone())),
            _ => None,
        };
        let facts = match read {
            Some(read) if assign.op == AssignOp::AndAssign => self.facts(&read, true),
            _ => Vec::new(),
        };
        self.push_facts(facts);
        let value = self.on_operand(&assign.right, &[], |c| c.check_expr(&assign.right, Some(target)));
        self.record_any(&assign.right, value, target);
        self.pop_facts();
        if matches!(crate::flow::unparenthesized(&assign.right), Expr::Array(array) if array.elems.is_empty()) {
            // `list &&= []` gives a list that holds nothing, whatever the target may hold.
            return self.types.intern(Type::Array { element: well_known::NEVER, readonly: false });
        }
        value
    }

    /// What narrows the target of an assignment: its variable, or the path of a property.
    pub(crate) fn target_symbol(&mut self, target: &AssignTarget) -> Option<usize> {
        match target {
            AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => self.lookup(&binding.id.sym),
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.narrowed_path(member),
            _ => None,
        }
    }

    /// Whether an assignment's target is an optional property (`a.name` with `name?:`).
    fn writes_optional_property(&mut self, target: &AssignTarget) -> bool {
        let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = target else { return false };
        let name = match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::PrivateName(name) => format!("#{}", name.name),
            MemberProp::Computed(_) => return false,
        };
        let object = self.ir.type_of(self.file, &member.obj).unwrap_or(well_known::ERROR);
        let object = self.receiver(object);
        self.optional_property(object, &name).is_some()
    }

    /// The own type of property `name` of `object` when it is optional, without the `undefined` a read adds.
    fn optional_property(&self, object: TypeId, name: &str) -> Option<TypeId> {
        match self.types.get(object) {
            Type::Object { properties, .. } => properties.iter().find(|p| p.name == name && p.optional).map(|p| p.ty),
            _ => None,
        }
    }

    /// A value assigned to an optional property: TS2412 when only `undefined` keeps it out, as
    /// `exactOptionalPropertyTypes` asks; the usual check otherwise.
    fn assign_optional(&mut self, value: &Expr, own: TypeId, at: Span) -> TypeId {
        let ty = self.check_expr(value, Some(own));
        if self.assignable(ty, own) {
            self.record_any(value, ty, own);
            return ty;
        }
        let with_undefined = self.types.union(&[own, well_known::UNDEFINED]);
        if self.assignable(ty, with_undefined) {
            let shown = self.types.display(own);
            let message = format!(
                "Type 'undefined' is not assignable to type '{shown}' with 'exactOptionalPropertyTypes: true'. Consider adding 'undefined' to the type of the target."
            );
            self.report_numbered(codes::NOT_ASSIGNABLE, 2412, at, message);
        } else {
            self.report_not_fitting(ty, own, at, false);
        }
        ty
    }

    /// A read of a `let` without a type or a value: `undefined` when nothing assigns it; otherwise what the
    /// assignments before it left, `undefined` before any, and from a nested function, where that cannot be
    /// followed, TS7005 at the read and TS7034 once at the declaration.
    fn auto_typed_read(&mut self, index: usize, ident: &Ident, assigned: bool, deferred: bool) -> TypeId {
        let grows = self.declared.growing_read.take_if(|at| *at == ident.span.lo).is_some();
        // An inner function may assign it too.
        let is_assigned = assigned || self.last_assigned(index).is_some();
        if !is_assigned && (deferred || self.exits.dead) {
            return well_known::UNDEFINED;
        }
        // Code that never runs reads nothing.
        if self.exits.dead && !deferred {
            return well_known::ERROR;
        }
        let here = self.narrowed(index);
        if !deferred {
            let held = here.unwrap_or(well_known::UNDEFINED);
            if grows && self.types.members(held).contains(&well_known::UNDEFINED) {
                // The official compiler takes `x.length` and `x.push(…)` for uses of an array.
                let message = format!("Variable '{}' is used before being assigned.", ident.sym);
                self.report(codes::UNASSIGNED, ident.span, message);
                return well_known::ERROR;
            }
            self.note_untyped_read(index, ident, held);
            return held;
        }
        // Assigned on every path to a function made after its last assignment, it keeps what it was given.
        if let Some(ty) = here.filter(|_| self.symbols[index].assigned) {
            self.note_untyped_read(index, ident, ty);
            return ty;
        }
        // The official compiler asks no type of `x.length` and `x[i] = v` there: it has what it was given so far.
        if let Some(held) = self.held_so_far(index).filter(|_| grows) {
            let held = self.types.without_undefined(held);
            self.note_untyped_read(index, ident, held);
            self.note_read_of_later(index);
            return held;
        }
        self.report_unfollowed(index, ident, "any");
        well_known::ERROR
    }

    /// After `name = value`, `name` is narrowed to the members of its declared type the value fits.
    pub(crate) fn narrow_assigned(&mut self, index: usize, value: TypeId) {
        self.narrow_to_value(index, value);
        self.note_midway();
    }

    fn narrow_to_value(&mut self, index: usize, value: TypeId) {
        // A `let` without a type holds what was last assigned, widened.
        if self.declared.auto_lets.typed.contains_key(&index) {
            let widened = self.types.widen(value);
            self.hold(index, widened);
            self.note_inner_assignment(index, widened);
            self.narrow_to(index, widened);
            return;
        }
        if self.begin_again(index, value) {
            return;
        }
        let narrowed = self.held_after(index, value);
        self.narrow_to(index, narrowed);
    }

    /// What the variable `index`, which has a declared type, holds after it is given a value of type `value`.
    pub(crate) fn held_after(&mut self, index: usize, value: TypeId) -> TypeId {
        let declared = self.symbols[index].ty;
        let values = self.types.members(value);
        let mut fitting = self.types.members(declared);
        // `boolean` is the union of its two values.
        if values.iter().all(|value| *value != well_known::BOOLEAN && *value != well_known::ERROR)
            && let Some(place) = fitting.iter().position(|member| *member == well_known::BOOLEAN)
        {
            fitting.splice(place..=place, [well_known::TRUE, well_known::FALSE]);
        }
        // What a value is written as, or a part of it, fits without a comparison: two unions may have thousands of members.
        let own: std::collections::HashSet<TypeId> =
            values.iter().flat_map(|value| self.types.conjuncts(*value)).chain(values.clone()).collect();
        let fits = |c: &mut Self, m: TypeId| values.iter().any(|v| c.relations.assignable(&mut c.types, *v, m));
        fitting.retain(|m| own.contains(m) || fits(self, *m));
        // What fits no member alone leaves the variable with its declared type, not with what it held before.
        if fitting.is_empty() { declared } else { self.types.union(&fitting) }
    }

    pub(crate) fn assign_name(&mut self, ident: &Ident) -> TypeId {
        let Some(index) = self.lookup(&ident.sym) else {
            return self.read_name(ident);
        };
        self.ir.reference(self.file, ident, index);
        let symbol = &self.symbols[index];
        if symbol.kind == SymbolKind::Let && !symbol.reached && !self.runs_later(index) {
            self.report_before_declaration(ident);
        }
        let symbol = &self.symbols[index];
        if symbol.kind == SymbolKind::Const {
            let message = format!("Cannot assign to '{}' because it is a constant.", ident.sym);
            self.report_official(2588, ident.span, message);
            // The assignment is the error; what is assigned is not compared with the constant's type.
            return well_known::ERROR;
        }
        self.symbols[index].ty
    }

    /// The type `object.name = …` writes: TS2540 for a readonly property outside its constructor, the property's
    /// own type for an optional one, its type otherwise.
    fn assign_property(&mut self, object: TypeId, member: &MemberExpr, name: &rtc_swc::ast::IdentName) -> TypeId {
        let itself = object;
        let object = self.receiver(object);
        let object = self.read_as(object);
        // A property is readonly in a union when it is readonly in any member, as the official compiler reads it.
        let parts: Vec<TypeId> = self.types.members(object).iter().flat_map(|m| self.types.conjuncts(*m)).collect();
        let readonly = parts.iter().any(|member| match self.types.get(*member) {
            Type::Object { properties, calls } => match properties.iter().find(|p| p.name == *name.sym) {
                Some(property) => property.readonly,
                None => !calls.is_empty() && is_fixed_in_functions(&name.sym),
            },
            Type::Class(id) => {
                is_fixed_in_functions(&name.sym)
                    && self.classes[*id as usize].statics.iter().all(|p| p.name != *name.sym)
            }
            _ => false,
        });
        self.check_write_access(object, name);
        self.check_abstract_read(&member.obj, &name.sym, name.span);
        self.check_field_order(member, name);
        if name.sym == *"length" && parts.iter().any(|part| matches!(self.types.get(*part), Type::Object { .. })) {
            self.ir.note_called_lists();
        }
        if readonly && !self.initializing(member) {
            let message = format!("Cannot assign to '{}' because it is a read-only property.", name.sym);
            self.report(codes::READONLY, name.span, message);
            return well_known::ERROR;
        }
        let key = self.types.intern(Type::StringLiteral(name.sym.to_string()));
        if self.writes_readonly_signature(object, key, member.span) {
            return well_known::ERROR;
        }
        // An optional property is written with its own type: `exactOptionalPropertyTypes` keeps
        // `undefined` out (TS2412).
        let seen = if itself == object { object } else { self.seen_from(object, itself) };
        if let Some(own) = self.optional_property(seen, &name.sym).or_else(|| self.written_type(seen, &name.sym)) {
            return own;
        }
        if let Some(ty) = self.property(itself, &name.sym) {
            ty
        } else {
            self.missing_property(object, &name.sym, name.span);
            well_known::ERROR
        }
    }

    /// A private accessor with a setter only cannot be read (TS2806).
    fn check_private_read(&mut self, object: TypeId, member: &MemberExpr, name: &rtc_swc::ast::PrivateName) {
        let key = format!("#{}", name.name);
        let expanded = self.receiver(object);
        if self.classes.iter().any(|c| c.instance == expanded && c.write_only.contains(&key)) {
            let message = "Private accessor was defined without a getter.".to_owned();
            self.report_official(2806, member.span, message);
        }
    }

    /// `obj.#name = value`: a private getter without a setter, or a readonly private field outside its
    /// initialization, is read-only (TS2540).
    fn assign_private(&mut self, object: TypeId, member: &MemberExpr, name: &rtc_swc::ast::PrivateName) -> TypeId {
        // A compound assignment reads the member first.
        if self.declared.compound_target {
            self.check_private_read(object, member, name);
        }
        self.check_private_field_order(member, name);
        let key = format!("#{}", name.name);
        let expanded = self.receiver(object);
        let readonly = match self.types.get(expanded) {
            Type::Object { properties, .. } => properties.iter().any(|p| p.name == key && p.readonly),
            Type::Class(id) => self.classes[*id as usize].statics.iter().any(|p| p.name == key && p.readonly),
            _ => false,
        };
        if self.is_private_method(expanded, &key) {
            let message = format!("Cannot assign to private method '{key}'. Private methods are not writable.");
            self.report_official(2803, name.span, message);
            return self.private_member(object, &name.name, name.span);
        }
        // An accessor lives on the prototype: a constructor does not initialize it.
        let accessor = self.classes.iter().any(|c| c.instance == expanded && c.prototype_members.contains(&key));
        if readonly && (accessor || !self.initializing(member)) {
            let message = format!("Cannot assign to '{key}' because it is a read-only property.");
            self.report_numbered(codes::READONLY, 2540, name.span, message);
            return well_known::ERROR;
        }
        let read = self.private_member(object, &name.name, name.span);
        self.written_type(object, &key).unwrap_or(read)
    }

    /// Whether `key` is a private method of `object`, and not an accessor.
    fn is_private_method(&self, object: TypeId, key: &str) -> bool {
        let Some(ty) = self.own_property(object, key) else { return false };
        let is_callable = matches!(self.types.get(ty), Type::Object { calls, .. } if calls.iter().any(|c| c.method));
        is_callable && self.classes.iter().any(|c| c.instance == object && c.prototype_members.iter().any(|m| m == key))
    }

    /// A write at an index of a readonly array or tuple.
    fn report_readonly_element(&mut self, object: TypeId, computed: &ComputedPropName, at: Span) {
        // A literal index of a readonly tuple names one of its elements (TS2540, at the index); any
        // other index goes through the index signature (TS2542, at the access).
        let element = match (self.types.get(object), computed.expr.as_ref()) {
            (Type::Tuple { elements, .. }, Expr::Lit(Lit::Num(n))) => (0..elements.len())
                .filter_map(|i| u32::try_from(i).ok())
                .find(|i| f64::from(*i).total_cmp(&n.value).is_eq()),
            _ => None,
        };
        if let Some(index) = element {
            let message = format!("Cannot assign to '{index}' because it is a read-only property.");
            self.report_numbered(codes::READONLY, 2540, computed.expr.span(), message);
        } else {
            let shown = self.types.display(object);
            let message = format!("Index signature in type '{shown}' only permits reading.");
            self.report_numbered(codes::READONLY, 2542, at, message);
        }
    }

    pub(crate) fn assign_member(&mut self, member: &MemberExpr) -> TypeId {
        self.mark_growing(member, true);
        let object = self.check_expr(&member.obj, None);
        // `match.groups["a"] = …` reads the optional object first.
        let object = self.defined(&member.obj, object);
        match &member.prop {
            MemberProp::Ident(name) => {
                self.check_field_order(member, name);
                self.assign_property(object, member, name)
            }
            MemberProp::Computed(computed) => self.assign_element(object, member, computed),
            MemberProp::PrivateName(name) => {
                self.check_private_field_order(member, name);
                self.assign_private(object, member, name)
            }
        }
    }

    /// The type that `object[computed]`, the target `member` of an assignment, takes.
    fn assign_element(&mut self, object: TypeId, member: &MemberExpr, computed: &ComputedPropName) -> TypeId {
        let index = self.check_key(&computed.expr);
        let index = self.as_index(index);
        if self.misuses_index(object, index, &computed.expr, member.span) {
            return well_known::ERROR;
        }
        if self.writes_readonly_signature(object, index, member.span) {
            return well_known::ERROR;
        }
        if let Some(ty) = self.keyed(object, index, &computed.expr, member.span) {
            // A constructor may write the readonly fields of its object.
            if !matches!(member.obj.as_ref(), Expr::This(_)) {
                self.check_written_keys(object, index, computed.expr.span());
            }
            return self.written_by_keys(object, index).unwrap_or(ty);
        }
        // Which property is written waits for the type parameter: the value must fit any.
        if self.types.mentions_param(index) {
            return self.indexed_type(object, index);
        }
        if let Some(ty) = self.written_by_text(object, index, (member.span, computed.expr.span())) {
            return ty;
        }
        if matches!(self.types.get(object), Type::Array { readonly: true, .. } | Type::Tuple { readonly: true, .. }) {
            self.report_readonly_element(object, computed, member.span);
            return well_known::ERROR;
        }
        let expanded = self.types.expand(object);
        match self.types.get(expanded).clone() {
            Type::Array { element, .. } => element,
            Type::Tuple { elements, .. } => self.written_position(object, &elements, index, computed.expr.span()),
            Type::Object { .. } => self.indexed_by_signature(expanded, index).unwrap_or(well_known::ERROR),
            Type::Union(members) => {
                let wanted = self.written_in_union(&members, index, computed.expr.span());
                wanted.unwrap_or_else(|| {
                    self.report_readonly_element(object, computed, member.span);
                    well_known::ERROR
                })
            }
            _ => well_known::ERROR,
        }
    }
}

/// Whether `x = value` writes what `x op= value` would: `value` is a shift, a sum or a product. The official compiler
/// takes the literal types of the variable as their primitives in both.
fn reads_as_compound(assign: &rtc_swc::ast::AssignExpr) -> bool {
    let is_variable = match &assign.left {
        AssignTarget::Simple(SimpleAssignTarget::Ident(_)) => true,
        AssignTarget::Simple(SimpleAssignTarget::Paren(paren)) => {
            matches!(crate::flow::unparenthesized(&paren.expr), Expr::Ident(_))
        }
        _ => false,
    };
    let Expr::Bin(value) = crate::flow::unparenthesized(&assign.right) else { return false };
    let is_arithmetic = matches!(
        value.op,
        BinaryOp::LShift
            | BinaryOp::RShift
            | BinaryOp::ZeroFillRShift
            | BinaryOp::Add
            | BinaryOp::Sub
            | BinaryOp::Mul
            | BinaryOp::Div
            | BinaryOp::Mod
            | BinaryOp::Exp
    );
    is_variable && is_arithmetic
}

/// How many parameters the function `expr` writes asks for.
fn written_parameters(expr: &Expr) -> usize {
    match crate::flow::unparenthesized(expr) {
        Expr::Arrow(arrow) => required_parameters(arrow.params.iter()),
        Expr::Fn(function) => required_parameters(function.function.params.iter().map(|p| &p.pat)),
        _ => 0,
    }
}

/// The name a message gives a missing property: an array's first member for the array an interface extends.
fn missing_name(property: &Property) -> &str {
    if crate::intern::is_signature_key(&property.name) { "length" } else { &property.name }
}

/// The text of a name or of a chain of property reads, as messages quote it.
pub(crate) fn entity_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Ident(ident) => Some(ident.sym.to_string()),
        Expr::Member(member) => match &member.prop {
            MemberProp::Ident(name) => entity_name(&member.obj).map(|object| format!("{object}.{}", name.sym)),
            _ => None,
        },
        _ => key_name(expr),
    }
}

/// The member of a number and of a `bigint` whose types are those of `Intl`, which the library declares.
const LOCALE_TEXT: &str = "toLocaleString";

/// The globals of Node.js for which the official compiler suggests installing their types; the others are
/// unknown names like any other.
const NODE_GLOBALS: [&str; 4] = ["require", "process", "module", "Buffer"];

/// Whether a value of `target` can be a single literal: a literal, an enum member, `null` or `undefined`, a union
/// with one of them or with `boolean`, or a type parameter whose constraint can (the official compiler's
/// `typeCouldHaveTopLevelSingletonTypes`).
fn holds_literals(types: &Interner, target: TypeId) -> bool {
    match types.get(target) {
        // Inside a union `boolean` is `true | false`; on its own it is not a literal.
        Type::Union(members) => members.iter().any(|m| *m == well_known::BOOLEAN || holds_literals(types, *m)),
        Type::Param(param) => types.constraint(*param).is_some_and(|c| c != target && holds_literals(types, c)),
        Type::StringLiteral(_)
        | Type::Template { .. }
        | Type::NumberLiteral(_)
        | Type::BigIntLiteral(_)
        | Type::BooleanLiteral(_)
        | Type::EnumMember { .. }
        | Type::Undefined
        | Type::Null => true,
        _ => false,
    }
}

/// How many arguments a function's parameters ask for: those before the first optional, defaulted or rest one.
pub(crate) fn required_parameters<'a>(params: impl Iterator<Item = &'a Pat>) -> usize {
    params
        .take_while(|pat| match pat {
            Pat::Ident(binding) => !binding.id.optional,
            Pat::Array(_) | Pat::Object(_) => true,
            _ => false,
        })
        .count()
}

/// `expr` without the parentheses around it.
fn strip_parens(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => strip_parens(&paren.expr),
        other => other,
    }
}

/// What an object literal gives one of its properties: an expression, a name read in place (`{ name }`), or the
/// type of a method.
#[derive(Clone, Copy)]
enum Supplied<'a> {
    Value(&'a Expr),
    /// The value of a key that is an expression.
    Computed(&'a Expr),
    Shorthand,
    Typed(TypeId),
}

/// Whether a property after `prop` in its literal gives `name` another value.
fn is_overwritten(name: &str, prop: &Prop, later: &[PropOrSpread]) -> bool {
    is_value(prop)
        && later.iter().any(|later| {
            matches!(later, PropOrSpread::Prop(later) if is_value(later)
                && crate::elaborate::named_key(later).is_some_and(|(key, _)| key == name))
        })
}

/// Whether a property of a literal is a name and its value, not an accessor or a method.
fn is_value(prop: &Prop) -> bool {
    matches!(prop, Prop::KeyValue(_) | Prop::Shorthand(_))
}

/// Where a call of `callee` at `span` begins to be wrong: the name of the member it calls, or the call.
fn called_at(callee: &Expr, span: Span) -> Span {
    match callee {
        Expr::Member(member) if member.span.lo == span.lo && !matches!(member.prop, MemberProp::Computed(_)) => {
            member.prop.span()
        }
        _ => span,
    }
}

/// `expr` without its parentheses and type assertions.
fn asserted(expr: &Expr) -> &Expr {
    match crate::flow::unparenthesized(expr) {
        Expr::TsAs(assertion) => asserted(&assertion.expr),
        Expr::TsNonNull(assertion) => asserted(&assertion.expr),
        Expr::TsTypeAssertion(assertion) => asserted(&assertion.expr),
        other => other,
    }
}

/// The part of `target = value` or of `first, value` that gives the whole its value.
fn given_part(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Assign(assign) if assign.op == AssignOp::Assign => Some(&assign.right),
        Expr::Seq(seq) => seq.exprs.last().map(AsRef::as_ref),
        _ => None,
    }
}
