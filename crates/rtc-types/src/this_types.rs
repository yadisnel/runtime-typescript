//! The `this` type (007 FR-001): in the members of a class or of an interface it is the type of the object they are
//! read from. It is a type parameter of the declaration, which the members keep in place in the type's open form: a
//! class or an interface that extends it puts its own there, and the type as the program reads it, itself.

use std::collections::HashSet;

use rtc_swc::ast::{
    BinaryOp, Callee, Expr, Function, MemberExpr, MemberProp, OptChainBase, Stmt, VarDeclKind, VarDeclarator,
};

use crate::binder::{Checker, ThisContext};
use crate::generics::TypeParamInfo;
use crate::intern::{Type, TypeId, well_known};
use crate::walk::{Visit, walk_stmt};

/// A class or an interface whose members name its `this` type.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenType {
    /// The type parameter that stands for `this`.
    param: u32,
    /// Its type with that parameter in place.
    open: TypeId,
}

impl Checker {
    /// The type parameter that stands for `this` in the declaration whose generic is `generic`, added on first use.
    fn this_param(&mut self, generic: u32) -> u32 {
        if let Some(param) = self.declared.this_params.get(&generic) {
            return *param;
        }
        let param = u32::try_from(self.type_params.len()).expect("fewer type parameters than u32::MAX");
        self.type_params.push(TypeParamInfo { name: "this".to_owned(), default: None, is_const: false });
        let ty = self.types.intern(Type::Param(param));
        self.types.set_name(ty, "this");
        let args = self.types.generic_params(generic).into_iter().map(|p| self.types.intern(Type::Param(p))).collect();
        let itself = self.types.intern(Type::Instance { generic, args });
        self.types.set_constraint(param, itself);
        self.declared.this_params.insert(generic, param);
        param
    }

    /// The `this` type of the declaration whose generic is `generic`.
    pub(crate) fn this_type(&mut self, generic: u32) -> TypeId {
        let param = self.this_param(generic);
        self.types.intern(Type::Param(param))
    }

