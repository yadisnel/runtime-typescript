//! The globals that rt builds into the compiler, as `Math` and `Array`. No object holds their members, so a program names
//! one of them, calls the global or takes its members out with a pattern, and any other use is an error
//! (`strict::global-object`). `Object(value)` and `new Object(value)` are the value, and an empty object without one.

use rtc_swc::ast::{
    BinExpr, BinaryOp, BindingIdent, Callee, Decl, Expr, ExprOrSpread, Ident, IdentName, MemberExpr, MemberProp,
    ObjectLit, ObjectPatProp, Pat, Prop, PropName, PropOrSpread, Stmt, UnaryOp, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk_mut::{Change, change_module};

use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::{ModuleIr, Program};
use crate::strict_rules::{Rules, strip};

/// The globals that have no value in a program, each with what to write.
const WITHOUT_VALUE: [(&str, &str); 10] = [
    ("Array", "name one of its members, as 'Array.isArray', or write '(size) => new Array(size)'"),
    ("Intl", "name one of its members, as 'Intl.NumberFormat'"),
    ("JSON", "name one of its members, as 'JSON.parse'"),
    ("Math", "name one of its members, as 'Math.max'"),
    ("Object", "name one of its members, as 'Object.keys'"),
    ("Promise", "call one of its members, as 'Promise.resolve(value)'"),
    ("console", "name one of its members, as 'console.log'"),
    ("setInterval", "write '(run) => setInterval(run, 100)'"),
    ("setTimeout", "write '(run) => setTimeout(run, 100)'"),
    ("structuredClone", "write '(value) => structuredClone(value)'"),
];

/// The globals that are a function when a program holds them, and whose members are not of that function.
const FUNCTIONS: [&str; 3] = ["BigInt", "Number", "String"];

/// The global whose call gives its argument.
const OBJECT: &str = "Object";

/// Notes the uses of those globals that rt has, and reports `expr` when it is any other.
pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    let used = match expr {
        Expr::Member(member) => &*member.obj,
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => &**callee,
            _ => return,
        },
        Expr::New(new) => &*new.callee,
        Expr::Unary(unary) if unary.op == UnaryOp::TypeOf => &*unary.arg,
        Expr::Bin(test) if test.op == BinaryOp::InstanceOf => &*test.right,
        Expr::Ident(name) => return name_rule(rules, name),
        Expr::Object(object) => return shorthand_rule(rules, object),
        _ => return,
    };
    settle(rules, used);
}

/// Notes that `used`, when it is one of those globals, is where rt has it or where another rule reports it.
pub(crate) fn settle(rules: &mut Rules<'_>, used: &Expr) {
    if let Expr::Ident(name) = strip(used)
        && !rules.is_bound(name)
    {
        rules.settled.push(name.span);
    }
}

/// Reports the globals that `object` holds by their names alone, as `{ Math }`.
fn shorthand_rule(rules: &mut Rules<'_>, object: &ObjectLit) {
    for prop in &object.props {
        if let PropOrSpread::Prop(prop) = prop
            && let Prop::Shorthand(name) = &**prop
        {
            name_rule(rules, name);
        }
    }
}

fn name_rule(rules: &mut Rules<'_>, name: &Ident) {
    let Some((global, instead)) = WITHOUT_VALUE.iter().find(|(global, _)| *global == &*name.sym) else { return };
    if !rules.is_bound(name) && !rules.settled.contains(&name.span) && !rules.is_reported(name.span) {
        let message = format!("no value holds the global '{global}'");
        rules.emit_at("strict::global-object", name.span, message, (*instead).to_owned());
    }
}

/// Notes the global whose members `declarator` takes out one by one.
pub(crate) fn pattern_rule(rules: &mut Rules<'_>, declarator: &VarDeclarator) {
    let Some(init) = declarator.init.as_deref().filter(|_| taken(&declarator.name).is_some()) else { return };
    settle(rules, init);
    if let (Pat::Object(pattern), Expr::Ident(name)) = (&declarator.name, strip(init))
        && !rules.is_bound(name)
    {
        crate::detached::global_rule(rules, pattern, init);
        crate::generic_reads::global_rule(rules, pattern, init);
    }
}

/// The names that `pattern` takes out of an object, each with its variable; none when it does anything else.
fn taken(pattern: &Pat) -> Option<Vec<(IdentName, BindingIdent)>> {
    let Pat::Object(pattern) = pattern else { return None };
    let name = |prop: &ObjectPatProp| match prop {
        ObjectPatProp::KeyValue(pair) => match (&pair.key, &*pair.value) {
            (PropName::Ident(key), Pat::Ident(name)) => Some((key.clone(), name.clone())),
            _ => None,
        },
        ObjectPatProp::Assign(own) if own.value.is_none() => {
            // The name is the variable's too, which the tables of the program find by its span.
            let span = Span { hi: own.key.id.span.lo, ..own.key.id.span };
            let key = IdentName { span, sym: own.key.id.sym.clone() };
            Some((key, own.key.clone()))
        }
        ObjectPatProp::Assign(_) | ObjectPatProp::Rest(_) => None,
    };
    pattern.props.iter().map(name).collect()
}

