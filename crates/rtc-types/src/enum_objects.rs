//! Enums as the rest of the compiler reads them (009 T006). When a program has no errors, the declaration of an enum
//! becomes a constant with the object of its members, each read of a member with a constant value becomes the value, and
//! a `const` enum leaves nothing. A computed member gets its value in a statement after the object.

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, BindingIdent, Decl, Expr, ExprStmt, Ident, IdentName, KeyValueProp, Lit,
    MemberExpr, MemberProp, Number, ObjectLit, Pat, Prop, PropName, PropOrSpread, SimpleAssignTarget, Stmt, Str,
    TsEnumDecl, VarDecl, VarDeclKind, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk_mut::{Change, change_expression, change_module};

use crate::binder::Checker;
use crate::enum_constants::number_text;
use crate::enums::member_name;
use crate::intern::{Property, Type, TypeId, well_known};
use crate::ir::{ModuleIr, Program, SymbolId, SymbolInfo};

/// An enum of the program: all the declarations of one name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumIr {
    /// The index of its module's file.
    pub file: usize,
    /// The span of its name at each of its declarations, in order.
    pub decls: Vec<Span>,
    /// The type of its object.
    pub object: TypeId,
    /// Its members in order, each with its type, a member of the enum.
    pub members: Vec<(String, TypeId)>,
}

/// The value of a member that is constant.
enum Value {
    Number(f64),
    Text(String),
}

impl Program {
    /// The enum whose object has type `ty`.
    #[must_use]
    pub fn enum_of(&self, ty: TypeId) -> Option<&EnumIr> {
        self.enums.iter().find(|e| e.object == ty)
    }

    /// The constant value of the enum member of type `ty`.
    fn enum_value(&self, ty: TypeId) -> Option<Value> {
        let Type::EnumMember { value, .. } = self.types.get(ty) else { return None };
        match self.types.get(*value) {
            Type::NumberLiteral(bits) => Some(Value::Number(f64::from_bits(*bits))),
            Type::StringLiteral(text) => Some(Value::Text(text.clone())),
            _ => None,
        }
    }
}

/// Changes the enums of `modules`, those of a program without errors.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    if program.enums.is_empty() {
        return;
    }
    for module in modules {
        change_module(&mut module.ast, &mut Enums { program, file: module.file });
    }
}

struct Enums<'p> {
    program: &'p mut Program,
    file: usize,
}

impl Change for Enums<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        let Expr::Member(member) = &*expr else { return };
        if !is_name(&member.obj) || self.program.type_of(self.file, &member.obj).is_none_or(|ty| self.is_other(ty)) {
            return;
        }
        let ty = self.program.type_of(self.file, expr);
        if let Some((ty, value)) = ty.and_then(|ty| Some((ty, self.program.enum_value(ty)?))) {
            *expr = self.literal(value, ty, expr.span());
        }
    }

    fn decl(&mut self, decl: &mut Decl) -> Vec<Stmt> {
        let Decl::TsEnum(of) = decl else { return Vec::new() };
        let of = of.clone();
        let declares = |e: &&EnumIr| e.file == self.file && e.decls.contains(&of.id.span);
        let found = self.program.enums.iter().find(declares).filter(|_| !of.is_const && !of.declare).cloned();
        let first = found.as_ref().filter(|found| found.decls[0] == of.id.span);
        let object = first.map(|first| self.object(first, of.span));
        *decl = Decl::Var(Box::new(constant(&of, object)));
        found.map_or_else(Vec::new, |found| self.computed(&of, &found))
    }
}

