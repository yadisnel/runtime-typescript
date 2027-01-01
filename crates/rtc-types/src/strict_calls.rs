//! The strict-mode rules over expressions: calls, `new`, members, assignments, operators and `await`.

use rtc_swc::ast::{
    AssignTarget, AssignTargetPat, BinExpr, CallExpr, Callee, Expr, ExprOrSpread, Ident, Lit, MemberExpr, MemberProp,
    NewExpr, ObjectPat, ObjectPatProp, OptChainBase, Pat, SimpleAssignTarget, UnaryExpr, UnaryOp,
};
use rtc_swc::common::{Span, Spanned};

use crate::annex_b;
use crate::array_lengths::{filled, may_be_length};
use crate::binder::offset;
use crate::intern::{Type, well_known};
use crate::ir::SymbolKind;
use crate::last_assigned::{bare, target};
use crate::strict_rules::{Rules, is_import, is_loose, is_nullish_literal, strip};
use crate::walk::{Visit, walk_expr, walk_pat};

/// `[1, , 2]` has no value at an index.
fn holes_rule(rules: &mut Rules<'_>, at: Span) {
    let message = "an array literal with holes has no value at some indices".to_owned();
    rules.emit_at("strict::array-holes", at, message, "array holes".to_owned());
}

/// `delete` takes a field away from an object.
fn delete_rule(rules: &mut Rules<'_>, unary: &UnaryExpr) {
    let owner = match strip(&unary.arg) {
        Expr::Member(member) => rules.type_of(&member.obj).map(|ty| rules.type_name(ty)),
        _ => None,
    };
    let label = owner.map_or_else(|| "removes a field".to_owned(), |o| format!("removes a field of '{o}'"));
    let message = "'delete' changes the shape of an object".to_owned();
    rules.emit_at("strict::delete", unary.span, message, label);
}

/// `==` and `!=` between values that are not `null` or `undefined`.
fn loose_rule(rules: &mut Rules<'_>, binary: &BinExpr) {
    if is_nullish_literal(&binary.left) || is_nullish_literal(&binary.right) {
        return;
    }
    let op = if binary.op == rtc_swc::ast::BinaryOp::EqEq { "==" } else { "!=" };
    let message = format!("'{op}' between values that are not 'null' or 'undefined' coerces their types");
    rules.emit_at("strict::loose-equality", binary.span, message, "loose comparison".to_owned());
}

/// The rules about what a name or a member that `expr` reads is.
fn read_rules(rules: &mut Rules<'_>, expr: &Expr) {
    crate::any_use::any_rule(rules, expr);
    crate::global_object::rule(rules, expr);
    crate::global_values::rule(rules, expr);
    crate::class_reads::rule(rules, expr);
    crate::detached::rule(rules, expr);
    crate::class_values::rule(rules, expr);
    crate::inherited_members::rule(rules, expr);
    crate::missing_names::shared_rule(rules, expr);
    crate::generic_reads::rule(rules, expr);
}

/// The rules that look at one expression.
pub(crate) fn expr_rules(rules: &mut Rules<'_>, expr: &Expr) {
    read_rules(rules, expr);
    match expr {
        Expr::Call(call) => call_rules(rules, call),
        Expr::New(new) => {
            new_rules(rules, new);
            untold_collection(rules, expr, new);
        }
        Expr::Array(array) if array.elems.iter().any(Option::is_none) => holes_rule(rules, array.span),
        Expr::Unary(unary) if unary.op == UnaryOp::Delete => delete_rule(rules, unary),
        Expr::Ident(ident) if &*ident.sym == "arguments" && rules.functions > 0 && !rules.is_bound(ident) => {
            let message = "'arguments' is an array-like object of the call".to_owned();
            rules.emit_at("strict::arguments", ident.span, message, "'arguments'".to_owned());
        }
        Expr::Ident(ident) => {
            annex_b::global_rule(rules, expr);
            crate::module_values::ident_rule(rules, ident);
            if rules.is_global(expr, &ident.sym) {
                named_rule(rules, &ident.sym, ident.span);
            }
        }
        Expr::Bin(binary) if is_loose(binary.op) => loose_rule(rules, binary),
        Expr::Assign(assign) => {
            if let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left {
                write_rules(rules, member, assign.span);
            } else if let Some(target) = target(&assign.left) {
                target_rules(rules, target, assign.span);
            }
        }
        Expr::Member(member) => {
            crate::arities::rule(rules, member);
            member_rules(rules, member);
        }
        Expr::OptChain(chain) => {
            if let OptChainBase::Member(member) = chain.base.as_ref() {
                member_rules(rules, member);
            }
        }
        Expr::Update(update) => crate::tuple_rules::write_rule(rules, &update.arg),
        Expr::Object(object) => object_rules(rules, expr, object),
        Expr::Tpl(_) | Expr::Bin(_) => coercion_rules(rules, expr),
        Expr::TsAs(cast) => cast_rule(rules, expr, &cast.expr, cast.span),
        Expr::TsTypeAssertion(cast) => cast_rule(rules, expr, &cast.expr, cast.span),
        Expr::Await(_) | Expr::Arrow(_) => function_rules(rules, expr),
        _ => {}
    }
}