/// Makes each pattern that takes members out of one of those globals a variable for each member, and each call of
/// `Object` its value.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    for module in modules {
        change_module(&mut module.ast, &mut Values { program, file: module.file });
    }
}

struct Values<'p> {
    program: &'p mut Program,
    file: usize,
}

impl Change for Values<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        let (callee, args, span) = match &*expr {
            Expr::Call(call) => match &call.callee {
                Callee::Expr(callee) => (callee, call.args.as_slice(), call.span),
                _ => return,
            },
            Expr::New(new) => (&new.callee, new.args.as_deref().unwrap_or_default(), new.span),
            _ => return,
        };
        if self.global(callee) != Some(OBJECT) {
            return;
        }
        let value = match args {
            [] => self.empty(span),
            [ExprOrSpread { spread: None, expr: value }] => self.object_of((**value).clone(), span),
            _ => return,
        };
        *expr = value;
    }

    fn decl(&mut self, decl: &mut Decl) -> Vec<Stmt> {
        if let Decl::Var(var) = decl {
            let decls = std::mem::take(&mut var.decls);
            var.decls = decls.into_iter().flat_map(|declarator| self.members(declarator)).collect();
        }
        Vec::new()
    }
}

impl Values<'_> {
    /// The name of the global that `expr` reads.
    fn global<'e>(&self, expr: &'e Expr) -> Option<&'e str> {
        let Expr::Ident(name) = strip(expr) else { return None };
        self.program.symbol_of(self.file, name).is_none().then_some(&*name.sym)
    }

    /// The variables of `declarator`, one for each member when it takes them out of one of those globals.
    fn members(&mut self, declarator: VarDeclarator) -> Vec<VarDeclarator> {
        let has_members = |name: &str| FUNCTIONS.contains(&name) || WITHOUT_VALUE.iter().any(|(own, _)| *own == name);
        let Some(global) = declarator.init.as_deref().filter(|init| self.global(init).is_some_and(has_members)) else {
            return vec![declarator];
        };
        let Some(names) = taken(&declarator.name) else { return vec![declarator] };
        let member = |(key, name): (IdentName, BindingIdent)| {
            let span = key.span;
            let ty = self.member_type(global, &key.sym);
            let member = MemberExpr { span, obj: Box::new(strip(global).clone()), prop: MemberProp::Ident(key) };
            let member = Expr::Member(member);
            if let Some(ty) = ty {
                self.program.set_type(self.file, &member, ty);
            }
            VarDeclarator { span, name: Pat::Ident(name), init: Some(Box::new(member)), definite: false }
        };
        names.into_iter().map(member).collect()
    }

    fn member_type(&mut self, global: &Expr, name: &str) -> Option<TypeId> {
        let ty = self.program.type_of(self.file, strip(global))?;
        let ty = self.program.types.expand(ty);
        let properties = self.program.types.object_properties(ty)?;
        properties.into_iter().find(|property| property.name == name).map(|property| property.ty)
    }

    fn empty(&mut self, span: Span) -> Expr {
        let object = Expr::Object(ObjectLit { span, props: Vec::new() });
        let ty = empty_type(&mut self.program.types);
        self.program.set_type(self.file, &object, ty);
        object
    }

    /// `value`, or an empty object where it is `null` or `undefined`.
    fn object_of(&mut self, value: Expr, span: Span) -> Expr {
        let Some(ty) = self.program.type_of(self.file, &value) else { return value };
        let held = self.program.types.members(ty);
        let is_missing = |ty: &TypeId| {
            matches!(self.program.types.get(*ty), Type::Null | Type::Undefined | Type::Unknown)
                || *ty == well_known::ERROR
        };
        if !held.iter().any(is_missing) {
            return value;
        }
        let empty = self.empty(value.span());
        let is_there = |ty: &TypeId| !matches!(self.program.types.get(*ty), Type::Null | Type::Undefined);
        let mut present: Vec<TypeId> = held.into_iter().filter(is_there).collect();
        present.push(empty_type(&mut self.program.types));
        let ty = self.program.types.union(&present);
        let op = BinaryOp::NullishCoalescing;
        let whole = Expr::Bin(BinExpr { span, op, left: Box::new(value), right: Box::new(empty) });
        self.program.set_type(self.file, &whole, ty);
        whole
    }
}

fn empty_type(types: &mut Interner) -> TypeId {
    types.intern(Type::Object { properties: Vec::new(), calls: Vec::new() })
}
