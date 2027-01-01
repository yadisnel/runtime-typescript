//! What a program reads of a class that a value holds. The code of a static member is of one class, so the value has to
//! say which one it is (`strict::class-value`): the name of the class does, and so does a constant or a parameter of a
//! class of a module that no other extends. A copy of all the static fields is an error (`strict::object-spread`).

use rtc_swc::ast::{AssignTarget, AssignTargetPat, Decl, DefaultDecl, Expr, MemberExpr, ModuleDecl, ModuleItem};
use rtc_swc::ast::{ObjectPat, ObjectPatProp, OptChainBase, Pat, Stmt, VarDecl};
use rtc_swc::common::{DUMMY_SP, Span, Spanned};

use crate::classes::prop_name;
use crate::detached::written;
use crate::intern::{Interner, Type, TypeId};
use crate::ir::{ClassIr, Program, SymbolId};
use crate::strict_rules::{Rules, strip};

/// How many type parameters may extend one another.
const HOPS: usize = 16;

/// The types that a value of type `ty` may be of, with what a type parameter extends in its place.
fn held(types: &Interner, ty: TypeId, hops: usize) -> Vec<TypeId> {
    let bound = |member: TypeId| match types.get(member) {
        Type::Param(param) if hops > 0 => {
            types.constraint(*param).map_or_else(|| vec![member], |bound| held(types, bound, hops - 1))
        }
        _ => vec![member],
    };
    types.members(ty).into_iter().flat_map(bound).collect()
}

impl Program {
    /// The class whose value has the type `ty`: the one of the class itself, or of `Box<string>`, which has its
    /// `prototype`. `types` is the table of `ty`: the one of the program, or a copy with more types.
    #[must_use]
    pub fn class_held(&self, types: &Interner, ty: TypeId) -> Option<usize> {
        let own = self.classes.iter().position(|class| class.value == ty);
        own.or_else(|| {
            let prototype = types.prototype(ty)?;
            // The one of `Box<string>` is a `Box<any>`, whose class has another type: both are of one generic type.
            let generic = |ty: TypeId| types.reference_of(ty).map(|(generic, _)| generic);
            let of = generic(prototype);
            let is_it = |own: TypeId| own == prototype || of.is_some() && generic(own) == of;
            self.classes.iter().position(|class| types.prototype(class.value).is_some_and(is_it))
        })
    }
}

/// A class of the program that a value of type `ty` may be, and whether it can be nothing else.
fn class_of(program: &Program, ty: TypeId) -> Option<(usize, bool)> {
    let held = held(&program.types, ty, HOPS);
    let is_it =
        |ty: &TypeId| program.class_held(&program.types, *ty).filter(|class| program.classes[*class].library.is_none());
    held.iter().find_map(is_it).map(|class| (class, held.len() == 1))
}

/// The class that the initializer of a constant of a module is.
fn literal(decl: &VarDecl) -> impl Iterator<Item = (Span, Span)> {
    decl.decls.iter().filter_map(|one| match (&one.name, one.init.as_deref().map(strip)) {
        (Pat::Ident(name), Some(Expr::Class(class))) => {
            Some((name.id.span, class.ident.as_ref().map_or(class.class.span, |own| own.span)))
        }
        _ => None,
    })
}