/// `await` at the top level of a module, and an arrow that returns a class.
fn function_rules(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Await(wait) if rules.functions == 0 && !may_wait_at_top(rules.name) => {
            let start = offset(wait.span.lo);
            let message = "top-level 'await' outside 'src/main.ts', 'rt run' scripts and tests".to_owned();
            let file = rules.name.rsplit('/').next().unwrap_or(rules.name);
            let label = format!("'{file}' would wait while it loads");
            rules.emit("strict::top-level-await", start, start + 5, message, label);
        }
        Expr::Arrow(arrow) => {
            if let rtc_swc::ast::ArrowFunctionBody::Expr(body) = arrow.body.as_ref()
                && let Expr::Class(class) = strip(body)
            {
                let start = offset(class.class.span.lo);
                let message = "a function that returns a class makes a type at run time".to_owned();
                rules.emit("strict::class-factory", start, start + 5, message, "class returned by an arrow".to_owned());
            }
        }
        _ => {}
    }
}

/// The start of the name of the file that `rt run` compiles.
pub const SCRIPT: &str = "run:";

/// Whether a module may `await` at its top level: `src/main.ts`, the script of `rt run` and the tests.
fn may_wait_at_top(name: &str) -> bool {
    name == "main.ts" || name.starts_with(SCRIPT) || name.ends_with(".test.ts") || name.ends_with(".test.tsx")
}

fn call_rules(rules: &mut Rules<'_>, call: &CallExpr) {
    generic_rules(rules, call.span);
    if is_import(&call.callee) {
        if rtc_syntax::imports::import_source(call).is_none() {
            let label = match call.args.first().map(|a| strip(&a.expr)) {
                Some(Expr::Ident(ident)) => format!("the path is the value of '{}'", ident.sym),
                _ => "a computed path".to_owned(),
            };
            let message = "'import()' with a computed path cannot be resolved at build time".to_owned();
            rules.emit_at("strict::dynamic-import", call.span, message, label);
        }
        return;
    }
    let Callee::Expr(callee) = &call.callee else { return };
    let callee = strip(callee);
    if let Some((array, made)) = filled(callee, &call.args)
        && rules.is_global(array, "Array")
    {
        rules.filled_arrays.push(made.span);
    }
    crate::array_joins::concat_rule(rules, call, callee);
    if !global_call_rules(rules, call, callee) {
        object_call_rules(rules, call, callee);
    }
}

/// Calls of `eval`, `Function`, `require` and `Symbol`; whether the call was one of them.
fn global_call_rules(rules: &mut Rules<'_>, call: &CallExpr, callee: &Expr) -> bool {
    if rules.is_global(callee, "eval")
        || is_indirect_eval(rules, callee)
        || is_global_member(rules, callee, "globalThis", "eval")
    {
        eval(rules, call.span);
    } else if rules.is_global(callee, "Function") {
        function_constructor(rules, call.span);
    } else if rules.is_global(callee, "String") {
        if let Some(argument) = call.args.first() {
            coercion_rule(rules, &argument.expr, false);
        }
    } else if rules.is_global(callee, "Array") {
        array_of_length(rules, &call.args, call.span);
    } else if rules.is_global(callee, "Symbol") || is_global_member(rules, callee, "Symbol", "for") {
        if !rules.unique_symbols.contains(&call.span) {
            let message = "a symbol other than the well-known ones is a key that no shape declares".to_owned();
            rules.emit_at("strict::symbol", call.span, message, "new symbol".to_owned());
        }
    } else {
        return false;
    }
    true
}

