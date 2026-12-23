//! Properties a function takes by assignment (007 T013, FR-001): `f.name = value` where `f` is a function declaration
//! or a `const` that holds a function, in the scope that declares it, declares property `name` of `f`, as the
//! official compiler reads it.

use std::collections::HashMap;
use std::sync::Arc;

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, Class, ComputedPropName, Decl, DefaultDecl, Expr, ExprStmt, Function,
    MemberExpr, MemberProp, Pat, PropName, SimpleAssignTarget, Stmt, VarDeclKind, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::check_decl::Hoisted;
use crate::codes;
use crate::function_properties::FunctionProperty;
use crate::intern::{Property, Type, TypeId, well_known};
use crate::walk::Visit;

/// The property assignments to names found outside the functions and classes of a scope.
#[derive(Default)]
pub(crate) struct Assignments<'a>(Vec<(&'a MemberExpr, &'a Expr)>);

impl<'a> Visit<'a> for Assignments<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Arrow(_) = expr {
            return;
        }
        if let Expr::Assign(assign) = expr
            && let Some(member) = assigned_member(assign)
        {
            self.0.push((member, &assign.right));
        }
        crate::walk::walk_expr(self, expr);
    }
    fn function(&mut self, _function: &'a Function) {}
    fn class(&mut self, _class: &'a Class) {}
}

/// A value that a property of a function takes, whose type is known once it is checked.
#[derive(Clone, Debug)]
pub(crate) struct LateProperty {
    name: String,
    value: Arc<Expr>,
    /// The module that holds it.
    module: usize,
}

/// Whether hoisting a value of type `ty` tells all of its type.
fn is_simple(ty: TypeId) -> bool {
    [well_known::STRING, well_known::NUMBER, well_known::BOOLEAN, well_known::BIGINT].contains(&ty)
}

/// The property of a name that `name.property = value` assigns.
pub(crate) fn assigned_member(assign: &AssignExpr) -> Option<&MemberExpr> {
    let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left else { return None };
    (assign.op == AssignOp::Assign && matches!(member.obj.as_ref(), Expr::Ident(_))).then_some(member)
}

/// Whether an expression is a function.
fn is_function(expr: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(expr), Expr::Arrow(_) | Expr::Fn(_))
}

/// The names a declaration gives to functions: its own, or those of the `const`s that hold one.
fn function_names<'a>(item: &Hoisted<'a>) -> Vec<&'a str> {
    match *item {
        Hoisted::Decl(Decl::Fn(function)) => vec![&*function.ident.sym],
        Hoisted::Default(DefaultDecl::Fn(function)) => function.ident.iter().map(|i| &*i.sym).collect(),
        Hoisted::Decl(Decl::Var(var)) if var.kind == VarDeclKind::Const => {
            var.decls.iter().filter(|d| d.init.as_deref().is_some_and(is_function)).filter_map(declared_name).collect()
        }
        _ => Vec::new(),
    }
}

fn declared_name(declarator: &VarDeclarator) -> Option<&str> {
    match &declarator.name {
        Pat::Ident(binding) => Some(&binding.id.sym),
        _ => None,
    }
}

impl Checker {
    /// The properties of functions that a statement of the scope of the function gives.
    pub(crate) fn function_properties(&mut self) -> Vec<FunctionProperty> {
        let mut assignments: Vec<((usize, String), Span)> = self.declared.expando_assignments.drain().collect();
        assignments.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let properties = assignments.into_iter().filter_map(|((function, name), assignment)| {
            let property = self.declared.expandos.get(&function)?.iter().find(|p| p.name == name)?;
            Some(FunctionProperty { function, name, ty: property.ty, assignment })
        });
        properties.collect()
    }

