//! The functions with properties that are values. A property of a function is a variable, so what holds the
//! function has no way to reach it: where the name of the function is a value, an object with a getter and a setter of
//! each variable goes with it. `f` becomes `({ get total() { return f.total; }, set total(value) { … } }, f)`, a
//! sequence that the program marks and whose value is the function that has the object.

use std::collections::HashSet;

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, AssignTargetPat, BindingIdent, Expr, ExprStmt, Function, FunctionBody,
    GetterProp, Ident, IdentName, KeyValueProp, Lit, MemberExpr, ObjectLit, ObjectPat, ObjectPatProp, OptChainBase,
    Param, Pat, Prop, PropName, PropOrSpread, ReturnStmt, SeqExpr, SetterProp, SimpleAssignTarget, Stmt,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::flow::unparenthesized;
use crate::function_properties::written_name;
use crate::intern::{Property, TypeId};
use crate::ir::{Program, SymbolId, SymbolInfo, SymbolKind};
use crate::walk::{Visit, walk_expr, walk_pat};

/// Where the spans of the functions made here end: past any text, so that no function of the program has the same one.
const MADE: u32 = 1 << 31;

/// The functions of `Object` that give all the properties of a value.
const LISTINGS: [&str; 4] = ["entries", "getOwnPropertyNames", "keys", "values"];

/// What a program does with members, whatever the object is.
#[derive(Default)]
pub(crate) struct MemberNames {
    /// The names it may read.
    pub read: HashSet<String>,
    /// The names it writes.
    pub written: HashSet<String>,
    /// The places of the names that are no values: what a call calls, the tag of a template, or the object of
    /// a member.
    pub in_place: HashSet<Span>,
    /// Whether it lists the properties of a value, as `Object.keys` does, which reads every name.
    pub lists: bool,
}

/// Finds them in a module.
pub(crate) struct NamedMembers<'n> {
    /// Whether a member is the variable of a property.
    pub is_own: &'n dyn Fn(&MemberExpr) -> bool,
    pub names: MemberNames,
}

impl NamedMembers<'_> {
    /// Notes a member that is read, or written too.
    fn member(&mut self, member: &MemberExpr, is_written: bool) {
        self.keep(&member.obj);
        if (self.is_own)(member) {
            return;
        }
        let Some(name) = written_name(member) else { return };
        let is_of_object = matches!(unparenthesized(&member.obj), Expr::Ident(object) if &*object.sym == "Object");
        self.names.lists |= is_of_object && LISTINGS.contains(&name.as_str());
        if is_written {
            self.names.written.insert(name.clone());
        }
        self.names.read.insert(name);
    }

    fn write(&mut self, target: &Expr) {
        if let Expr::Member(member) = unparenthesized(target) {
            self.member(member, true);
        }
    }

    fn keep(&mut self, expr: &Expr) {
        self.names.in_place.insert(unparenthesized(expr).span());
    }

    fn pattern(&mut self, pattern: &ObjectPat) {
        for prop in &pattern.props {
            match prop {
                ObjectPatProp::KeyValue(pair) => self.names.read.extend(key_name(&pair.key)),
                ObjectPatProp::Assign(assign) => {
                    self.names.read.insert(assign.key.id.sym.to_string());
                }
                ObjectPatProp::Rest(_) => {}
            }
        }
    }
}

fn key_name(key: &PropName) -> Option<String> {
    match key {
        PropName::Ident(name) => Some(name.sym.to_string()),
        PropName::Str(text) => text.value.as_str().map(ToOwned::to_owned),
        _ => None,
    }
}

impl<'a> Visit<'a> for NamedMembers<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Member(member) => self.member(member, false),
            Expr::Lit(Lit::Str(text)) => self.names.read.extend(text.value.as_str().map(ToOwned::to_owned)),
            Expr::Call(call) => {
                if let rtc_swc::ast::Callee::Expr(callee) = &call.callee {
                    self.keep(callee);
                }
            }
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => self.member(member, false),
                OptChainBase::Call(call) => self.keep(&call.callee),
            },
            Expr::TaggedTpl(template) => self.keep(&template.tag),
            Expr::Unary(unary) => self.keep(&unary.arg),
            Expr::Bin(bin) => [&bin.left, &bin.right].into_iter().for_each(|side| self.keep(side)),
            Expr::Update(update) => self.write(&update.arg),
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.member(member, true),
                AssignTarget::Pat(AssignTargetPat::Object(pattern)) => self.pattern(pattern),
                _ => {}
            },
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Object(pattern) = pat {
            self.pattern(pattern);
        }
        walk_pat(self, pat);
    }
}

/// A property that goes with a function.
#[derive(Clone, Debug)]
pub(crate) struct Carried {
    pub name: String,
    pub ty: TypeId,
    /// The variable of the property, or the function that it is.
    pub symbol: SymbolId,
    pub is_constant: bool,
}