    /// Runs `f` in a declaration whose `this` type is `this`; none where there is no such type.
    pub(crate) fn with_this_type<R>(&mut self, this: Option<TypeId>, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.declared.this_type, this);
        let result = f(self);
        self.declared.this_type = outer;
        result
    }

    /// The type the declaration whose generic is `generic` has from its open form: with itself where it names `this`.
    pub(crate) fn close_this(&mut self, generic: u32, open: TypeId) -> TypeId {
        let param = self.this_param(generic);
        let itself = self.types.constraint(param).unwrap_or(well_known::ERROR);
        let closed = self.types.substitute(open, &[(param, itself)]);
        if closed != open {
            self.declared.open_types.insert(closed, OpenType { param, open });
        }
        closed
    }

    /// The type a declaration inherits from `parent`, whose type parameters take the types of `map`: with the `this`
    /// of the declaration where the parent names its own.
    pub(crate) fn inherit_this(&mut self, parent: TypeId, map: &[(u32, TypeId)]) -> TypeId {
        let Some(OpenType { param, open }) = self.declared.open_types.get(&parent).copied() else {
            return self.types.substitute(parent, map);
        };
        let this = self.declared.this_type.unwrap_or(parent);
        let map: Vec<(u32, TypeId)> = map.iter().copied().chain([(param, this)]).collect();
        self.types.substitute(open, &map)
    }

    /// `ty`, a class or an interface, with `this` where its members name it, for a member read from a value of type
    /// `this`.
    pub(crate) fn seen_from(&mut self, ty: TypeId, this: TypeId) -> TypeId {
        let ty = self.opened(ty);
        let Some(OpenType { param, open }) = self.declared.open_types.get(&ty).copied() else { return ty };
        self.types.substitute(open, &[(param, this)])
    }

    /// Records the open form of `opened`, the generic type `generic` with the type arguments `args`.
    pub(crate) fn keep_this(&mut self, generic: u32, args: &[TypeId], opened: TypeId) {
        let body = self.types.generic_body(generic);
        let Some(OpenType { param, open }) = self.declared.open_types.get(&body).copied() else { return };
        if self.declared.open_types.contains_key(&opened) {
            return;
        }
        let map: Vec<(u32, TypeId)> =
            self.types.generic_params(generic).into_iter().zip(args.iter().copied()).collect();
        let open = self.types.substitute(open, &map);
        self.declared.open_types.insert(opened, OpenType { param, open });
    }

    /// The intersection of `members`, some of which name their `this` type: it is a type of its own, which its members
    /// name in turn.
    pub(crate) fn open_intersection(&mut self, members: &[TypeId]) -> TypeId {
        if let Some(known) = self.declared.open_intersections.get(members) {
            return *known;
        }
        let shown: Vec<String> = members.iter().map(|m| self.types.display(*m)).collect();
        let mut params: Vec<u32> = Vec::new();
        for member in members {
            self.add_params(*member, &mut params, &mut HashSet::new());
        }
        let generic = self.types.new_generic(&shown.join(" & "), params);
        let this = self.this_type(generic);
        let parts: Vec<TypeId> = members.iter().map(|m| self.seen_from(*m, this)).collect();
        let open = self.joined(&parts);
        let closed = self.close_this(generic, open);
        self.types.set_generic_body(generic, closed);
        self.declared.open_intersections.insert(members.to_vec(), closed);
        closed
    }

    /// Adds to `params` the type parameters `ty` names, those of its signatures and its type arguments included.
    fn add_params(&self, ty: TypeId, params: &mut Vec<u32>, seen: &mut HashSet<TypeId>) {
        if !seen.insert(ty) {
            return;
        }
        let parts: Vec<TypeId> = match self.types.get(ty) {
            Type::Param(param) if !params.contains(param) => {
                params.push(*param);
                return;
            }
            Type::Array { element, .. } => vec![*element],
            Type::Tuple { elements, .. } | Type::Union(elements) => elements.clone(),
            Type::Instance { args, .. } | Type::Utility { args, .. } => args.clone(),
            Type::Object { properties, calls } => {
                let given = calls.iter().flat_map(|call| call.params.iter().map(|p| p.ty).chain([call.ret]));
                properties.iter().map(|p| p.ty).chain(given).collect()
            }
            _ => return,
        };
        for part in parts {
            self.add_params(part, params, seen);
        }
    }

    /// Whether `expected`, or a member of it, is the `this` type here and `expr` gives the object the code runs on.
    pub(crate) fn fits_this(&self, expr: &Expr, expected: TypeId) -> bool {
        let Some(this) = self.declared.this_type else { return false };
        self.types.members(expected).contains(&this) && self.gives_this(expr)
    }

    /// The same for a value an `async` function returns, which may be a promise of the object.
    pub(crate) fn promises_this(&self, expr: &Expr, expected: TypeId) -> bool {
        self.fits_this(expr, expected)
            || (self.declared.this_type.is_some_and(|this| self.types.members(expected).contains(&this))
                && self.gives_promise(expr))
    }

    /// Whether `expr` calls a method of the object the code runs on that returns a promise of `this`.
    fn gives_promise(&self, expr: &Expr) -> bool {
        let Some(this) = self.declared.this_type else { return false };
        let promised = self.library_generics.get("Promise").copied();
        match expr {
            Expr::Paren(paren) => self.gives_promise(&paren.expr),
            Expr::Call(call) => match &call.callee {
                Callee::Expr(callee) => self.method_of_this(callee).is_some_and(|ret| match self.types.get(ret) {
                    Type::Instance { generic, args } => Some(*generic) == promised && args.as_slice() == [this],
                    _ => false,
                }),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether `expr` gives the object the code runs on: `this`, a constant that holds it, or the call of one of its
    /// methods that returns `this`.
    fn gives_this(&self, expr: &Expr) -> bool {
        match expr {
            Expr::This(_) => matches!(self.this_types.last(), Some(ThisContext::Typed(_))),
            Expr::Paren(paren) => self.gives_this(&paren.expr),
            Expr::TsNonNull(asserted) => self.gives_this(&asserted.expr),
            Expr::TsSatisfies(checked) => self.gives_this(&checked.expr),
            Expr::Cond(cond) => self.gives_this(&cond.cons) && self.gives_this(&cond.alt),
            Expr::Bin(bin) if matches!(bin.op, BinaryOp::NullishCoalescing | BinaryOp::LogicalOr) => {
                self.gives_this(&bin.left) && self.gives_this(&bin.right)
            }
            Expr::Await(awaited) => self.gives_this(&awaited.arg) || self.gives_promise(&awaited.arg),
            Expr::Ident(ident) => self.lookup(&ident.sym).is_some_and(|s| self.declared.this_constants.contains(&s)),
            Expr::Call(call) => match &call.callee {
                Callee::Expr(callee) => {
                    self.method_of_this(callee).is_some_and(|ret| self.declared.this_type == Some(ret))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// What the method `callee` of the object the code runs on returns, with `this` in place.
    fn method_of_this(&self, callee: &Expr) -> Option<TypeId> {
        let name = match callee {
            Expr::Paren(paren) => return self.method_of_this(&paren.expr),
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => self.member_of_this(member),
                OptChainBase::Call(_) => None,
            },
            Expr::Member(member) => self.member_of_this(member),
            Expr::SuperProp(prop) => match &prop.prop {
                rtc_swc::ast::SuperProp::Ident(name) => Some(name.sym.to_string()),
                rtc_swc::ast::SuperProp::Computed(_) => None,
            },
            _ => None,
        };
        let name = name?;
        let instance = self.classes[*self.class_stack.last()? as usize].instance;
        let OpenType { open, .. } = self.declared.open_types.get(&instance)?;
        let Type::Object { properties, .. } = self.types.get(*open) else { return None };
        let found = properties.iter().find(|p| p.name == name)?;
        match self.types.get(found.ty) {
            Type::Object { calls, .. } if calls.len() == 1 => Some(calls[0].ret),
            _ => None,
        }
    }

    fn member_of_this(&self, member: &MemberExpr) -> Option<String> {
        match &member.prop {
            _ if !self.gives_this(&member.obj) => None,
            MemberProp::Ident(name) => Some(name.sym.to_string()),
            MemberProp::PrivateName(name) => Some(format!("#{}", name.name)),
            MemberProp::Computed(_) => None,
        }
    }

    /// Records the constant `symbol` when what declares it gives it `this`.
    pub(crate) fn record_this_constant(&mut self, kind: VarDeclKind, declarator: &VarDeclarator, symbol: usize) {
        if kind == VarDeclKind::Const && declarator.init.as_deref().is_some_and(|init| self.gives_this(init)) {
            self.declared.this_constants.insert(symbol);
        }
    }

    /// The type arguments `args` given to a generic, with the defaults of those left out.
    pub(crate) fn with_defaults(&mut self, generic: u32, args: &[TypeId]) -> Vec<TypeId> {
        let params = self.types.generic_params(generic);
        let mut map: Vec<(u32, TypeId)> = Vec::new();
        for (i, param) in params.into_iter().enumerate() {
            let default = self.type_params[param as usize].default.unwrap_or(well_known::UNKNOWN);
            let ty = args.get(i).copied().unwrap_or_else(|| self.types.substitute(default, &map));
            map.push((param, ty));
        }
        map.into_iter().map(|(_, ty)| ty).collect()
    }

    /// What a method that returns `ret`, inferred from its body, returns for the class: `this` for the type of its own
    /// object, `instance`, when only `this` gives it.
    pub(crate) fn returned_this(&mut self, function: &Function, ret: TypeId, instance: TypeId) -> TypeId {
        let Some(this) = self.declared.this_type.filter(|_| self.types.members(ret).contains(&instance)) else {
            return ret;
        };
        let mut returned = Returned { values: Vec::new() };
        function.body.iter().flat_map(|body| &body.stmts).for_each(|stmt| returned.stmt(stmt));
        let own = |value: &&&Expr| {
            self.ir.type_of(self.file, value).is_some_and(|ty| self.types.members(ty).contains(&instance))
        };
        let is_this = returned.values.iter().filter(own).all(|value| self.gives_this(value));
        let itself = if is_this { Some(this) } else { self.itself_of(this) };
        let members = self.types.members(ret).into_iter().map(|m| if m == instance { itself.unwrap_or(m) } else { m });
        let members: Vec<TypeId> = members.collect();
        self.types.union(&members)
    }

    /// The class or the interface whose `this` type is `this`.
    pub(crate) fn itself_of(&self, this: TypeId) -> Option<TypeId> {
        let Type::Param(param) = self.types.get(this) else { return None };
        self.types.constraint(*param)
    }
}

/// The values a body returns, without those of the functions inside it.
struct Returned<'a> {
    values: Vec<&'a Expr>,
}

impl<'a> Visit<'a> for Returned<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(ret) = stmt {
            self.values.extend(ret.arg.as_deref());
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, _: &'a Expr) {}

    fn decl(&mut self, _: &'a rtc_swc::ast::Decl) {}
}