/// The names of the module of `class` that are the class: its own, and the constants that its expression is given to.
/// None for a class that is made each time that its code runs.
fn names(program: &Program, class: &ClassIr) -> Vec<Span> {
    let Some(module) = program.module(class.file) else { return Vec::new() };
    let named = |decl: &Decl| match decl {
        Decl::Class(own) if own.ident.span == class.decl => vec![class.decl],
        Decl::Var(var) => literal(var).filter(|(_, own)| *own == class.decl).map(|(name, _)| name).collect(),
        _ => Vec::new(),
    };
    let of_item = |item: &ModuleItem| match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => named(decl),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => named(&export.decl),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
            DefaultDecl::Class(own) => match &own.ident {
                Some(name) if name.span == class.decl => vec![class.decl],
                None if own.class.span == class.decl => vec![DUMMY_SP],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    module.ast.body.iter().flat_map(of_item).collect()
}

/// The symbol that `expr` names: a binding, or what a module exports.
fn symbol(program: &Program, file: usize, expr: &Expr) -> Option<SymbolId> {
    match strip(expr) {
        Expr::Ident(name) => Some(program.target_of(program.symbol_of(file, name)?)),
        Expr::Member(member) => {
            let module = program.symbols[symbol(program, file, &member.obj)?].namespace?;
            let name = written(&member.prop)?;
            let exports = &program.module(module)?.export_symbols;
            exports.iter().find(|(own, _)| *own == name).map(|(_, symbol)| program.target_of(*symbol))
        }
        _ => None,
    }
}

/// Whether the code knows that `expr` is `class`.
fn is_known(program: &Program, file: usize, expr: &Expr, class: usize) -> bool {
    let of = &program.classes[class];
    if let Expr::This(_) = strip(expr) {
        return true;
    }
    let names = names(program, of);
    let is_name = symbol(program, file, expr).is_some_and(|symbol| {
        let symbol = &program.symbols[symbol];
        symbol.file == of.file && (symbol.decl == of.decl || names.contains(&symbol.decl))
    });
    is_name || matches!(strip(expr), Expr::Ident(_)) && is_only(program, class)
}

/// Whether a value of the type of `class` is always that class: a module declares it, and no class extends it.
fn is_only(program: &Program, class: usize) -> bool {
    let extends = |other: usize| other != class && program.derives(other, class);
    !names(program, &program.classes[class]).is_empty() && !(0..program.classes.len()).any(extends)
}

/// Looks at what `expr` reads and copies of a class.
pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Member(member) => member_rule(rules, member),
        Expr::OptChain(chain) => {
            if let OptChainBase::Member(member) = chain.base.as_ref() {
                member_rule(rules, member);
            }
        }
        Expr::Assign(assign) => {
            if let Some(member) = crate::strict_rules::assigned_member(&assign.left) {
                member_rule(rules, member);
            } else if let AssignTarget::Pat(AssignTargetPat::Object(pattern)) = &assign.left {
                known_pattern(rules, pattern, &assign.right);
                pattern_rule(rules, pattern);
            }
        }
        _ => {}
    }
}

fn member_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let program = rules.program;
    let Some((class, is_alone)) = rules.type_of(&member.obj).and_then(|ty| class_of(program, ty)) else { return };
    let Some(name) = written(&member.prop) else { return };
    if !is_alone || !is_known(program, rules.file, &member.obj, class) {
        report(rules, class, &name, member.span);
    }
}

/// Notes the patterns of `decl` that take apart a class that the code knows.
pub(crate) fn declared(rules: &mut Rules<'_>, decl: &VarDecl) {
    for one in &decl.decls {
        if let (Pat::Object(pattern), Some(init)) = (&one.name, &one.init) {
            known_pattern(rules, pattern, init);
        }
    }
}

fn known_pattern(rules: &mut Rules<'_>, pattern: &ObjectPat, given: &Expr) {
    let class = rules.type_of(given).and_then(|ty| class_of(rules.program, ty));
    if class.is_some_and(|(class, is_alone)| is_alone && is_known(rules.program, rules.file, given, class)) {
        rules.settled.push(pattern.span);
    }
}

pub(crate) fn pattern_rule(rules: &mut Rules<'_>, pattern: &ObjectPat) {
    let program = rules.program;
    let Some(object) = program.context_of(rules.file, pattern.span) else { return };
    let class = class_of(program, object);
    let is_known = class
        .is_none_or(|(class, is_alone)| rules.settled.contains(&pattern.span) || is_alone && is_only(program, class));
    for prop in &pattern.props {
        let (name, span) = match prop {
            ObjectPatProp::KeyValue(pair) => (prop_name(&pair.key), pair.key.span()),
            ObjectPatProp::Assign(assign) => (Some(assign.key.sym.to_string()), assign.key.span),
            ObjectPatProp::Rest(rest) => {
                if class.is_some() {
                    copied(rules, rest.span, "the rest of a class".to_owned());
                }
                continue;
            }
        };
        if let (Some((class, _)), Some(name), false) = (class, name, is_known) {
            report(rules, class, &name, span);
        }
    }
}

/// Reports a spread of `expr` when it may be a class.
pub(crate) fn spread(rules: &mut Rules<'_>, expr: &Expr, span: Span) {
    let program = rules.program;
    if rules.type_of(expr).is_some_and(|ty| class_of(program, ty).is_some()) {
        let label = format!("spread of '{}', a class", rules.source(expr.span()));
        copied(rules, span, label);
    }
}

fn copied(rules: &mut Rules<'_>, span: Span, label: String) {
    let message = "the static fields of a class are no object to copy".to_owned();
    rules.emit_at("strict::object-spread", span, message, label);
}

/// Reports the static member `name` of `class` at `span`. The members that every function has are of other rules.
fn report(rules: &mut Rules<'_>, class: usize, name: &str, span: Span) {
    let of = &rules.program.classes[class];
    if rules.is_reported(span) || of.statics.iter().all(|property| property.name != name) {
        return;
    }
    let label = format!("static member '{name}' of a value of type 'typeof {}'", of.name);
    let message = "the code does not say which class this value holds".to_owned();
    rules.emit_at("strict::class-value", span, message, label);
}