/// Calls of `Object.assign`, of the prototype functions of `Object`, of `Reflect` and of `Proxy.revocable`.
fn object_call_rules(rules: &mut Rules<'_>, call: &CallExpr, callee: &Expr) {
    if is_global_member(rules, callee, "Object", crate::assigned::ASSIGN) {
        if let Some(list) = call.args.iter().find(|arg| arg.spread.is_some()) {
            let message = "'Object.assign' with a list of objects gives fields that no type says".to_owned();
            rules.emit_at("strict::object-assign", list.expr.span(), message, "a list of objects".to_owned());
            return;
        }
        let onto = call.args.first().map(|a| strip(&a.expr));
        if let ([_], Some(Expr::Object(_))) = (call.args.as_slice(), onto) {
            let message = "'Object.assign' with one object copies nothing to it".to_owned();
            rules.emit_at("strict::object-assign", call.span, message, "write the object alone".to_owned());
        } else if !matches!(onto, Some(Expr::Object(_))) {
            let label = onto.map_or_else(
                || "assigns onto an object".to_owned(),
                |e| format!("assigns onto '{}'", rules.source(e.span())),
            );
            let message = "'Object.assign' writes fields onto an existing object".to_owned();
            rules.emit_at("strict::object-assign", call.span, message, label);
        } else {
            for source in &call.args[1..] {
                spread_rule(rules, &source.expr, source.expr.span());
            }
            crate::assigned::rule(rules, call);
        }
    } else if is_global_member(rules, callee, "Object", "setPrototypeOf") {
        prototype(rules, call.span);
    } else if let Expr::Member(member) = callee
        && rules.is_global(&member.obj, "Object")
        && let MemberProp::Ident(name) = &member.prop
        && let Some((code, why)) = annex_b::of_object(&name.sym)
    {
        rules.emit_at(code, call.span, why.to_owned(), format!("rt has no 'Object.{}'", name.sym));
    } else if is_member_of_global(rules, callee, "Reflect") {
        reflect(rules, call.span);
    } else if is_global_member(rules, callee, "Proxy", "revocable") {
        proxy(rules, call.span);
    }
}

fn new_rules(rules: &mut Rules<'_>, new: &NewExpr) {
    let end = new.type_args.as_ref().map_or(new.callee.span().hi, |a| a.span.hi);
    generic_rules(rules, Span { lo: new.callee.span().lo, hi: end });
    let callee = strip(&new.callee);
    if rules.is_global(callee, "Function") {
        function_constructor(rules, new.span);
    } else if rules.is_global(callee, "Proxy") {
        proxy(rules, new.span);
    } else if rules.is_global(callee, "Array") {
        array_of_length(rules, new.args.as_deref().unwrap_or_default(), new.span);
    }
}

/// `new Array(…)` and `Array(…)` whose only argument may be a number, which is then the length of an array of holes.
fn array_of_length(rules: &mut Rules<'_>, args: &[ExprOrSpread], span: Span) {
    let [only] = args else { return };
    let Some(ty) = rules.type_of(&only.expr).filter(|_| !rules.filled_arrays.contains(&span)) else { return };
    if !may_be_length(&mut rules.program.types.clone(), ty, only.spread.is_some()) {
        return;
    }
    let label = match strip(&only.expr) {
        Expr::Lit(Lit::Num(n)) => format!("an array of {} holes", rules.source(n.span)),
        _ => "an array of holes".to_owned(),
    };
    let message = "'new Array(n)' makes an array of holes".to_owned();
    rules.emit_at("strict::array-holes", span, message, label);
}

/// `new Map()` and `new WeakMap()` where nothing tells the types of the values, which are then `any`. Those of `new Set()`
/// are `unknown`.
fn untold_collection(rules: &mut Rules<'_>, expr: &Expr, new: &NewExpr) {
    let callee = strip(&new.callee);
    let collections = ["Map", "WeakMap"];
    let Some(name) = collections.into_iter().find(|name| rules.is_global(callee, name)) else { return };
    if new.type_args.is_some() || new.args.as_ref().is_some_and(|args| !args.is_empty()) {
        return;
    }
    let made = rules.type_of(expr).and_then(|ty| rules.program.types.reference_of(ty));
    let Some((_, args)) = made else { return };
    if args.contains(&well_known::ERROR) {
        let message = format!("nothing tells the types of this '{name}', which are then 'any'");
        rules.emit_at("strict::any", new.span, message, format!("write 'new {name}<K, V>()' with its types"));
    }
}

