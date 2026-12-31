//! Whether the literal type of a value widens where a type is inferred from it.

use std::collections::HashSet;

use rtc_swc::ast::{BinaryOp, Callee, Expr, ExprOrSpread, Ident, MemberExpr, MemberProp, OptChainBase, Pat, UnaryOp};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

/// Which values have literals that no annotation says. A variable that takes one of them has the wide type.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fresh {
    /// The `const`s without an annotation that hold a literal that something declares.
    pub kept: HashSet<usize>,
    /// The variables without an annotation whose elements, or the value they wait for, have literals that nothing says.
    pub holders: HashSet<usize>,
    /// The names that hold an element of one of those values, by their file and their place.
    pub elements: HashSet<(usize, BytePos)>,
    /// The functions of classes whose result has such literals, by their file and their place.
    pub results: HashSet<(usize, Span)>,
    /// The getters and the read-only fields of classes that give such literals, by the class, whether they are static,
    /// and the name.
    pub members: HashSet<(u32, bool, String)>,
    /// The getters of object literals that give such literals, by the type of the literal.
    pub properties: HashSet<(TypeId, String)>,
}

impl Checker {
    /// The literal type of what `expr` gives, widened when `expr` writes the literal itself.
    pub(crate) fn widen_value(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        if !self.widens(expr) {
            return ty;
        }
        let mut declared = Vec::new();
        self.declared_literals(expr, &mut declared);
        let members = self.types.members(ty);
        let widened: Vec<TypeId> = members
            .into_iter()
            .map(|member| if declared.contains(&member) { member } else { self.types.widen(member) })
            .collect();
        self.types.union(&widened)
    }