    /// Records the properties the statements of a scope assign to the functions it declares.
    pub(crate) fn record_expandos<'a>(&mut self, items: &[Hoisted<'a>], stmts: impl Iterator<Item = &'a Stmt>) {
        let names: Vec<&str> = items.iter().flat_map(function_names).collect();
        if names.is_empty() {
            return;
        }
        let mut found = Assignments::default();
        let mut direct = HashMap::new();
        for stmt in stmts {
            if let Stmt::Expr(ExprStmt { expr, .. }) = stmt
                && let Expr::Assign(assign) = &**expr
                && let Some(member) = assigned_member(assign)
            {
                direct.insert(member.span, assign.span);
            }
            found.stmt(stmt);
        }
        for (member, value) in found.0 {
            let Expr::Ident(object) = member.obj.as_ref() else { continue };
            if !names.contains(&&*object.sym) {
                continue;
            }
            let (Some(symbol), Some(name)) = (self.lookup_local(&object.sym), self.assigned_key(member)) else {
                continue;
            };
            if let Some(assignment) = direct.get(&member.span) {
                self.declared.expando_assignments.entry((symbol, name.clone())).or_insert(*assignment);
            }
            self.check_empty_expando(&name, value, member.span());
            let ty = self.initializer_type(value);
            if !is_simple(ty) {
                let late = LateProperty { name: name.clone(), value: Arc::new(value.clone()), module: self.file };
                self.declared.late_expandos.entry(symbol).or_default().push(late);
            }
            let properties = self.declared.expandos.entry(symbol).or_default();
            match properties.iter_mut().find(|p| p.name == name) {
                Some(property) => property.ty = self.types.union(&[property.ty, ty]),
                None => properties.push(Property::new(name, ty)),
            }
            properties.sort_by(|a, b| a.name.cmp(&b.name));
        }
        let symbols: Vec<usize> = names.iter().filter_map(|name| self.lookup_local(name)).collect();
        for symbol in symbols {
            self.symbols[symbol].ty = self.with_expandos(symbol, self.symbols[symbol].ty);
        }
    }

    /// Gives the properties of the function `index` the types of their values, if nothing has read them yet.
    pub(crate) fn type_late_properties(&mut self, index: usize) {
        let Some(late) = self.declared.late_expandos.remove(&index) else { return };
        let depth = self.symbols[index].depth;
        let mut found: HashMap<String, Vec<TypeId>> = HashMap::new();
        for LateProperty { name, value, module } in late {
            self.out_of_turn(module, depth, |c| {
                let ty = c.check_expr(&value, None);
                let ty = c.widen_value(&value, ty);
                found.entry(name).or_default().push(ty);
            });
        }
        let Some(mut assigned) = self.declared.expandos.remove(&index) else { return };
        for property in &mut assigned {
            let Some(mut types) = found.remove(&property.name) else { continue };
            if is_simple(property.ty) {
                types.push(property.ty);
            }
            property.ty = self.types.union(&types);
        }
        let Type::Object { properties, calls } = self.types.get(self.symbols[index].ty).clone() else { return };
        let is_own = |name: &str| assigned.iter().any(|property| property.name == name);
        let properties = properties.into_iter().filter(|property| !is_own(&property.name)).collect();
        let bare = self.types.intern(Type::Object { properties, calls });
        self.declared.expandos.insert(index, assigned);
        self.symbols[index].ty = self.with_expandos(index, bare);
    }

    /// The name of the property a member expression assigns: written, or the one its computed key is known to be.
    fn assigned_key(&self, member: &MemberExpr) -> Option<String> {
        match &member.prop {
            MemberProp::Ident(name) => Some(name.sym.to_string()),
            MemberProp::Computed(computed) => match computed.expr.as_ref() {
                Expr::Lit(rtc_swc::ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
                Expr::Tpl(_) => crate::classes::template_text(&computed.expr),
                expr => {
                    let key = ComputedPropName { span: computed.span, expr: Box::new(expr.clone()) };
                    self.class_key_name(&PropName::Computed(key))
                }
            },
            MemberProp::PrivateName(_) => None,
        }
    }

    /// TS7008 for a property whose only value is `[]`, an array of nothing known.
    fn check_empty_expando(&mut self, name: &str, value: &Expr, at: Span) {
        if matches!(crate::flow::unparenthesized(value), Expr::Array(array) if array.elems.is_empty()) {
            let message = format!("Member '{name}' implicitly has an 'any[]' type.");
            self.report_numbered(codes::IMPLICIT_ANY, 7008, at, message);
        }
    }

    /// The type of the function `symbol` holds with the properties assigned to it.
    pub(crate) fn with_expandos(&mut self, symbol: usize, ty: TypeId) -> TypeId {
        let Some(assigned) = self.declared.expandos.get(&symbol).cloned() else { return ty };
        let Type::Object { mut properties, calls } = self.types.get(ty).clone() else { return ty };
        for property in assigned {
            if properties.iter().all(|p| p.name != property.name) {
                properties.push(property);
            }
        }
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        self.types.intern(Type::Object { properties, calls })
    }

    /// `const f: T = () => …` where `f.name = value` follows: the function fits `T` with the properties assigned to
    /// it, whose values are checked where they are assigned. Whether that is how the declaration was checked.
    pub(crate) fn check_annotated_expando(&mut self, symbol: usize, init: &Expr, target: TypeId, at: Span) -> bool {
        let Some(assigned) = self.declared.expandos.get(&symbol).cloned() else { return false };
        let ty = self.check_expr(init, Some(target));
        let Type::Object { calls, .. } = self.types.get(ty).clone() else { return false };
        let properties = assigned.into_iter().map(|p| Property { ty: well_known::ERROR, ..p }).collect();
        let whole = self.types.intern(Type::Object { properties, calls });
        if !self.assignable(whole, target) {
            let message = self.not_assignable(ty, target, false);
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
        true
    }
}