/// `eval`, `Function`, `Proxy` or `Reflect` read without a call, whose own rule reports the calls.
fn named_rule(rules: &mut Rules<'_>, name: &str, at: Span) {
    let rule = match name {
        "eval" => eval,
        "Function" => function_constructor,
        "Proxy" => proxy,
        "Reflect" => reflect,
        _ => return,
    };
    if !rules.is_reported(at) {
        rule(rules, at);
    }
}

fn eval(rules: &mut Rules<'_>, span: Span) {
    let message = "'eval' runs code that was not compiled".to_owned();
    rules.emit_at("strict::eval", span, message, "code evaluation".to_owned());
}

fn reflect(rules: &mut Rules<'_>, span: Span) {
    let message = "'Reflect' reads and writes properties by name at run time".to_owned();
    rules.emit_at("strict::proxy", span, message, "reflection".to_owned());
}

fn function_constructor(rules: &mut Rules<'_>, span: Span) {
    let message = "the 'Function' constructor builds code at run time".to_owned();
    rules.emit_at("strict::function-constructor", span, message, "code built from strings".to_owned());
}

fn proxy(rules: &mut Rules<'_>, span: Span) {
    let message = "'Proxy' intercepts property access at run time".to_owned();
    rules.emit_at("strict::proxy", span, message, "an object with no fixed shape".to_owned());
}

fn prototype(rules: &mut Rules<'_>, span: Span) {
    let message = "changing a prototype changes the shape of every object that uses it".to_owned();
    rules.emit_at("strict::prototype", span, message, "prototype mutation".to_owned());
}

/// The rules about what gives `target` a value, as an assignment or a pattern do, which ends with `write`.
pub(crate) fn target_rules(rules: &mut Rules<'_>, target: &Expr, write: Span) {
    if let Expr::Member(member) = bare(target) {
        write_rules(rules, member, write);
    }
}

/// The same for the target `member`.
fn write_rules(rules: &mut Rules<'_>, member: &MemberExpr, write: Span) {
    crate::tuple_rules::written(rules, member);
    assign_rules(rules, member, write);
    crate::method_writes::assign_rule(rules, member);
}

/// An assignment to `member`: to `globalThis`, to a prototype, or of a field the object's type does not have.
fn assign_rules(rules: &mut Rules<'_>, member: &MemberExpr, assign: Span) {
    let from_obj = offset(member.obj.span().hi);
    let end = offset(assign.hi);
    let (obj, cast) = match strip(&member.obj) {
        Expr::TsAs(cast) => (strip(&cast.expr), true),
        Expr::TsTypeAssertion(cast) => (strip(&cast.expr), true),
        obj => (obj, false),
    };
    if rules.is_global(obj, "globalThis") {
        let message = "writing to 'globalThis' shares state through a global".to_owned();
        rules.emit("strict::global-write", from_obj, end, message, "write to 'globalThis'".to_owned());
        rules.settled.push(obj.span());
        return;
    }
    let field = match &member.prop {
        MemberProp::Ident(name) => name.sym.to_string(),
        _ => return,
    };
    if field == "__proto__"
        || matches!(obj, Expr::Member(inner) if matches!(&inner.prop, MemberProp::Ident(p) if &*p.sym == "prototype"))
    {
        prototype(rules, assign);
        return;
    }
    if cast
        && let Some(ty) = rules.type_of(obj)
        && let Type::Object { properties, .. } = rules.program.types.get(ty)
        && !properties.iter().any(|p| p.name == field)
    {
        let owner = rules.source(obj.span()).to_owned();
        let message = format!("the assignment adds the field '{field}', which the type of '{owner}' does not have");
        let label = format!("'{field}' is not a field of '{owner}'");
        rules.emit("strict::add-property", from_obj, end, message, label);
    }
}