/// Makes the objects that go with the functions of a module.
pub(crate) struct Maker<'p> {
    pub program: &'p mut Program,
    pub file: usize,
    /// How many spans it has given to what it makes.
    pub made: &'p mut u32,
}

impl Maker<'_> {
    /// `function`, the name of one with the properties `carried`, with their object.
    pub fn with_object(&mut self, function: Expr, ty: TypeId, carried: &[Carried]) -> Expr {
        let span = function.span();
        let props = carried.iter().flat_map(|property| self.accessors(property, span)).collect();
        let object = Expr::Object(ObjectLit { span: self.place(span), props });
        let own = |property: &Carried| Property {
            readonly: property.is_constant,
            ..Property::new(property.name.clone(), property.ty)
        };
        let of_object = self.program.types.object(carried.iter().map(own).collect(), Vec::new());
        self.program.set_type(self.file, &object, of_object);
        let whole = Expr::Seq(SeqExpr { span, exprs: vec![Box::new(object), Box::new(function)] });
        self.program.set_type(self.file, &whole, ty);
        self.program.set_function_object(self.file, span);
        whole
    }

    /// A span of its own that starts where `at` does, which is what a stack shows.
    fn place(&mut self, at: Span) -> Span {
        *self.made += 1;
        Span { lo: at.lo, hi: BytePos(MADE + *self.made) }
    }

    fn accessors(&mut self, property: &Carried, at: Span) -> Vec<PropOrSpread> {
        let key = |maker: &mut Self| PropName::Ident(IdentName::from((property.name.as_str().into(), maker.place(at))));
        let (span, getter) = (self.place(at), self.variable(property, at));
        let read = Stmt::Return(ReturnStmt { span, arg: Some(Box::new(Expr::Ident(getter))) });
        let (key_of_getter, function) = (key(self), self.function(Vec::new(), read, at));
        let mut out =
            vec![Prop::Getter(GetterProp { span: self.place(at), key: key_of_getter, function: Box::new(function) })];
        if !property.is_constant {
            let (param, write) = self.write(property, at);
            let (key, function) = (key(self), self.function(vec![param], write, at));
            out.push(Prop::Setter(SetterProp { span: self.place(at), key, function: Box::new(function) }));
        }
        out.into_iter().map(|prop| PropOrSpread::Prop(Box::new(prop))).collect()
    }

    fn function(&mut self, params: Vec<Param>, statement: Stmt, at: Span) -> Function {
        let body = FunctionBody { span: self.place(at), stmts: vec![statement] };
        Function { params, span: self.place(at), body: Some(body), ..Function::default() }
    }

    /// The parameter of a setter, and the statement that gives its value to the variable.
    fn write(&mut self, property: &Carried, at: Span) -> (Param, Stmt) {
        let decl = self.place(at);
        self.program.symbols.push(SymbolInfo {
            name: "value".to_owned(),
            kind: SymbolKind::Parameter,
            file: self.file,
            decl,
            ty: property.ty,
            declaring_type: None,
            target: None,
            namespace: None,
        });
        let param = Ident::from(("value".into(), decl));
        let value = Ident::from(("value".into(), self.place(at)));
        self.program.set_reference(self.file, &value, (self.program.symbols.len() - 1, property.ty));
        let assign = Expr::Assign(AssignExpr {
            span: self.place(at),
            op: AssignOp::Assign,
            left: AssignTarget::Simple(SimpleAssignTarget::Ident(BindingIdent {
                id: self.variable(property, at),
                type_ann: None,
            })),
            right: Box::new(Expr::Ident(value)),
        });
        self.program.set_type(self.file, &assign, property.ty);
        let statement = Stmt::Expr(ExprStmt { span: self.place(at), expr: Box::new(assign) });
        (Param::from(Pat::Ident(BindingIdent { id: param, type_ann: None })), statement)
    }

    /// A use of the variable of `property`.
    fn variable(&mut self, property: &Carried, at: Span) -> Ident {
        let name = self.program.symbols[property.symbol].name.as_str().into();
        let ident = Ident::from((name, self.place(at)));
        self.program.set_reference(self.file, &ident, (property.symbol, property.ty));
        ident
    }
}

/// `{ f }` as `{ f: f }`, whose value can be another expression.
pub(crate) fn written_out(prop: &mut PropOrSpread) -> Option<&mut Box<Expr>> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    if let Prop::Shorthand(name) = prop.as_ref() {
        let key = PropName::Ident(IdentName::from(name.clone()));
        **prop = Prop::KeyValue(KeyValueProp { key, value: Box::new(Expr::Ident(name.clone())) });
        let Prop::KeyValue(pair) = prop.as_mut() else { return None };
        return Some(&mut pair.value);
    }
    None
}
