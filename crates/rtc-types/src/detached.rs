//! The methods of a value that rt holds without a class (a string, a number, an array, a promise, a function) and the
//! ones that `std/lang/` writes with type parameters of their own, as `Map.prototype.get`. A call of one of them is a
//! call of its code. There is no function that a constant could hold, so any other read is an error
//! (`strict::detached-method`), and `typeof` gives its text.

use rtc_swc::ast::{Expr, Lit, MemberExpr, MemberProp, ObjectPat, ObjectPatProp, OptChainBase, UnaryOp};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk_mut::change_expressions;

use crate::global_object::text;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::{ModuleIr, Program};
use crate::strict_rules::{Rules, strip};

/// The members of those values that are no methods.
const DATA: [&str; 7] = ["description", "groups", "index", "indices", "input", "length", "raw"];

/// The property that the classes of typed arrays have, and no other class of the library.
const ELEMENT_SIZE: &str = "BYTES_PER_ELEMENT";

/// The functions of `Array` that make an object of the class they are called on.
const MAKERS_OF_ARRAY: [&str; 3] = ["from", "fromAsync", "of"];

/// The members of a class that are no methods.
const OF_CLASSES: [&str; 2] = ["length", "name"];

/// The methods that every function has.
const OF_FUNCTIONS: [&str; 4] = ["apply", "bind", "call", "toString"];

/// The methods that every object has.
const OF_OBJECTS: [&str; 6] =
    ["hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"];

/// What declares the method that a member names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Owner {
    /// The runtime, for a value without a class.
    Runtime(&'static str),
    /// An interface of the library, by its name.
    Library(String),
}

/// Who declares the method `name` of a value of type `ty`; none for a member of the program and for one that is no
/// method.
fn owner(program: &Program, types: &mut Interner, ty: TypeId, name: &str) -> Option<Owner> {
    if types.promised(ty).is_some() {
        return Some(Owner::Runtime("a promise"));
    }
    if let Some((interface, _)) = program.library_interface_in(types, ty) {
        return Some(Owner::Library(interface.to_owned()));
    }
    let expanded = types.expand(ty);
    let is_data = DATA.contains(&name) || crate::enum_constants::is_number_name(name);
    let of_value = |what| (!is_data).then_some(Owner::Runtime(what));
    match types.get(expanded) {
        ty if ty.is_text() => of_value("a string"),
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => of_value("a number"),
        Type::Boolean | Type::BooleanLiteral(_) => of_value("a boolean"),
        Type::BigInt | Type::BigIntLiteral(_) => of_value("a bigint"),
        Type::Symbol => of_value("a symbol"),
        Type::Array { .. } | Type::Tuple { .. } => of_value("an array"),
        Type::Object { properties, calls } => {
            let is_there = properties.iter().any(|property| property.name == name);
            let known: &[&str] = if calls.is_empty() { &OF_OBJECTS } else { &OF_FUNCTIONS };
            let what = if calls.is_empty() { "an object" } else { "a function" };
            (!is_there && known.contains(&name)).then_some(Owner::Runtime(what))
        }
        _ => None,
    }
}

/// Whether `name` is a method of a value of type `ty` that rt holds without a class.
pub(crate) fn is_of_runtime(program: &Program, types: &mut Interner, ty: TypeId, name: &str) -> bool {
    matches!(owner(program, types, ty, name), Some(Owner::Runtime(_)))
}

/// Whether the class of `std/` for the interface `interface` writes its method `name` with type parameters.
fn is_generic(program: &Program, types: &mut Interner, interface: &str, name: &str) -> bool {
    let class = program.classes.iter().find(|class| class.name == interface && program.is_core(class.file));
    let Some(properties) = class.and_then(|class| types.object_properties(class.instance)) else { return false };
    let method = properties.into_iter().find(|property| property.name == name);
    method.is_some_and(|method| match types.get(method.ty) {
        Type::Object { calls, .. } => calls.iter().any(|call| !call.type_params.is_empty()),
        _ => false,
    })
}

/// The members of the type `ty` that have members of their own.
pub(crate) fn holders(types: &Interner, ty: TypeId) -> Vec<TypeId> {
    let bound = |ty: TypeId| match types.get(ty) {
        Type::Param(param) => types.members(types.constraint(*param).unwrap_or(ty)),
        _ => vec![ty],
    };
    let held = types.members(ty).into_iter().flat_map(bound);
    held.filter(|ty| !matches!(types.get(*ty), Type::Null | Type::Undefined)).collect()
}