/// `f.arguments` and `f.caller` of a function, which say how it was called.
fn call_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let MemberProp::Ident(name) = &member.prop else { return };
    let is_of_call = matches!(&*name.sym, "arguments" | "caller");
    let has_none = rules.type_of(&Expr::Member(member.clone())) == Some(well_known::ERROR);
    let Some(object) = rules.type_of(&member.obj).filter(|_| is_of_call && has_none) else { return };
    if crate::detached::is_function(&mut rules.program.types.clone(), object) {
        let message = format!("a function does not have the '{}' of its last call", name.sym);
        rules.emit_at("strict::arguments", name.span, message, format!("'{}'", name.sym));
    }
}

/// A read of `__proto__`.
fn member_rules(rules: &mut Rules<'_>, member: &MemberExpr) {
    if matches!(&member.prop, MemberProp::Ident(p) if &*p.sym == "__proto__") {
        prototype(rules, member.span);
    }
    if let (true, MemberProp::Ident(name)) = (rules.is_global(&member.obj, "globalThis"), &member.prop) {
        named_rule(rules, &name.sym, member.span);
    }
    call_rule(rules, member);
    annex_b::member_rule(rules, member);
    crate::tuple_rules::member_rule(rules, member);
    crate::module_values::member_rule(rules, member);
}

/// `(0, eval)(…)`: a sequence that ends with the global `eval`.
fn is_indirect_eval(rules: &Rules<'_>, callee: &Expr) -> bool {
    matches!(callee, Expr::Seq(seq) if seq.exprs.last().is_some_and(|last| rules.is_global(last, "eval")))
}

/// Whether `expr` is `global.member`, with `global` the global of that name.
fn is_global_member(rules: &Rules<'_>, expr: &Expr, global: &str, member: &str) -> bool {
    matches!(strip(expr), Expr::Member(m)
        if rules.is_global(&m.obj, global) && matches!(&m.prop, MemberProp::Ident(p) if &*p.sym == member))
}

/// Whether `expr` is a member of the global `global`.
fn is_member_of_global(rules: &Rules<'_>, expr: &Expr, global: &str) -> bool {
    matches!(strip(expr), Expr::Member(m) if rules.is_global(&m.obj, global))
}

/// Whether `call` is `Object.freeze(…)`.
pub(crate) fn is_freeze(rules: &Rules<'_>, call: &CallExpr) -> bool {
    matches!(&call.callee, Callee::Expr(callee) if is_global_member(rules, callee, "Object", "freeze"))
}

/// The writes to module-level bindings in a function: each with its span and the name written.
pub(crate) struct ModuleWrites<'r, 'a> {
    pub rules: &'r Rules<'a>,
    pub found: Vec<(Span, String)>,
}

impl ModuleWrites<'_, '_> {
    /// Notes that what is at `span` writes `name`, when it is a binding of the module.
    fn write(&mut self, name: &Ident, span: Span) {
        let program = self.rules.program;
        let symbol = program.symbol_of(self.rules.file, name);
        if symbol.is_some_and(|symbol| program.symbols[symbol].kind == SymbolKind::ModuleBinding) {
            self.found.push((span, name.sym.to_string()));
        }
    }

    /// The names that `object` writes without a key of their own, as `{ count }`.
    fn write_names(&mut self, object: &ObjectPat) {
        for prop in &object.props {
            if let ObjectPatProp::Assign(own) = prop {
                self.write(&own.key.id, own.key.id.span);
            }
        }
    }

    fn write_target(&mut self, target: &Expr, span: Span) {
        if let Expr::Ident(name) = bare(target) {
            self.write(name, span);
        }
    }
}

impl<'a> Visit<'a> for ModuleWrites<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Update(update) => self.write_target(&update.arg, update.span),
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => self.write(&binding.id, assign.span),
                AssignTarget::Pat(AssignTargetPat::Object(object)) => self.write_names(object),
                left => {
                    if let Some(target) = target(left) {
                        self.write_target(target, assign.span);
                    }
                }
            },
            _ => {}
        }
        walk_expr(self, expr);
    }

    // The variables that a declaration makes are of the function.
    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Ident(binding) => self.write(&binding.id, binding.id.span),
            Pat::Expr(target) => self.write_target(target, target.span()),
            Pat::Object(object) => self.write_names(object),
            _ => {}
        }
        walk_pat(self, pat);
    }
}