impl Enums<'_> {
    fn is_other(&self, object: TypeId) -> bool {
        self.program.enum_of(object).is_none()
    }

    fn literal(&mut self, value: Value, ty: TypeId, span: Span) -> Expr {
        let literal = Expr::Lit(match value {
            Value::Number(value) => Lit::Num(Number { span, value, raw: None }),
            Value::Text(text) => Lit::Str(Str { span, value: text.into(), raw: None }),
        });
        self.program.set_type(self.file, &literal, ty);
        literal
    }

    /// The object of `of`: its members, and the name of each constant number by its text. A computed member is zero
    /// until its statement.
    fn object(&mut self, of: &EnumIr, span: Span) -> Expr {
        let mut entries: Vec<(String, TypeId, Value)> = Vec::new();
        for (name, ty) in &of.members {
            let value = self.program.enum_value(*ty);
            let reverse = match &value {
                Some(Value::Number(number)) => Some(number_text(*number)),
                _ => None,
            };
            entries.push((name.clone(), *ty, value.unwrap_or(Value::Number(0.0))));
            let Some(key) = reverse else { continue };
            let entry = (key, well_known::STRING, Value::Text(name.clone()));
            // The name that is written last stays, in the place of the first one.
            match entries.iter_mut().find(|(name, ..)| *name == entry.0) {
                Some(found) => *found = entry,
                None => entries.push(entry),
            }
        }
        let properties: Vec<Property> = entries.iter().map(|(name, ty, _)| Property::new(name.clone(), *ty)).collect();
        let props = entries.into_iter().map(|(name, ty, value)| {
            let key = PropName::Str(Str { span, value: name.into(), raw: None });
            let value = Box::new(self.literal(value, ty, span));
            PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp { key, value })))
        });
        let object = Expr::Object(ObjectLit { span, props: props.collect() });
        let ty = self.program.types.object(properties, Vec::new());
        self.program.set_type(self.file, &object, ty);
        object
    }

    /// The statements that give the computed members of the declaration `of` their values.
    fn computed(&mut self, of: &TsEnumDecl, whole: &EnumIr) -> Vec<Stmt> {
        let declared = |s: &SymbolInfo| s.file == self.file && whole.decls.contains(&s.decl) && *s.name == *of.id.sym;
        let Some(symbol) = self.program.symbols.iter().position(declared) else { return Vec::new() };
        let members = &whole.members;
        let mut out = Vec::new();
        for member in &of.members {
            let name = member_name(&member.id);
            let ty = members.iter().find(|(n, _)| *n == name).map(|(_, ty)| *ty);
            let (Some(ty), Some(init)) = (ty, &member.init) else { continue };
            if self.program.enum_value(ty).is_some() {
                continue;
            }
            let mut value = init.clone();
            change_expression(&mut value, &mut |expr| self.name_member(expr, &of.id, symbol, members));
            let span = member.id.span();
            let target = self.read(&of.id, symbol, (&name, ty), span);
            let left = AssignTarget::Simple(SimpleAssignTarget::Member(target));
            let assign = Expr::Assign(AssignExpr { span: member.span, op: AssignOp::Assign, left, right: value });
            self.program.set_type(self.file, &assign, ty);
            out.push(Stmt::Expr(ExprStmt { span: member.span, expr: Box::new(assign) }));
        }
        out
    }

    /// Makes `expr`, when it is the bare name of a member in an initializer, a read of the member.
    fn name_member(&mut self, expr: &mut Expr, of: &Ident, symbol: SymbolId, members: &[(String, TypeId)]) {
        let Expr::Ident(name) = &*expr else { return };
        if self.program.symbol_of(self.file, name).is_some() {
            return;
        }
        let Some((member, ty)) = members.iter().find(|(member, _)| **member == *name.sym).cloned() else { return };
        *expr = match self.program.enum_value(ty) {
            Some(value) => self.literal(value, ty, name.span),
            None => Expr::Member(self.read(of, symbol, (&member, ty), name.span)),
        };
    }

    /// The member `name` of the enum `of`, as if it were written at `span`.
    fn read(&mut self, of: &Ident, symbol: SymbolId, (name, ty): (&str, TypeId), span: Span) -> MemberExpr {
        let object = Ident { span, ..of.clone() };
        let object_type = self.program.symbols[symbol].ty;
        self.program.set_reference(self.file, &object, (symbol, object_type));
        let prop = MemberProp::Ident(IdentName { span, sym: name.into() });
        let member = MemberExpr { span, obj: Box::new(Expr::Ident(object)), prop };
        self.program.set_type(self.file, &Expr::Member(member.clone()), ty);
        member
    }
}

/// Whether `expr` is a name, or a member of a namespace that is named: reading it does nothing else.
fn is_name(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_) => true,
        Expr::Paren(paren) => is_name(&paren.expr),
        Expr::Member(member) => matches!(member.prop, MemberProp::Ident(_)) && is_name(&member.obj),
        _ => false,
    }
}

/// `const name = object`, or a declaration of nothing when there is no object.
fn constant(of: &TsEnumDecl, object: Option<Expr>) -> VarDecl {
    let declarator = object.map(|object| VarDeclarator {
        span: of.span,
        name: Pat::Ident(BindingIdent { id: of.id.clone(), type_ann: None }),
        init: Some(Box::new(object)),
        definite: false,
    });
    let decls = declarator.into_iter().collect();
    VarDecl { span: of.span, ctxt: of.id.ctxt, kind: VarDeclKind::Const, declare: false, decls }
}

impl Checker {
    /// The enums of the program, each one at its first declaration.
    pub(crate) fn enums(&self) -> Vec<EnumIr> {
        let mut out: Vec<EnumIr> = self.enum_irs.values().filter(|e| !e.members.is_empty()).cloned().collect();
        out.sort_by_key(|e| (e.file, e.decls[0].lo));
        out
    }
}