    /// Adds to `declared` the types of the branches of `expr` that do not widen: a literal among them stays, also when
    /// another branch writes it.
    fn declared_literals(&mut self, expr: &Expr, declared: &mut Vec<TypeId>) {
        match expr {
            Expr::Paren(paren) => self.declared_literals(&paren.expr, declared),
            Expr::Cond(cond) => {
                self.declared_literals(&cond.cons, declared);
                self.declared_literals(&cond.alt, declared);
            }
            Expr::Bin(bin)
                if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) =>
            {
                self.declared_literals(&bin.left, declared);
                self.declared_literals(&bin.right, declared);
            }
            _ if !self.widens(expr) => {
                let ty = self.ir.type_of(self.file, expr);
                declared.extend(ty.into_iter().flat_map(|ty| self.types.members(ty)));
            }
            _ => {}
        }
    }

    /// Keeps whether variable `index` holds the literal `true` or `false` its value writes: what is inferred from the
    /// variable then is `boolean`.
    pub(crate) fn note_freshness(&mut self, index: usize, value: &Expr) {
        if self.types.members(self.symbols[index].ty).contains(&well_known::BOOLEAN) && self.widens(value) {
            self.declared.fresh_booleans.insert(index);
        } else {
            self.declared.fresh_booleans.remove(&index);
        }
    }

    /// Whether the literal type of an expression widens where a type is inferred from it: one the expression writes
    /// does, or a `const` without an annotation holds; one a property, an assertion, an annotated name or a declared
    /// return type gives stays.
    pub(crate) fn widens(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Paren(paren) => self.widens(&paren.expr),
            Expr::Cond(cond) => self.widens(&cond.cons) || self.widens(&cond.alt),
            Expr::Bin(bin)
                if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) =>
            {
                self.widens(&bin.left) || self.widens(&bin.right)
            }
            Expr::Seq(seq) => seq.exprs.last().is_none_or(|last| self.widens(last)),
            Expr::TsNonNull(value) => self.widens(&value.expr),
            Expr::TsSatisfies(value) => self.widens(&value.expr),
            // The value of a promise has the type its declaration gives it.
            Expr::Await(value) => {
                let ty = self.ir.type_of(self.file, &value.arg);
                if ty.is_none_or(|ty| self.types.widen(ty) != ty) {
                    self.widens(&value.arg)
                } else {
                    self.holds_fresh(&value.arg)
                }
            }
            Expr::Ident(name) => self.is_fresh_name(name),
            Expr::Member(member) => self.reads_fresh(member),
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => self.reads_fresh(member),
                OptChainBase::Call(call) => self.call_widens(&call.callee),
            },
            Expr::TsAs(_) | Expr::TsTypeAssertion(_) | Expr::TsConstAssertion(_) => false,
            // The names that `typeof` gives are a type of their own.
            Expr::Unary(unary) if unary.op == UnaryOp::TypeOf => false,
            // What a type parameter alone takes from a literal argument is still that literal.
            Expr::Call(call) => {
                let Callee::Expr(callee) = &call.callee else { return true };
                self.call_widens(callee)
            }
            _ => true,
        }
    }

    /// Whether the literals of what a call of `callee` gives widen: those that a type parameter alone takes from an
    /// argument, those of a function without an annotation, and an element that a method gives.
    fn call_widens(&mut self, callee: &Expr) -> bool {
        let signature = self.signature_of(callee);
        let is_param = |m: &TypeId| matches!(self.types.get(*m), Type::Param(_));
        signature.is_none_or(|s| s.is_fresh || self.types.members(s.ret).iter().any(is_param))
            || method_object(callee).is_some_and(|object| self.holds_fresh(object))
    }

    fn signature_of(&mut self, callee: &Expr) -> Option<crate::intern::Signature> {
        let ty = self.ir.type_of(self.file, callee)?;
        self.first_signature(ty)
    }

    /// Whether the literals of the variable `name` widen.
    fn is_fresh_name(&self, name: &Ident) -> bool {
        self.lookup(&name.sym).map(|s| self.symbols[s].alias.unwrap_or(s)).is_none_or(|s| {
            let symbol = &self.symbols[s];
            self.declared.widening_consts.contains(&s) && !self.declared.fresh.kept.contains(&s)
                || self.declared.fresh_booleans.contains(&s)
                || self.declared.fresh.elements.contains(&(symbol.file, symbol.decl.lo))
        })
    }

    /// Whether `member` reads a literal that no annotation says: an element, the `value` of a turn, or what a getter
    /// or a read-only field gives.
    fn reads_fresh(&mut self, member: &MemberExpr) -> bool {
        let name = match &member.prop {
            MemberProp::Computed(_) => return self.holds_fresh(&member.obj),
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::PrivateName(name) => format!("#{}", name.name),
        };
        if name == "value" && self.holds_fresh(&member.obj) {
            return true;
        }
        let Some(object) = self.ir.type_of(self.file, &member.obj) else { return false };
        let object = self.receiver(object);
        if self.declared.fresh.properties.contains(&(object, name.clone())) {
            return true;
        }
        let (first, is_static) = match self.types.get(object) {
            Type::Class(id) => (Some(*id), true),
            _ => (self.tagged_class(object), false),
        };
        let bases = std::iter::successors(first, |id| self.classes[*id as usize].base);
        let mut bases = bases.take(self.classes.len());
        bases.any(|id| self.declared.fresh.members.contains(&(id, is_static, name.clone())))
    }

    /// Whether the elements of the value of `expr`, or what it waits for, have literals that no annotation says.
    pub(crate) fn holds_fresh(&mut self, expr: &Expr) -> bool {
        match crate::flow::unparenthesized(expr) {
            Expr::Ident(name) => self
                .lookup(&name.sym)
                .map(|s| self.symbols[s].alias.unwrap_or(s))
                .is_some_and(|s| self.declared.fresh.holders.contains(&s)),
            Expr::Await(value) => self.holds_fresh(&value.arg),
            Expr::Member(member) => matches!(member.prop, MemberProp::Computed(_)) && self.holds_fresh(&member.obj),
            Expr::Array(array) => {
                let mut spreads = array.elems.iter().flatten().filter(|element| element.spread.is_some());
                spreads.any(|element| self.holds_fresh(&element.expr))
            }
            Expr::Call(call) => {
                let Callee::Expr(callee) = &call.callee else { return false };
                let signature = self.signature_of(callee);
                let is_generic = signature.as_ref().is_some_and(|s| !s.type_params.is_empty());
                signature.is_some_and(|s| s.is_fresh)
                    || method_object(callee).is_some_and(|object| self.holds_fresh(object))
                    || is_generic && call.args.iter().any(|arg| self.gives_fresh(&arg.expr))
            }
            _ => false,
        }
    }

    /// Whether an argument gives a type parameter literals that no annotation says.
    fn gives_fresh(&mut self, argument: &Expr) -> bool {
        self.signature_of(argument).is_some_and(|s| s.is_fresh) || self.holds_fresh(argument)
    }

    /// Keeps what is known of the literals of variable `index`, without an annotation, whose value is `value`.
    pub(crate) fn note_literals(&mut self, index: usize, value: &Expr) {
        if self.widens(value) {
            self.declared.fresh.kept.remove(&index);
        } else {
            self.declared.fresh.kept.insert(index);
        }
        if self.holds_fresh(value) {
            self.declared.fresh.holders.insert(index);
        }
    }

    /// Keeps the read-only field `name` of the class `id` when the literals of its `value` widen.
    pub(crate) fn note_field(&mut self, (id, is_static, name): (u32, bool, String), value: &Expr) {
        if self.widens(value) {
            self.declared.fresh.members.insert((id, is_static, name));
        }
    }

    /// Keeps the names that `pattern` gives to the elements of `value`, when their literals widen.
    pub(crate) fn note_elements(&mut self, pattern: &Pat, value: &Expr) {
        if !matches!(pattern, Pat::Ident(_) | Pat::Array(_)) || !self.holds_fresh(value) {
            return;
        }
        let mut names = Vec::new();
        crate::patterns::pattern_names(pattern, &mut names);
        let file = self.file;
        self.declared.fresh.elements.extend(names.into_iter().map(|(_, span)| (file, span.lo)));
    }

    /// Keeps the parameters without an annotation of the functions that a method of a list takes, when the literals of
    /// the elements widen.
    pub(crate) fn note_parameters(&mut self, callee: &Expr, args: &[ExprOrSpread]) {
        let functions = args.iter().map(|arg| crate::flow::unparenthesized(&arg.expr));
        let params: Vec<&Pat> = functions
            .flat_map(|function| match function {
                Expr::Arrow(arrow) => arrow.params.iter().collect(),
                Expr::Fn(function) => function.function.params.iter().map(|param| &param.pat).collect(),
                _ => Vec::new(),
            })
            .collect();
        if params.is_empty() || !method_object(callee).is_some_and(|object| self.holds_fresh(object)) {
            return;
        }
        let file = self.file;
        let names = params.into_iter().filter(|pat| matches!(pat, Pat::Ident(name) if name.type_ann.is_none()));
        self.declared.fresh.elements.extend(names.map(|pat| (file, pat.span().lo)));
    }
}

/// The object of `callee` when it is a method.
fn method_object(callee: &Expr) -> Option<&Expr> {
    match crate::flow::unparenthesized(callee) {
        Expr::Member(member) => Some(&member.obj),
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(&member.obj),
            OptChainBase::Call(_) => None,
        },
        _ => None,
    }
}