/// A cast rt cannot check at run time (`strict::unchecked-cast`): neither to a supertype, which needs no check, nor
/// to a member of a union, which rt checks.
fn cast_rule(rules: &mut Rules<'_>, cast: &Expr, inner: &Expr, span: Span) {
    let (Some(from), Some(to)) = (rules.type_of(inner), rules.type_of(cast)) else { return };
    let error = well_known::ERROR;
    if from == error || to == error {
        return;
    }
    let program = rules.program;
    let scratch = rules.scratch.get_or_insert_with(|| program.types.clone());
    let mut relations = crate::relate::Relations::default();
    let upcast = relations.assignable(scratch, from, to);
    // What a union holds tells whether it is one of the members that fit.
    let members = if matches!(scratch.get(from), Type::Union(_)) { scratch.members(from) } else { Vec::new() };
    let member = members.iter().any(|member| relations.assignable(scratch, *member, to));
    let types = &rules.program.types;
    // A downcast to a subclass of the value's class, or of one of its members, is checked at run time.
    let downcast = rules.program.class_of_instance(to).is_some_and(|class| {
        types
            .members(from)
            .iter()
            .any(|m| rules.program.class_of_instance(*m).is_some_and(|a| rules.program.derives(class, a)))
    });
    if upcast || member || downcast {
        return;
    }
    let label = format!("cast from '{}' to '{}'", rules.type_name(from), rules.type_name(to));
    rules.emit_at("strict::unchecked-cast", span, "a cast that rt cannot check at run time".to_owned(), label);
}

/// String conversions of objects (`strict::object-coercion`); arithmetic on one is a type error.
fn coercion_rules(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Tpl(template) => {
            for part in &template.exprs {
                coercion_rule(rules, part, true);
            }
        }
        Expr::Bin(binary) if binary.op == rtc_swc::ast::BinaryOp::Add => {
            let strings = |e: &Expr| {
                rules.type_of(e).is_some_and(|t| {
                    matches!(rules.program.types.get(t), Type::String | Type::Template { .. } | Type::StringLiteral(_))
                })
            };
            if strings(&binary.left) || strings(&binary.right) {
                coercion_rule(rules, &binary.left, false);
                coercion_rule(rules, &binary.right, false);
            }
        }
        _ => {}
    }
}

/// The class of an instance that converts to `"[object Object]"`: one without a `toString` method.
fn class_without_to_string(rules: &Rules<'_>, expr: &Expr) -> Option<String> {
    let ty = rules.type_of(expr)?;
    let class = rules.program.class_of_instance(ty)?;
    let converts = |name: &str| matches!(name, "toString" | "[Symbol.toPrimitive]" | "[Symbol.toStringTag]");
    let has = matches!(rules.program.types.get(ty), Type::Object { properties, .. } if properties.iter().any(|p| converts(&p.name)));
    (!has).then(|| rules.program.classes[class].name.clone())
}

/// A string conversion of an instance of a class without `toString` (`strict::object-coercion`); in a template, the
/// span holds the `${…}` around the value.
fn coercion_rule(rules: &mut Rules<'_>, expr: &Expr, in_template: bool) {
    let Some(class) = class_without_to_string(rules, expr) else { return };
    let (lo, hi) = (offset(expr.span().lo), offset(expr.span().hi));
    let (start, end) = if in_template {
        let before =
            rules.text.get(..lo as usize).and_then(|t| t.rfind("${")).map_or(lo, |i| u32::try_from(i).unwrap_or(lo));
        let after = rules
            .text
            .get(hi as usize..)
            .and_then(|t| t.find('}'))
            .map_or(hi, |i| hi + u32::try_from(i).unwrap_or(0) + 1);
        (before, after)
    } else {
        (lo, hi)
    };
    let message = format!("'{class}' has no 'toString' and is not a plain object");
    let label = format!("string conversion of '{}'", rules.source(expr.span()));
    rules.emit("strict::object-coercion", start, end, message, label);
}