/// The name that `prop` writes.
pub(crate) fn written(prop: &MemberProp) -> Option<String> {
    match prop {
        MemberProp::Ident(name) => Some(name.sym.to_string()),
        MemberProp::Computed(key) => match strip(&key.expr) {
            Expr::Lit(Lit::Str(name)) => name.value.as_str().map(str::to_owned),
            _ => None,
        },
        MemberProp::PrivateName(_) => None,
    }
}

/// Whether a value of type `ty` is always a function.
pub(crate) fn is_function(types: &mut Interner, ty: TypeId) -> bool {
    let ty = types.expand(ty);
    types.members(ty).into_iter().all(|member| {
        let member = types.expand(member);
        matches!(types.get(member), Type::Object { calls, .. } if !calls.is_empty())
    })
}

/// The member that `expr` reads, after a `.` or after a `?.`.
fn read(expr: &Expr) -> Option<&MemberExpr> {
    match strip(expr) {
        Expr::Member(member) => Some(member),
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(member),
            OptChainBase::Call(_) => None,
        },
        _ => None,
    }
}

/// Notes the methods that `expr` calls and those whose `typeof` it asks for, and reports one that it reads for anything
/// else.
pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Call(call) => {
            if let rtc_swc::ast::Callee::Expr(callee) = &call.callee {
                settle(rules, callee);
            }
        }
        Expr::TaggedTpl(tagged) => settle(rules, &tagged.tag),
        Expr::Unary(unary) if unary.op == UnaryOp::TypeOf => {
            if let Expr::Member(member) = strip(&unary.arg)
                && has_text(rules.program, rules.file, member)
            {
                rules.settled.push(member.span);
            }
        }
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Call(call) => settle(rules, &call.callee),
            OptChainBase::Member(member) if !rules.settled.contains(&chain.span) => value(rules, member, chain.span),
            OptChainBase::Member(_) => {}
        },
        Expr::Member(member) => {
            if !rules.settled.contains(&member.span) {
                value(rules, member, member.span);
            }
            borrowed_rule(rules, member);
        }
        _ => {}
    }
}

fn settle(rules: &mut Rules<'_>, callee: &Expr) {
    if read(callee).is_some() {
        rules.settled.push(strip(callee).span());
    }
}

/// Reports `member`, read at `span` as a value, when it is one of those methods.
fn value(rules: &mut Rules<'_>, member: &MemberExpr, span: Span) {
    let is_known = rules.is_reported(span) || rules.inherited.asked.contains(&member.span);
    let Some(name) = written(&member.prop).filter(|_| !is_known) else { return };
    let Some(object) = rules.type_of(&member.obj) else { return };
    if makes_of_global(rules, &member.obj, object, &name) {
        return report_maker(rules, &member.obj, &name, span);
    }
    report(rules, object, &name, span);
}

/// Whether the member `name` of `owner`, of type `object`, makes an object of the class that it is called on.
fn makes_of_global(rules: &mut Rules<'_>, owner: &Expr, object: TypeId, name: &str) -> bool {
    !OF_CLASSES.contains(&name) && rules.is_global(owner, "Promise") || makes_of_receiver(rules, object, name)
}

fn report_maker(rules: &mut Rules<'_>, owner: &Expr, name: &str, span: Span) {
    let owner = rules.source(owner.span()).to_owned();
    let message = format!("the method '{name}' makes an object of the class that it is called on");
    rules.emit_at("strict::detached-method", span, message, format!("call it on '{owner}'"));
}

/// Reports the `Array.of` of `Array.of.call(Other)`, `Array.of.apply(…)` and `Array.of.bind(…)`.
fn borrowed_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let is_borrow = matches!(&member.prop, MemberProp::Ident(name) if ["apply", "bind", "call"].contains(&&*name.sym));
    let Expr::Member(borrowed) = strip(&member.obj) else { return };
    let Some(name) = written(&borrowed.prop).filter(|name| MAKERS_OF_ARRAY.contains(&name.as_str())) else { return };
    if is_borrow && rules.is_global(&borrowed.obj, "Array") && !rules.is_reported(borrowed.span) {
        report_maker(rules, &borrowed.obj, &name, borrowed.span);
    }
}

/// Whether `name` is `from` or `of` of a class of typed arrays, of type `ty`, which call the class that they are read of.
/// In JavaScript too, they do nothing without that class.
fn makes_of_receiver(rules: &mut Rules<'_>, ty: TypeId, name: &str) -> bool {
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    ["from", "of"].contains(&name)
        && holders(types, ty).into_iter().any(|ty| {
            let properties = types.object_properties(ty).unwrap_or_default();
            properties.iter().any(|property| property.name == ELEMENT_SIZE)
                && properties.iter().any(|property| property.name == name)
        })
}

/// The members that `pattern` takes out of an object by their names, each with its place.
pub(crate) fn names(pattern: &ObjectPat) -> Vec<(String, Span)> {
    let name = |prop: &ObjectPatProp| match prop {
        ObjectPatProp::KeyValue(pair) => Some((crate::classes::prop_name(&pair.key)?, pair.key.span())),
        ObjectPatProp::Assign(assign) => Some((assign.key.sym.to_string(), assign.key.span)),
        ObjectPatProp::Rest(_) => None,
    };
    pattern.props.iter().filter_map(name).collect()
}

/// Reports the methods that `pattern` takes out of an object.
pub(crate) fn pattern_rule(rules: &mut Rules<'_>, pattern: &ObjectPat) {
    let Some(object) = rules.program.context_of(rules.file, pattern.span) else { return };
    for (name, span) in names(pattern) {
        report(rules, object, &name, span);
    }
}

/// Reports the functions that `pattern` takes out of `global` and that make an object of the class they are called on.
pub(crate) fn global_rule(rules: &mut Rules<'_>, pattern: &ObjectPat, global: &Expr) {
    let Some(object) = rules.type_of(global) else { return };
    for (name, span) in names(pattern) {
        if makes_of_global(rules, global, object, &name) {
            report_maker(rules, global, &name, span);
        }
    }
}

fn report(rules: &mut Rules<'_>, object: TypeId, name: &str, span: Span) {
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let found = holders(types, object).into_iter().find_map(|ty| match owner(program, types, ty, name)? {
        Owner::Runtime(what) => Some(what.to_owned()),
        Owner::Library(interface) => {
            is_generic(program, types, &interface, name).then(|| format!("a value of type '{interface}'"))
        }
    });
    if let Some(what) = found {
        let message = format!("the method '{name}' of {what} is no value that a program can hold");
        rules.emit_at("strict::detached-method", span, message, "read without a call".to_owned());
    }
}

/// Whether `typeof member` is `"function"` whatever the object: a method that the library declares.
fn has_text(program: &Program, file: usize, member: &MemberExpr) -> bool {
    let Some(name) = written(&member.prop) else { return false };
    let read = program.type_of(file, &Expr::Member(member.clone()));
    let mut types = program.types.clone();
    // The library gives no type to some of the methods of every object.
    if !read
        .is_some_and(|ty| ty == well_known::ERROR && OF_OBJECTS.contains(&name.as_str()) || is_function(&mut types, ty))
    {
        return false;
    }
    if is_global(program, file, &member.obj) {
        return true;
    }
    let Some(object) = program.type_of(file, &member.obj) else { return false };
    let holders = holders(&types, object);
    !holders.is_empty() && holders.into_iter().all(|ty| owner(program, &mut types, ty, &name).is_some())
}

fn is_global(program: &Program, file: usize, expr: &Expr) -> bool {
    matches!(strip(expr), Expr::Ident(name) if program.symbol_of(file, name).is_none())
}

/// Makes each `typeof` of one of those methods in `modules` the text it gives, after the object it is read of.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    for module in modules {
        let file = module.file;
        change_expressions(&mut module.ast, &mut |expr| {
            let Expr::Unary(unary) = &*expr else { return };
            let Expr::Member(member) = strip(&unary.arg) else { return };
            if unary.op != UnaryOp::TypeOf || !has_text(program, file, member) {
                return;
            }
            let given = text("function", unary.span);
            program.set_type(file, &given, well_known::STRING);
            let is_plain = is_global(program, file, &member.obj) || matches!(strip(&member.obj), Expr::Ident(_));
            if is_plain {
                *expr = given;
                return;
            }
            let exprs = vec![member.obj.clone(), Box::new(given)];
            let both = Expr::Seq(rtc_swc::ast::SeqExpr { span: unary.span, exprs });
            program.set_type(file, &both, well_known::STRING);
            *expr = both;
        });
    }
}