/// The rules over the instantiation a call or a `new` at `span` makes: `unknown` written as a type argument
/// (`strict::unknown-escape`), and a generic function that instantiates itself with a type built from its own type
/// parameter (`strict::generic-depth`).
fn generic_rules(rules: &mut Rules<'_>, span: Span) {
    let Some(instantiation) = rules.program.instantiation_at(rules.file, span).cloned() else { return };
    let generic = rules.program.symbols[instantiation.generic].name.clone();
    if instantiation.explicit
        && let Some(i) = instantiation.arguments.iter().position(|a| *a == well_known::UNKNOWN)
    {
        let parameter = instantiation.parameters.get(i).cloned().unwrap_or_default();
        let message = "'unknown' instantiates a generic and reaches a value of it".to_owned();
        let label = format!("'unknown' as '{parameter}' of '{generic}'");
        rules.emit_at("strict::unknown-escape", span, message, label);
    }
    let inside_itself = rules.function_names.last().is_some_and(|f| *f == generic);
    let types = &rules.program.types;
    let growing =
        instantiation.arguments.iter().find(|a| !matches!(types.get(**a), Type::Param(_)) && types.mentions_param(**a));
    if inside_itself && let Some(argument) = growing {
        let shown = types.display(*argument);
        let message = format!("'{generic}' instantiates itself more than 64 levels deep");
        let label = format!(
            "instantiates '{generic}' with '{shown}' inside '{generic}<{}>'",
            instantiation.parameters.join(", ")
        );
        rules.emit_at("strict::generic-depth", span, message, label);
    }
}

/// The rules of an object literal, which is the expression `expr`.
fn object_rules(rules: &mut Rules<'_>, expr: &Expr, object: &rtc_swc::ast::ObjectLit) {
    spread_rules(rules, object);
    crate::computed_names::check(rules, object);
    crate::module_values::shorthand_rule(rules, object);
    if let Some(ty) = rules.type_of(expr) {
        crate::generic_members::check(rules, object, ty);
        annex_b::literal_rule(rules, object, ty);
    }
}

/// Reports a spread of `expr`, an object of a class of the library with methods, as a `Map`: its members are of the class.
/// The fields of an error are of its own, and an interface without methods, as `CryptoKey`, may be a literal.
fn library_spread(rules: &mut Rules<'_>, expr: &Expr, span: Span) {
    let Some(ty) = rules.type_of(expr) else { return };
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let named = crate::detached::holders(types, ty).into_iter().find_map(|ty| {
        let (interface, _) = program.library_interface_in(types, ty)?;
        let is_class = |class: &&crate::ir::ClassIr| class.name == interface && program.is_core(class.file);
        let class = program.classes.iter().find(is_class)?;
        let members = types.object_properties(class.instance).unwrap_or_default();
        // A program cannot name the members of the library that end in `$`.
        let is_shared = |member: &&crate::intern::Property| {
            member.place == crate::intern::Place::Prototype && !member.name.ends_with('$')
        };
        let mut shared = members.iter().filter(is_shared);
        let has_methods = shared.any(|member| crate::detached::is_function(types, member.ty));
        (has_methods && class.name != crate::method_writes::ITERATOR && !program.declares_errors(class.file))
            .then(|| class.name.clone())
    });
    if let Some(name) = named {
        let message = format!("the members of a '{name}' are of its class, and a spread copies none");
        let label = format!("spread of '{}'", rules.source(expr.span()));
        rules.emit_at("strict::object-spread", span, message, label);
    }
}

/// A spread of a value whose type is a type parameter or `unknown` (`strict::object-spread`).
fn spread_rules(rules: &mut Rules<'_>, object: &rtc_swc::ast::ObjectLit) {
    for prop in &object.props {
        let rtc_swc::ast::PropOrSpread::Spread(spread) = prop else { continue };
        let span = Span { lo: spread.dot3_token.lo, hi: spread.expr.span().hi };
        spread_rule(rules, &spread.expr, span);
    }
}

/// The same for `expr`, whose properties the object of `...expr` or of `Object.assign` gets, reported at `span`.
fn spread_rule(rules: &mut Rules<'_>, expr: &Expr, span: Span) {
    crate::class_values::spread(rules, expr, span);
    library_spread(rules, expr, span);
    let Some(ty) = rules.type_of(expr) else { return };
    let of = match rules.program.types.get(ty) {
        Type::Param(_) => format!("of the type parameter '{}'", rules.program.types.display(ty)),
        Type::Unknown => "of type 'unknown'".to_owned(),
        _ => return,
    };
    let label = format!("spread of '{}', {of}", rules.source(expr.span()));
    rules.emit_at("strict::object-spread", span, "the object spread has no known type".to_owned(), label);
}
