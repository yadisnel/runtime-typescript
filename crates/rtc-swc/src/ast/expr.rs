use crate::atoms::{Atom, Wtf8Atom};
use crate::common::{BytePos, DUMMY_SP, Span, Spanned, SyntaxContext, util::take::Take};

use crate::ast::{
    ArrayPat, BindingIdent, ComputedPropName, Id, IdentName, ImportPhase, Invalid, KeyValueProp,
    Number, ObjectPat, PropName, Str,
    class::Class,
    function::{Function, FunctionBody},
    ident::{Ident, PrivateName},
    jsx::{JSXElement, JSXEmptyExpr, JSXFragment, JSXMemberExpr, JSXNamespacedName},
    lit::Lit,
    operators::{AssignOp, BinaryOp, UnaryOp, UpdateOp},
    pat::Pat,
    prop::Prop,
    typescript::{
        TsAsExpr, TsConstAssertion, TsInstantiation, TsNonNullExpr, TsSatisfiesExpr, TsTypeAnn,
        TsTypeAssertion, TsTypeParamDecl, TsTypeParamInstantiation,
    },
};

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Expr {
    This(ThisExpr),

    Array(ArrayLit),

    Object(ObjectLit),

    Fn(FnExpr),

    Unary(UnaryExpr),

    /// `++v`, `--v`, `v++`, `v--`
    Update(UpdateExpr),

    Bin(BinExpr),

    Assign(AssignExpr),

    //
    // Logical {
    //
    //     op: LogicalOp,
    //     left: Box<Expr>,
    //     right: Box<Expr>,
    // },
    /// A member expression. If computed is true, the node corresponds to a
    /// computed (a[b]) member expression and property is an Expression. If
    /// computed is false, the node corresponds to a static (a.b) member
    /// expression and property is an Identifier.
    Member(MemberExpr),

    SuperProp(SuperPropExpr),

    /// true ? 'a' : 'b'
    Cond(CondExpr),

    Call(CallExpr),

    /// `new Cat()`
    New(NewExpr),

    Seq(SeqExpr),

    Ident(Ident),

    Lit(Lit),

    Tpl(Tpl),

    TaggedTpl(TaggedTpl),

    Arrow(ArrowExpr),

    Class(ClassExpr),

    Yield(YieldExpr),

    MetaProp(MetaPropExpr),

    Await(AwaitExpr),

    Paren(ParenExpr),

    JSXMember(JSXMemberExpr),

    JSXNamespacedName(JSXNamespacedName),

    JSXEmpty(JSXEmptyExpr),

    JSXElement(Box<JSXElement>),

    JSXFragment(JSXFragment),

    TsTypeAssertion(TsTypeAssertion),

    TsConstAssertion(TsConstAssertion),

    TsNonNull(TsNonNullExpr),

    TsAs(TsAsExpr),

    TsInstantiation(TsInstantiation),

    TsSatisfies(TsSatisfiesExpr),

    PrivateName(PrivateName),

    OptChain(OptChainExpr),

    Invalid(Invalid),
}

impl crate::common::Spanned for Expr {
    fn span(&self) -> crate::common::Span {
        match self {
            Expr::This(f0) => crate::common::Spanned::span(f0),
            Expr::Array(f0) => crate::common::Spanned::span(f0),
            Expr::Object(f0) => crate::common::Spanned::span(f0),
            Expr::Fn(f0) => crate::common::Spanned::span(f0),
            Expr::Unary(f0) => crate::common::Spanned::span(f0),
            Expr::Update(f0) => crate::common::Spanned::span(f0),
            Expr::Bin(f0) => crate::common::Spanned::span(f0),
            Expr::Assign(f0) => crate::common::Spanned::span(f0),
            Expr::Member(f0) => crate::common::Spanned::span(f0),
            Expr::SuperProp(f0) => crate::common::Spanned::span(f0),
            Expr::Cond(f0) => crate::common::Spanned::span(f0),
            Expr::Call(f0) => crate::common::Spanned::span(f0),
            Expr::New(f0) => crate::common::Spanned::span(f0),
            Expr::Seq(f0) => crate::common::Spanned::span(f0),
            Expr::Ident(f0) => crate::common::Spanned::span(f0),
            Expr::Lit(f0) => crate::common::Spanned::span(f0),
            Expr::Tpl(f0) => crate::common::Spanned::span(f0),
            Expr::TaggedTpl(f0) => crate::common::Spanned::span(f0),
            Expr::Arrow(f0) => crate::common::Spanned::span(f0),
            Expr::Class(f0) => crate::common::Spanned::span(f0),
            Expr::Yield(f0) => crate::common::Spanned::span(f0),
            Expr::MetaProp(f0) => crate::common::Spanned::span(f0),
            Expr::Await(f0) => crate::common::Spanned::span(f0),
            Expr::Paren(f0) => crate::common::Spanned::span(f0),
            Expr::JSXMember(f0) => crate::common::Spanned::span(f0),
            Expr::JSXNamespacedName(f0) => crate::common::Spanned::span(f0),
            Expr::JSXEmpty(f0) => crate::common::Spanned::span(f0),
            Expr::JSXElement(f0) => crate::common::Spanned::span(f0),
            Expr::JSXFragment(f0) => crate::common::Spanned::span(f0),
            Expr::TsTypeAssertion(f0) => crate::common::Spanned::span(f0),
            Expr::TsConstAssertion(f0) => crate::common::Spanned::span(f0),
            Expr::TsNonNull(f0) => crate::common::Spanned::span(f0),
            Expr::TsAs(f0) => crate::common::Spanned::span(f0),
            Expr::TsInstantiation(f0) => crate::common::Spanned::span(f0),
            Expr::TsSatisfies(f0) => crate::common::Spanned::span(f0),
            Expr::PrivateName(f0) => crate::common::Spanned::span(f0),
            Expr::OptChain(f0) => crate::common::Spanned::span(f0),
            Expr::Invalid(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ThisExpr> for Expr {
    fn from(v: ThisExpr) -> Self {
        Expr::This(v)
    }
}

impl From<ArrayLit> for Expr {
    fn from(v: ArrayLit) -> Self {
        Expr::Array(v)
    }
}

impl From<ObjectLit> for Expr {
    fn from(v: ObjectLit) -> Self {
        Expr::Object(v)
    }
}

impl From<FnExpr> for Expr {
    fn from(v: FnExpr) -> Self {
        Expr::Fn(v)
    }
}

impl From<UnaryExpr> for Expr {
    fn from(v: UnaryExpr) -> Self {
        Expr::Unary(v)
    }
}

impl From<UpdateExpr> for Expr {
    fn from(v: UpdateExpr) -> Self {
        Expr::Update(v)
    }
}

impl From<BinExpr> for Expr {
    fn from(v: BinExpr) -> Self {
        Expr::Bin(v)
    }
}

impl From<AssignExpr> for Expr {
    fn from(v: AssignExpr) -> Self {
        Expr::Assign(v)
    }
}

impl From<MemberExpr> for Expr {
    fn from(v: MemberExpr) -> Self {
        Expr::Member(v)
    }
}

impl From<SuperPropExpr> for Expr {
    fn from(v: SuperPropExpr) -> Self {
        Expr::SuperProp(v)
    }
}

impl From<CondExpr> for Expr {
    fn from(v: CondExpr) -> Self {
        Expr::Cond(v)
    }
}

impl From<CallExpr> for Expr {
    fn from(v: CallExpr) -> Self {
        Expr::Call(v)
    }
}

impl From<NewExpr> for Expr {
    fn from(v: NewExpr) -> Self {
        Expr::New(v)
    }
}

impl From<SeqExpr> for Expr {
    fn from(v: SeqExpr) -> Self {
        Expr::Seq(v)
    }
}

impl From<Ident> for Expr {
    fn from(v: Ident) -> Self {
        Expr::Ident(v)
    }
}

impl From<Lit> for Expr {
    fn from(v: Lit) -> Self {
        Expr::Lit(v)
    }
}

impl From<Tpl> for Expr {
    fn from(v: Tpl) -> Self {
        Expr::Tpl(v)
    }
}

impl From<TaggedTpl> for Expr {
    fn from(v: TaggedTpl) -> Self {
        Expr::TaggedTpl(v)
    }
}

impl From<ArrowExpr> for Expr {
    fn from(v: ArrowExpr) -> Self {
        Expr::Arrow(v)
    }
}

impl From<ClassExpr> for Expr {
    fn from(v: ClassExpr) -> Self {
        Expr::Class(v)
    }
}

impl From<YieldExpr> for Expr {
    fn from(v: YieldExpr) -> Self {
        Expr::Yield(v)
    }
}

impl From<MetaPropExpr> for Expr {
    fn from(v: MetaPropExpr) -> Self {
        Expr::MetaProp(v)
    }
}

impl From<AwaitExpr> for Expr {
    fn from(v: AwaitExpr) -> Self {
        Expr::Await(v)
    }
}

impl From<ParenExpr> for Expr {
    fn from(v: ParenExpr) -> Self {
        Expr::Paren(v)
    }
}

impl From<JSXMemberExpr> for Expr {
    fn from(v: JSXMemberExpr) -> Self {
        Expr::JSXMember(v)
    }
}

impl From<JSXNamespacedName> for Expr {
    fn from(v: JSXNamespacedName) -> Self {
        Expr::JSXNamespacedName(v)
    }
}

impl From<JSXEmptyExpr> for Expr {
    fn from(v: JSXEmptyExpr) -> Self {
        Expr::JSXEmpty(v)
    }
}

impl From<Box<JSXElement>> for Expr {
    fn from(v: Box<JSXElement>) -> Self {
        Expr::JSXElement(v)
    }
}

impl From<JSXFragment> for Expr {
    fn from(v: JSXFragment) -> Self {
        Expr::JSXFragment(v)
    }
}

impl From<TsTypeAssertion> for Expr {
    fn from(v: TsTypeAssertion) -> Self {
        Expr::TsTypeAssertion(v)
    }
}

impl From<TsConstAssertion> for Expr {
    fn from(v: TsConstAssertion) -> Self {
        Expr::TsConstAssertion(v)
    }
}

impl From<TsNonNullExpr> for Expr {
    fn from(v: TsNonNullExpr) -> Self {
        Expr::TsNonNull(v)
    }
}

impl From<TsAsExpr> for Expr {
    fn from(v: TsAsExpr) -> Self {
        Expr::TsAs(v)
    }
}

impl From<TsInstantiation> for Expr {
    fn from(v: TsInstantiation) -> Self {
        Expr::TsInstantiation(v)
    }
}

impl From<TsSatisfiesExpr> for Expr {
    fn from(v: TsSatisfiesExpr) -> Self {
        Expr::TsSatisfies(v)
    }
}

impl From<PrivateName> for Expr {
    fn from(v: PrivateName) -> Self {
        Expr::PrivateName(v)
    }
}

impl From<OptChainExpr> for Expr {
    fn from(v: OptChainExpr) -> Self {
        Expr::OptChain(v)
    }
}

impl From<Invalid> for Expr {
    fn from(v: Invalid) -> Self {
        Expr::Invalid(v)
    }
}

impl MemberProp {
    /// Whether this is a computed property, `a[b]`.
    pub fn is_computed(&self) -> bool {
        matches!(self, MemberProp::Computed(..))
    }
}

impl Expr {
    /// Whether this is a sequence expression.
    pub fn is_seq(&self) -> bool {
        matches!(self, Expr::Seq(..))
    }
}

impl Expr {
    pub fn is_fn_expr(&self) -> bool {
        matches!(self, Expr::Fn(..))
    }

    pub fn as_member(&self) -> Option<&MemberExpr> {
        match self {
            Expr::Member(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_ident(&self) -> Option<&Ident> {
        match self {
            Expr::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut Ident> {
        match self {
            Expr::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_arrow(&self) -> bool {
        matches!(self, Expr::Arrow(..))
    }

    pub fn as_await_expr(&self) -> Option<&AwaitExpr> {
        match self {
            Expr::Await(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_opt_chain(&self) -> bool {
        matches!(self, Expr::OptChain(..))
    }
}

bridge_from!(Box<Expr>, Box<JSXElement>, JSXElement);

// Memory layout depends on the version of rustc.
// #[cfg(target_pointer_width = "64")]
// assert_eq_size!(Expr, [u8; 80]);

impl Expr {
    /// Creates `void 0`.
    #[inline]
    pub fn undefined(span: Span) -> Box<Expr> {
        UnaryExpr {
            span,
            op: op!("void"),
            arg: Lit::Num(Number {
                span,
                value: 0.0,
                raw: None,
            })
            .into(),
        }
        .into()
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Expr::Lit(Lit::Null(_)))
    }

    pub fn leftmost(&self) -> Option<&Ident> {
        match self {
            Expr::Ident(i) => Some(i),
            Expr::Member(MemberExpr { obj, .. }) => obj.leftmost(),
            Expr::OptChain(opt) => opt.base.as_member()?.obj.leftmost(),
            _ => None,
        }
    }

    pub fn is_ident_ref_to<S>(&self, ident: &S) -> bool
    where
        S: ?Sized,
        Atom: PartialEq<S>,
    {
        match self {
            Expr::Ident(i) => i.sym == *ident,
            _ => false,
        }
    }

    /// Unwraps an expression with a given function.
    ///
    /// If the provided function returns [Some], the function is called again
    /// with the returned value. If the provided functions returns [None],
    /// the last expression is returned.
    pub fn unwrap_with<'a, F>(&'a self, mut op: F) -> &'a Expr
    where
        F: FnMut(&'a Expr) -> Option<&'a Expr>,
    {
        let mut cur = self;
        loop {
            match op(cur) {
                Some(next) => cur = next,
                None => return cur,
            }
        }
    }

    /// Normalize parenthesized expressions.
    ///
    /// This will normalize `(foo)`, `((foo))`, ... to `foo`.
    ///
    /// If `self` is not a parenthesized expression, it will be returned as is.
    pub fn unwrap_parens(&self) -> &Expr {
        self.unwrap_with(|e| {
            if let Expr::Paren(expr) = e {
                Some(&expr.expr)
            } else {
                None
            }
        })
    }

    /// Normalize sequences and parenthesized expressions.
    ///
    /// This returns the last expression of a sequence expression or the
    /// expression of a parenthesized expression.
    pub fn unwrap_seqs_and_parens(&self) -> &Self {
        self.unwrap_with(|expr| match expr {
            Expr::Seq(SeqExpr { exprs, .. }) => exprs.last().map(|v| &**v),
            Expr::Paren(ParenExpr { expr, .. }) => Some(expr),
            _ => None,
        })
    }

    /// Creates an expression from `exprs`. This will return first element if
    /// the length is 1 and a sequential expression otherwise.
    ///
    /// # Panics
    ///
    /// Panics if `exprs` is empty.
    pub fn from_exprs(mut exprs: Vec<Box<Expr>>) -> Box<Expr> {
        debug_assert!(!exprs.is_empty(), "`exprs` must not be empty");

        if exprs.len() == 1 {
            exprs.remove(0)
        } else {
            SeqExpr {
                span: DUMMY_SP,
                exprs,
            }
            .into()
        }
    }

    #[deprecated(note = "Use `directness_matters` instead")]
    pub fn directness_maters(&self) -> bool {
        self.directness_matters()
    }

    /// Returns true for `eval` and member expressions, including optional-chain
    /// member expressions such as `obj?.method` and `super` property accesses
    /// such as `super.method`.
    ///
    /// Wrapping such an expression in a sequence expression, e.g.
    /// `(0, super.method)()`, changes the `this` value of the call (or turns a
    /// direct `eval` into an indirect one), so the wrapper must be kept.
    pub fn directness_matters(&self) -> bool {
        self.is_ident_ref_to("eval")
            || match self {
                Expr::Member(..) | Expr::SuperProp(..) => true,
                Expr::OptChain(e) => matches!(&*e.base, OptChainBase::Member(..)),
                _ => false,
            }
    }

    pub fn with_span(mut self, span: Span) -> Expr {
        self.set_span(span);
        self
    }

    pub fn set_span(&mut self, span: Span) {
        match self {
            Expr::Ident(i) => {
                i.span = span;
            }
            Expr::This(e) => e.span = span,
            Expr::Array(e) => e.span = span,
            Expr::Object(e) => e.span = span,
            Expr::Fn(e) => e.function.span = span,
            Expr::Unary(e) => e.span = span,
            Expr::Update(e) => e.span = span,
            Expr::Bin(e) => e.span = span,
            Expr::Assign(e) => e.span = span,
            Expr::Member(e) => e.span = span,
            Expr::SuperProp(e) => e.span = span,
            Expr::Cond(e) => e.span = span,
            Expr::Call(e) => e.span = span,
            Expr::New(e) => e.span = span,
            Expr::Seq(e) => e.span = span,
            Expr::Tpl(e) => e.span = span,
            Expr::TaggedTpl(e) => e.span = span,
            Expr::Arrow(e) => e.span = span,
            Expr::Class(e) => e.class.span = span,
            Expr::Yield(e) => e.span = span,
            Expr::Invalid(e) => e.span = span,
            Expr::TsAs(e) => e.span = span,
            Expr::TsTypeAssertion(e) => e.span = span,
            Expr::TsConstAssertion(e) => e.span = span,
            Expr::TsSatisfies(e) => e.span = span,
            Expr::TsNonNull(e) => e.span = span,
            Expr::TsInstantiation(e) => e.span = span,
            Expr::MetaProp(e) => e.span = span,
            Expr::Await(e) => e.span = span,
            Expr::Paren(e) => e.span = span,
            Expr::JSXMember(e) => e.span = span,
            Expr::JSXNamespacedName(e) => e.span = span,
            Expr::JSXEmpty(e) => e.span = span,
            Expr::JSXElement(e) => e.span = span,
            Expr::JSXFragment(e) => e.span = span,
            Expr::PrivateName(e) => e.span = span,
            Expr::OptChain(e) => e.span = span,
            Expr::Lit(e) => e.set_span(span),
        }
    }
}

// Implement Clone without inline to avoid multiple copies of the
// implementation.
impl Clone for Expr {
    fn clone(&self) -> Self {
        use Expr::*;
        match self {
            This(e) => This(*e),
            Array(e) => Array(e.clone()),
            Object(e) => Object(e.clone()),
            Fn(e) => Fn(e.clone()),
            Unary(e) => Unary(e.clone()),
            Update(e) => Update(e.clone()),
            Bin(e) => Bin(e.clone()),
            Assign(e) => Assign(e.clone()),
            Member(e) => Member(e.clone()),
            SuperProp(e) => SuperProp(e.clone()),
            Cond(e) => Cond(e.clone()),
            Call(e) => Call(e.clone()),
            New(e) => New(e.clone()),
            Seq(e) => Seq(e.clone()),
            Ident(e) => Ident(e.clone()),
            Lit(e) => Lit(e.clone()),
            Tpl(e) => Tpl(e.clone()),
            TaggedTpl(e) => TaggedTpl(e.clone()),
            Arrow(e) => Arrow(e.clone()),
            Class(e) => Class(e.clone()),
            Yield(e) => Yield(e.clone()),
            MetaProp(e) => MetaProp(*e),
            Await(e) => Await(e.clone()),
            Paren(e) => Paren(e.clone()),
            JSXMember(e) => JSXMember(e.clone()),
            JSXNamespacedName(e) => JSXNamespacedName(e.clone()),
            JSXEmpty(e) => JSXEmpty(*e),
            JSXElement(e) => JSXElement(e.clone()),
            JSXFragment(e) => JSXFragment(e.clone()),
            TsTypeAssertion(e) => TsTypeAssertion(e.clone()),
            TsConstAssertion(e) => TsConstAssertion(e.clone()),
            TsNonNull(e) => TsNonNull(e.clone()),
            TsAs(e) => TsAs(e.clone()),
            TsInstantiation(e) => TsInstantiation(e.clone()),
            PrivateName(e) => PrivateName(e.clone()),
            OptChain(e) => OptChain(e.clone()),
            Invalid(e) => Invalid(*e),
            TsSatisfies(e) => TsSatisfies(e.clone()),
        }
    }
}

impl Take for Expr {
    fn dummy() -> Self {
        Invalid { span: DUMMY_SP }.into()
    }
}

impl Default for Expr {
    fn default() -> Self {
        Expr::Invalid(Default::default())
    }
}

bridge_expr_from!(Ident, IdentName);
bridge_expr_from!(Ident, Id);
bridge_expr_from!(FnExpr, Function);
bridge_expr_from!(ClassExpr, Class);

macro_rules! boxed_expr {
    ($T:ty) => {
        bridge_from!(Box<Expr>, Expr, $T);
    };
}

boxed_expr!(ThisExpr);
boxed_expr!(ArrayLit);
boxed_expr!(ObjectLit);
boxed_expr!(FnExpr);
boxed_expr!(UnaryExpr);
boxed_expr!(UpdateExpr);
boxed_expr!(BinExpr);
boxed_expr!(AssignExpr);
boxed_expr!(MemberExpr);
boxed_expr!(SuperPropExpr);
boxed_expr!(CondExpr);
boxed_expr!(CallExpr);
boxed_expr!(NewExpr);
boxed_expr!(SeqExpr);
bridge_from!(Box<Expr>, Expr, Ident);
boxed_expr!(Lit);
boxed_expr!(Tpl);
boxed_expr!(TaggedTpl);
boxed_expr!(ArrowExpr);
boxed_expr!(ClassExpr);
boxed_expr!(YieldExpr);
boxed_expr!(MetaPropExpr);
boxed_expr!(AwaitExpr);
boxed_expr!(ParenExpr);
boxed_expr!(JSXMemberExpr);
boxed_expr!(JSXNamespacedName);
boxed_expr!(JSXEmptyExpr);
boxed_expr!(Box<JSXElement>);
boxed_expr!(JSXFragment);
boxed_expr!(TsTypeAssertion);
boxed_expr!(TsSatisfiesExpr);
boxed_expr!(TsConstAssertion);
boxed_expr!(TsNonNullExpr);
boxed_expr!(TsAsExpr);
boxed_expr!(TsInstantiation);
boxed_expr!(PrivateName);
boxed_expr!(OptChainExpr);
boxed_expr!(Invalid);

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct ThisExpr {
    pub span: Span,
}

impl crate::common::Spanned for ThisExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for ThisExpr {
    fn dummy() -> Self {
        ThisExpr { span: DUMMY_SP }
    }
}

/// Array literal.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ArrayLit {
    pub span: Span,

    pub elems: Vec<Option<ExprOrSpread>>,
}

impl crate::common::Spanned for ArrayLit {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for ArrayLit {
    fn dummy() -> Self {
        ArrayLit {
            span: DUMMY_SP,
            elems: Default::default(),
        }
    }
}

/// Object literal.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ObjectLit {
    pub span: Span,

    pub props: Vec<PropOrSpread>,
}

impl crate::common::Spanned for ObjectLit {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl ObjectLit {
    /// See [ImportWith] for details.
    ///
    /// Returns [None] if this is not a valid for `with` of [crate::ast::ImportDecl].
    pub fn as_import_with(&self) -> Option<ImportWith> {
        let mut values = Vec::new();
        for prop in &self.props {
            match prop {
                PropOrSpread::Spread(..) => return None,
                PropOrSpread::Prop(prop) => match &**prop {
                    Prop::KeyValue(kv) => {
                        let key = match &kv.key {
                            PropName::Ident(i) => i.clone(),
                            PropName::Str(s) => {
                                let name = s.value.as_str()?;
                                IdentName::new(name.to_string().into(), s.span)
                            }
                            _ => return None,
                        };

                        values.push(ImportWithItem {
                            key,
                            value: match &*kv.value {
                                Expr::Lit(Lit::Str(s)) => s.clone(),
                                _ => return None,
                            },
                        });
                    }
                    _ => return None,
                },
            }
        }

        Some(ImportWith {
            span: self.span,
            values,
        })
    }
}

impl From<ImportWith> for ObjectLit {
    fn from(v: ImportWith) -> Self {
        ObjectLit {
            span: v.span,
            props: v
                .values
                .into_iter()
                .map(|item| {
                    PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp {
                        key: PropName::Ident(item.key),
                        value: Lit::Str(item.value).into(),
                    })))
                })
                .collect(),
        }
    }
}

/// According to the current spec `with` of [crate::ast::ImportDecl] can only have
/// strings or idents as keys, can't be nested, can only have string literals as
/// values:

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportWith {
    pub span: Span,
    pub values: Vec<ImportWithItem>,
}

impl ImportWith {
    pub fn get(&self, key: &str) -> Option<&Str> {
        self.values.iter().find_map(|item| {
            if item.key.sym == key {
                Some(&item.value)
            } else {
                None
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportWithItem {
    pub key: IdentName,
    pub value: Str,
}

impl Take for ObjectLit {
    fn dummy() -> Self {
        ObjectLit {
            span: DUMMY_SP,
            props: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PropOrSpread {
    /// Spread properties, e.g., `{a: 1, ...obj, b: 2}`.
    Spread(SpreadElement),

    Prop(Box<Prop>),
}

impl crate::common::Spanned for PropOrSpread {
    fn span(&self) -> crate::common::Span {
        match self {
            PropOrSpread::Spread(f0) => crate::common::Spanned::span(f0),
            PropOrSpread::Prop(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<SpreadElement> for PropOrSpread {
    fn from(v: SpreadElement) -> Self {
        PropOrSpread::Spread(v)
    }
}

impl From<Box<Prop>> for PropOrSpread {
    fn from(v: Box<Prop>) -> Self {
        PropOrSpread::Prop(v)
    }
}

bridge_from!(PropOrSpread, Box<Prop>, Prop);

impl Take for PropOrSpread {
    fn dummy() -> Self {
        PropOrSpread::Spread(SpreadElement {
            dot3_token: DUMMY_SP,
            expr: Take::dummy(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct SpreadElement {
    pub dot3_token: Span,

    pub expr: Box<Expr>,
}

impl crate::common::Spanned for SpreadElement {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.dot3_token)
            .with_hi(crate::common::Spanned::span(&self.expr).hi())
    }
}

impl Take for SpreadElement {
    fn dummy() -> Self {
        SpreadElement {
            dot3_token: DUMMY_SP,
            expr: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct UnaryExpr {
    pub span: Span,

    pub op: UnaryOp,

    pub arg: Box<Expr>,
}

impl crate::common::Spanned for UnaryExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for UnaryExpr {
    fn dummy() -> Self {
        UnaryExpr {
            span: DUMMY_SP,
            op: op!("!"),
            arg: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct UpdateExpr {
    pub span: Span,

    pub op: UpdateOp,

    pub prefix: bool,

    pub arg: Box<Expr>,
}

impl crate::common::Spanned for UpdateExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for UpdateExpr {
    fn dummy() -> Self {
        UpdateExpr {
            span: DUMMY_SP,
            op: op!("++"),
            prefix: false,
            arg: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct BinExpr {
    pub span: Span,

    pub op: BinaryOp,

    pub left: Box<Expr>,

    pub right: Box<Expr>,
}

impl crate::common::Spanned for BinExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for BinExpr {
    fn dummy() -> Self {
        BinExpr {
            span: DUMMY_SP,
            op: op!("*"),
            left: Take::dummy(),
            right: Take::dummy(),
        }
    }
}

/// Function expression.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct FnExpr {
    pub ident: Option<Ident>,

    pub function: Box<Function>,
}

impl crate::common::Spanned for FnExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.function)
    }
}

impl Take for FnExpr {
    fn dummy() -> Self {
        FnExpr {
            ident: None,
            function: Take::dummy(),
        }
    }
}

impl From<Box<Function>> for FnExpr {
    fn from(function: Box<Function>) -> Self {
        Self {
            ident: None,
            function,
        }
    }
}

bridge_from!(FnExpr, Box<Function>, Function);
bridge_expr_from!(FnExpr, Box<Function>);

/// Class expression.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ClassExpr {
    pub ident: Option<Ident>,

    pub class: Box<Class>,
}

impl crate::common::Spanned for ClassExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.class)
    }
}

impl Take for ClassExpr {
    fn dummy() -> Self {
        ClassExpr {
            ident: None,
            class: Take::dummy(),
        }
    }
}

impl From<Box<Class>> for ClassExpr {
    fn from(class: Box<Class>) -> Self {
        Self { ident: None, class }
    }
}

bridge_from!(ClassExpr, Box<Class>, Class);
bridge_expr_from!(ClassExpr, Box<Class>);

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct AssignExpr {
    pub span: Span,

    pub op: AssignOp,

    pub left: AssignTarget,

    pub right: Box<Expr>,
}

impl crate::common::Spanned for AssignExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for AssignExpr {
    fn dummy() -> Self {
        AssignExpr {
            span: DUMMY_SP,
            op: op!("="),
            left: Take::dummy(),
            right: Take::dummy(),
        }
    }
}

impl AssignExpr {
    pub fn is_simple_assign(&self) -> bool {
        self.op == op!("=") && self.left.as_ident().is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct MemberExpr {
    pub span: Span,

    pub obj: Box<Expr>,

    pub prop: MemberProp,
}

impl crate::common::Spanned for MemberExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MemberProp {
    Ident(IdentName),

    PrivateName(PrivateName),

    Computed(ComputedPropName),
}

impl crate::common::Spanned for MemberProp {
    fn span(&self) -> crate::common::Span {
        match self {
            MemberProp::Ident(f0) => crate::common::Spanned::span(f0),
            MemberProp::PrivateName(f0) => crate::common::Spanned::span(f0),
            MemberProp::Computed(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<IdentName> for MemberProp {
    fn from(v: IdentName) -> Self {
        MemberProp::Ident(v)
    }
}

impl From<PrivateName> for MemberProp {
    fn from(v: PrivateName) -> Self {
        MemberProp::PrivateName(v)
    }
}

impl From<ComputedPropName> for MemberProp {
    fn from(v: ComputedPropName) -> Self {
        MemberProp::Computed(v)
    }
}

impl MemberProp {
    pub fn as_ident(&self) -> Option<&IdentName> {
        match self {
            MemberProp::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut IdentName> {
        match self {
            MemberProp::Ident(v) => Some(v),
            _ => None,
        }
    }
}

impl MemberProp {
    pub fn is_ident_with(&self, sym: &str) -> bool {
        matches!(self, MemberProp::Ident(i) if i.sym == sym)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct SuperPropExpr {
    pub span: Span,

    pub obj: Super,

    pub prop: SuperProp,
}

impl crate::common::Spanned for SuperPropExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SuperProp {
    Ident(IdentName),

    Computed(ComputedPropName),
}

impl crate::common::Spanned for SuperProp {
    fn span(&self) -> crate::common::Span {
        match self {
            SuperProp::Ident(f0) => crate::common::Spanned::span(f0),
            SuperProp::Computed(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<IdentName> for SuperProp {
    fn from(v: IdentName) -> Self {
        SuperProp::Ident(v)
    }
}

impl From<ComputedPropName> for SuperProp {
    fn from(v: ComputedPropName) -> Self {
        SuperProp::Computed(v)
    }
}

impl SuperProp {
    pub fn as_ident(&self) -> Option<&IdentName> {
        match self {
            SuperProp::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut IdentName> {
        match self {
            SuperProp::Ident(v) => Some(v),
            _ => None,
        }
    }
}

impl Take for MemberExpr {
    fn dummy() -> Self {
        MemberExpr {
            span: DUMMY_SP,
            obj: Take::dummy(),
            prop: Take::dummy(),
        }
    }
}

impl Take for MemberProp {
    fn dummy() -> Self {
        Default::default()
    }
}

impl Default for MemberProp {
    fn default() -> Self {
        MemberProp::Ident(Default::default())
    }
}

impl Take for SuperProp {
    fn dummy() -> Self {
        SuperProp::Ident(Default::default())
    }
}

impl Default for SuperProp {
    fn default() -> Self {
        SuperProp::Ident(Default::default())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct CondExpr {
    pub span: Span,

    pub test: Box<Expr>,

    pub cons: Box<Expr>,

    pub alt: Box<Expr>,
}

impl crate::common::Spanned for CondExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for CondExpr {
    fn dummy() -> Self {
        CondExpr {
            span: DUMMY_SP,
            test: Take::dummy(),
            cons: Take::dummy(),
            alt: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct CallExpr {
    pub span: Span,
    pub ctxt: SyntaxContext,

    pub callee: Callee,

    pub args: Vec<ExprOrSpread>,

    pub type_args: Option<Box<TsTypeParamInstantiation>>,
    // pub type_params: Option<TsTypeParamInstantiation>,
}

impl crate::common::Spanned for CallExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for CallExpr {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct NewExpr {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub callee: Box<Expr>,

    pub args: Option<Vec<ExprOrSpread>>,

    pub type_args: Option<Box<TsTypeParamInstantiation>>,
    // pub type_params: Option<TsTypeParamInstantiation>,
}

impl crate::common::Spanned for NewExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for NewExpr {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct SeqExpr {
    pub span: Span,

    pub exprs: Vec<Box<Expr>>,
}

impl crate::common::Spanned for SeqExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for SeqExpr {
    fn dummy() -> Self {
        SeqExpr {
            span: DUMMY_SP,
            exprs: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ArrowExpr {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub params: Vec<Pat>,

    /// This is boxed to reduce the type size of [Expr].
    pub body: Box<ArrowFunctionBody>,

    pub is_async: bool,

    pub is_generator: bool,

    pub type_params: Option<Box<TsTypeParamDecl>>,

    pub return_type: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for ArrowExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for ArrowExpr {
    fn dummy() -> Self {
        ArrowExpr {
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct YieldExpr {
    pub span: Span,

    pub arg: Option<Box<Expr>>,

    pub delegate: bool,
}

impl crate::common::Spanned for YieldExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for YieldExpr {
    fn dummy() -> Self {
        YieldExpr {
            span: DUMMY_SP,
            arg: Take::dummy(),
            delegate: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct MetaPropExpr {
    pub span: Span,
    pub kind: MetaPropKind,
}

impl crate::common::Spanned for MetaPropExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Copy, Eq, PartialEq, PartialOrd, Ord, Hash)]
pub enum MetaPropKind {
    /// `new.target`
    NewTarget,
    /// `import.meta`
    ImportMeta,
}

impl MetaPropKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            MetaPropKind::NewTarget => "new.target",
            MetaPropKind::ImportMeta => "import.meta",
        }
    }
}

impl std::str::FromStr for MetaPropKind {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "new.target" => Ok(MetaPropKind::NewTarget),
            "import.meta" => Ok(MetaPropKind::ImportMeta),
            _ => Err(()),
        }
    }
}

impl std::fmt::Debug for MetaPropKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl std::fmt::Display for MetaPropKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.as_str(), f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct AwaitExpr {
    pub span: Span,

    pub arg: Box<Expr>,
}

impl crate::common::Spanned for AwaitExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Tpl {
    pub span: Span,

    pub exprs: Vec<Box<Expr>>,

    pub quasis: Vec<TplElement>,
}

impl crate::common::Spanned for Tpl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Tpl {
    fn dummy() -> Self {
        Tpl {
            span: DUMMY_SP,
            exprs: Take::dummy(),
            quasis: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TaggedTpl {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub tag: Box<Expr>,

    pub type_params: Option<Box<TsTypeParamInstantiation>>,

    /// This is boxed to reduce the type size of [Expr].
    pub tpl: Box<Tpl>,
}

impl crate::common::Spanned for TaggedTpl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for TaggedTpl {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TplElement {
    pub span: Span,
    pub tail: bool,

    /// This value is never used by `swc_ecma_codegen`, and this fact is
    /// considered as a public API.
    ///
    /// If you are going to use codegen right after creating a [TplElement], you
    /// don't have to worry about this value.
    pub cooked: Option<Wtf8Atom>,

    /// You may need to perform. `.replace("\r\n", "\n").replace('\r', "\n")` on
    /// this value.
    pub raw: Atom,
}

impl crate::common::Spanned for TplElement {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for TplElement {
    fn dummy() -> Self {
        TplElement {
            span: DUMMY_SP,
            tail: Default::default(),
            cooked: None,
            raw: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ParenExpr {
    pub span: Span,

    pub expr: Box<Expr>,
}

impl crate::common::Spanned for ParenExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
impl Take for ParenExpr {
    fn dummy() -> Self {
        ParenExpr {
            span: DUMMY_SP,
            expr: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Callee {
    Super(Super),

    Import(Import),

    Expr(Box<Expr>),
}

impl crate::common::Spanned for Callee {
    fn span(&self) -> crate::common::Span {
        match self {
            Callee::Super(f0) => crate::common::Spanned::span(f0),
            Callee::Import(f0) => crate::common::Spanned::span(f0),
            Callee::Expr(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Super> for Callee {
    fn from(v: Super) -> Self {
        Callee::Super(v)
    }
}

impl From<Import> for Callee {
    fn from(v: Import) -> Self {
        Callee::Import(v)
    }
}

impl From<Box<Expr>> for Callee {
    fn from(v: Box<Expr>) -> Self {
        Callee::Expr(v)
    }
}

impl Callee {
    pub fn as_expr(&self) -> Option<&Expr> {
        match self {
            Callee::Expr(v) => Some(v),
            _ => None,
        }
    }
}

impl Default for Callee {
    fn default() -> Self {
        Callee::Super(Default::default())
    }
}

impl Take for Callee {
    fn dummy() -> Self {
        Callee::Super(Take::dummy())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy, Default)]
pub struct Super {
    pub span: Span,
}

impl crate::common::Spanned for Super {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Super {
    fn dummy() -> Self {
        Super { span: DUMMY_SP }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct Import {
    pub span: Span,
    pub phase: ImportPhase,
}

impl crate::common::Spanned for Import {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Import {
    fn dummy() -> Self {
        Import {
            span: DUMMY_SP,
            phase: ImportPhase::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExprOrSpread {
    pub spread: Option<Span>,

    pub expr: Box<Expr>,
}

impl Spanned for ExprOrSpread {
    #[inline]
    fn span(&self) -> Span {
        let expr = self.expr.span();
        match self.spread {
            Some(spread) => expr.with_lo(spread.lo()),
            None => expr,
        }
    }

    #[inline]
    fn span_lo(&self) -> BytePos {
        match self.spread {
            Some(s) => s.lo,
            None => self.expr.span_lo(),
        }
    }

    #[inline]
    fn span_hi(&self) -> BytePos {
        self.expr.span_hi()
    }
}

impl From<Box<Expr>> for ExprOrSpread {
    fn from(expr: Box<Expr>) -> Self {
        Self { expr, spread: None }
    }
}

bridge_from!(ExprOrSpread, Box<Expr>, Expr);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum ArrowFunctionBody {
    FunctionBody(FunctionBody),

    Expr(Box<Expr>),
}

impl crate::common::Spanned for ArrowFunctionBody {
    fn span(&self) -> crate::common::Span {
        match self {
            ArrowFunctionBody::FunctionBody(f0) => crate::common::Spanned::span(f0),
            ArrowFunctionBody::Expr(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<FunctionBody> for ArrowFunctionBody {
    fn from(v: FunctionBody) -> Self {
        ArrowFunctionBody::FunctionBody(v)
    }
}

impl From<Box<Expr>> for ArrowFunctionBody {
    fn from(v: Box<Expr>) -> Self {
        ArrowFunctionBody::Expr(v)
    }
}

impl ArrowFunctionBody {
    pub fn as_expr(&self) -> Option<&Expr> {
        match self {
            ArrowFunctionBody::Expr(v) => Some(v),
            _ => None,
        }
    }
}

/// Deprecated alias for [`ArrowFunctionBody`].
///
/// This alias preserves only the former type name. The former
/// `BlockStmtOrExpr::BlockStmt` variant has been replaced by
/// [`ArrowFunctionBody::FunctionBody`].
#[deprecated(
    note = "Use `ArrowFunctionBody`; its block variant is `ArrowFunctionBody::FunctionBody`"
)]
pub type BlockStmtOrExpr = ArrowFunctionBody;

impl Default for ArrowFunctionBody {
    fn default() -> Self {
        ArrowFunctionBody::FunctionBody(Default::default())
    }
}

impl<T> From<T> for ArrowFunctionBody
where
    T: Into<Expr>,
{
    fn from(e: T) -> Self {
        Self::Expr(Box::new(e.into()))
    }
}

impl Take for ArrowFunctionBody {
    fn dummy() -> Self {
        ArrowFunctionBody::Expr(Take::dummy())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AssignTarget {
    Simple(SimpleAssignTarget),

    Pat(AssignTargetPat),
}

impl crate::common::Spanned for AssignTarget {
    fn span(&self) -> crate::common::Span {
        match self {
            AssignTarget::Simple(f0) => crate::common::Spanned::span(f0),
            AssignTarget::Pat(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<SimpleAssignTarget> for AssignTarget {
    fn from(v: SimpleAssignTarget) -> Self {
        AssignTarget::Simple(v)
    }
}

impl From<AssignTargetPat> for AssignTarget {
    fn from(v: AssignTargetPat) -> Self {
        AssignTarget::Pat(v)
    }
}

impl AssignTarget {
    pub fn as_simple(&self) -> Option<&SimpleAssignTarget> {
        match self {
            AssignTarget::Simple(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_simple(&mut self) -> Option<&mut SimpleAssignTarget> {
        match self {
            AssignTarget::Simple(v) => Some(v),
            _ => None,
        }
    }
}

impl TryFrom<Pat> for AssignTarget {
    type Error = Pat;

    fn try_from(p: Pat) -> Result<Self, Self::Error> {
        Ok(match p {
            Pat::Array(a) => AssignTargetPat::Array(a).into(),
            Pat::Object(o) => AssignTargetPat::Object(o).into(),

            Pat::Ident(i) => SimpleAssignTarget::Ident(i).into(),
            Pat::Invalid(i) => SimpleAssignTarget::Invalid(i).into(),

            Pat::Expr(e) => Self::try_from(e).map_err(|e| -> Pat { e.into() })?,

            _ => return Err(p),
        })
    }
}
impl TryFrom<Box<Pat>> for AssignTarget {
    type Error = Box<Pat>;

    fn try_from(p: Box<Pat>) -> Result<Self, Self::Error> {
        (*p).try_into().map_err(Box::new)
    }
}

impl TryFrom<Box<Expr>> for AssignTarget {
    type Error = Box<Expr>;

    fn try_from(e: Box<Expr>) -> Result<Self, Self::Error> {
        Ok(Self::Simple(SimpleAssignTarget::try_from(e)?))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AssignTargetPat {
    Array(ArrayPat),

    Object(ObjectPat),

    Invalid(Invalid),
}

impl crate::common::Spanned for AssignTargetPat {
    fn span(&self) -> crate::common::Span {
        match self {
            AssignTargetPat::Array(f0) => crate::common::Spanned::span(f0),
            AssignTargetPat::Object(f0) => crate::common::Spanned::span(f0),
            AssignTargetPat::Invalid(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ArrayPat> for AssignTargetPat {
    fn from(v: ArrayPat) -> Self {
        AssignTargetPat::Array(v)
    }
}

impl From<ObjectPat> for AssignTargetPat {
    fn from(v: ObjectPat) -> Self {
        AssignTargetPat::Object(v)
    }
}

impl From<Invalid> for AssignTargetPat {
    fn from(v: Invalid) -> Self {
        AssignTargetPat::Invalid(v)
    }
}

impl Take for AssignTargetPat {
    fn dummy() -> Self {
        Default::default()
    }
}

impl Default for AssignTargetPat {
    fn default() -> Self {
        AssignTargetPat::Invalid(Take::dummy())
    }
}

impl From<AssignTargetPat> for Pat {
    fn from(pat: AssignTargetPat) -> Self {
        match pat {
            AssignTargetPat::Array(a) => a.into(),
            AssignTargetPat::Object(o) => o.into(),
            AssignTargetPat::Invalid(i) => i.into(),
        }
    }
}

impl From<AssignTargetPat> for Box<Pat> {
    fn from(pat: AssignTargetPat) -> Self {
        Box::new(pat.into())
    }
}

impl TryFrom<Pat> for AssignTargetPat {
    type Error = Pat;

    fn try_from(p: Pat) -> Result<Self, Self::Error> {
        Ok(match p {
            Pat::Array(a) => AssignTargetPat::Array(a),
            Pat::Object(o) => AssignTargetPat::Object(o),
            Pat::Invalid(i) => AssignTargetPat::Invalid(i),

            _ => return Err(p),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SimpleAssignTarget {
    /// Note: This type is to help implementing visitor and the field `type_ann`
    /// is always [None].
    Ident(BindingIdent),

    Member(MemberExpr),

    SuperProp(SuperPropExpr),

    Paren(ParenExpr),

    OptChain(OptChainExpr),

    TsAs(TsAsExpr),

    TsSatisfies(TsSatisfiesExpr),

    TsNonNull(TsNonNullExpr),

    TsTypeAssertion(TsTypeAssertion),

    TsInstantiation(TsInstantiation),

    Invalid(Invalid),
}

impl crate::common::Spanned for SimpleAssignTarget {
    fn span(&self) -> crate::common::Span {
        match self {
            SimpleAssignTarget::Ident(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::Member(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::SuperProp(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::Paren(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::OptChain(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::TsAs(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::TsSatisfies(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::TsNonNull(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::TsTypeAssertion(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::TsInstantiation(f0) => crate::common::Spanned::span(f0),
            SimpleAssignTarget::Invalid(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<BindingIdent> for SimpleAssignTarget {
    fn from(v: BindingIdent) -> Self {
        SimpleAssignTarget::Ident(v)
    }
}

impl From<MemberExpr> for SimpleAssignTarget {
    fn from(v: MemberExpr) -> Self {
        SimpleAssignTarget::Member(v)
    }
}

impl From<SuperPropExpr> for SimpleAssignTarget {
    fn from(v: SuperPropExpr) -> Self {
        SimpleAssignTarget::SuperProp(v)
    }
}

impl From<ParenExpr> for SimpleAssignTarget {
    fn from(v: ParenExpr) -> Self {
        SimpleAssignTarget::Paren(v)
    }
}

impl From<OptChainExpr> for SimpleAssignTarget {
    fn from(v: OptChainExpr) -> Self {
        SimpleAssignTarget::OptChain(v)
    }
}

impl From<TsAsExpr> for SimpleAssignTarget {
    fn from(v: TsAsExpr) -> Self {
        SimpleAssignTarget::TsAs(v)
    }
}

impl From<TsSatisfiesExpr> for SimpleAssignTarget {
    fn from(v: TsSatisfiesExpr) -> Self {
        SimpleAssignTarget::TsSatisfies(v)
    }
}

impl From<TsNonNullExpr> for SimpleAssignTarget {
    fn from(v: TsNonNullExpr) -> Self {
        SimpleAssignTarget::TsNonNull(v)
    }
}

impl From<TsTypeAssertion> for SimpleAssignTarget {
    fn from(v: TsTypeAssertion) -> Self {
        SimpleAssignTarget::TsTypeAssertion(v)
    }
}

impl From<TsInstantiation> for SimpleAssignTarget {
    fn from(v: TsInstantiation) -> Self {
        SimpleAssignTarget::TsInstantiation(v)
    }
}

impl From<Invalid> for SimpleAssignTarget {
    fn from(v: Invalid) -> Self {
        SimpleAssignTarget::Invalid(v)
    }
}

impl SimpleAssignTarget {
    pub fn as_ident(&self) -> Option<&BindingIdent> {
        match self {
            SimpleAssignTarget::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut BindingIdent> {
        match self {
            SimpleAssignTarget::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_member(&self) -> Option<&MemberExpr> {
        match self {
            SimpleAssignTarget::Member(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_opt_chain(&self) -> bool {
        matches!(self, SimpleAssignTarget::OptChain(..))
    }
}

impl TryFrom<Box<Expr>> for SimpleAssignTarget {
    type Error = Box<Expr>;

    fn try_from(e: Box<Expr>) -> Result<Self, Self::Error> {
        Ok(match *e {
            Expr::Ident(i) => SimpleAssignTarget::Ident(i.into()),
            Expr::Member(m) => SimpleAssignTarget::Member(m),
            Expr::SuperProp(s) => SimpleAssignTarget::SuperProp(s),
            Expr::OptChain(s) => SimpleAssignTarget::OptChain(s),
            Expr::Paren(s) => SimpleAssignTarget::Paren(s),
            Expr::TsAs(a) => SimpleAssignTarget::TsAs(a),
            Expr::TsSatisfies(s) => SimpleAssignTarget::TsSatisfies(s),
            Expr::TsNonNull(n) => SimpleAssignTarget::TsNonNull(n),
            Expr::TsTypeAssertion(a) => SimpleAssignTarget::TsTypeAssertion(a),
            Expr::TsInstantiation(a) => SimpleAssignTarget::TsInstantiation(a),
            _ => return Err(e),
        })
    }
}

bridge_from!(SimpleAssignTarget, BindingIdent, Ident);

impl SimpleAssignTarget {
    pub fn leftmost(&self) -> Option<&Ident> {
        match self {
            SimpleAssignTarget::Ident(i) => Some(&i.id),
            SimpleAssignTarget::Member(MemberExpr { obj, .. }) => obj.leftmost(),
            _ => None,
        }
    }
}

impl Take for SimpleAssignTarget {
    fn dummy() -> Self {
        SimpleAssignTarget::Invalid(Take::dummy())
    }
}

bridge_from!(AssignTarget, BindingIdent, Ident);
bridge_from!(AssignTarget, SimpleAssignTarget, BindingIdent);
bridge_from!(AssignTarget, SimpleAssignTarget, MemberExpr);
bridge_from!(AssignTarget, SimpleAssignTarget, SuperPropExpr);
bridge_from!(AssignTarget, SimpleAssignTarget, ParenExpr);
bridge_from!(AssignTarget, SimpleAssignTarget, TsAsExpr);
bridge_from!(AssignTarget, SimpleAssignTarget, TsSatisfiesExpr);
bridge_from!(AssignTarget, SimpleAssignTarget, TsNonNullExpr);
bridge_from!(AssignTarget, SimpleAssignTarget, TsTypeAssertion);

bridge_from!(AssignTarget, AssignTargetPat, ArrayPat);
bridge_from!(AssignTarget, AssignTargetPat, ObjectPat);

impl From<SimpleAssignTarget> for Box<Expr> {
    fn from(s: SimpleAssignTarget) -> Self {
        match s {
            SimpleAssignTarget::Ident(i) => i.into(),
            SimpleAssignTarget::Member(m) => m.into(),
            SimpleAssignTarget::SuperProp(s) => s.into(),
            SimpleAssignTarget::Paren(s) => s.into(),
            SimpleAssignTarget::OptChain(s) => s.into(),
            SimpleAssignTarget::TsAs(a) => a.into(),
            SimpleAssignTarget::TsSatisfies(s) => s.into(),
            SimpleAssignTarget::TsNonNull(n) => n.into(),
            SimpleAssignTarget::TsTypeAssertion(a) => a.into(),
            SimpleAssignTarget::TsInstantiation(a) => a.into(),
            SimpleAssignTarget::Invalid(i) => i.into(),
        }
    }
}

impl AssignTarget {
    pub fn as_ident(&self) -> Option<&BindingIdent> {
        self.as_simple()?.as_ident()
    }

    pub fn as_ident_mut(&mut self) -> Option<&mut BindingIdent> {
        self.as_mut_simple()?.as_mut_ident()
    }
}

impl Default for AssignTarget {
    fn default() -> Self {
        SimpleAssignTarget::dummy().into()
    }
}

impl Take for AssignTarget {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct OptChainExpr {
    pub span: Span,
    pub optional: bool,
    /// This is boxed to reduce the type size of [Expr].
    pub base: Box<OptChainBase>,
}

impl crate::common::Spanned for OptChainExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum OptChainBase {
    Member(MemberExpr),

    Call(OptCall),
}

impl crate::common::Spanned for OptChainBase {
    fn span(&self) -> crate::common::Span {
        match self {
            OptChainBase::Member(f0) => crate::common::Spanned::span(f0),
            OptChainBase::Call(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<MemberExpr> for OptChainBase {
    fn from(v: MemberExpr) -> Self {
        OptChainBase::Member(v)
    }
}

impl From<OptCall> for OptChainBase {
    fn from(v: OptCall) -> Self {
        OptChainBase::Call(v)
    }
}

impl OptChainBase {
    pub fn as_member(&self) -> Option<&MemberExpr> {
        match self {
            OptChainBase::Member(v) => Some(v),
            _ => None,
        }
    }
}

impl Default for OptChainBase {
    fn default() -> Self {
        OptChainBase::Member(Default::default())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct OptCall {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub callee: Box<Expr>,

    pub args: Vec<ExprOrSpread>,

    pub type_args: Option<Box<TsTypeParamInstantiation>>,
    // pub type_params: Option<TsTypeParamInstantiation>,
}

impl crate::common::Spanned for OptCall {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for OptChainExpr {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            optional: false,
            base: Box::new(OptChainBase::Member(Take::dummy())),
        }
    }
}

impl From<OptChainBase> for Expr {
    fn from(opt: OptChainBase) -> Self {
        match opt {
            OptChainBase::Call(OptCall {
                span,
                ctxt,
                callee,
                args,
                type_args,
            }) => Self::Call(CallExpr {
                callee: Callee::Expr(callee),
                args,
                span,
                type_args,
                ctxt,
            }),
            OptChainBase::Member(member) => Self::Member(member),
        }
    }
}

impl Take for OptCall {
    fn dummy() -> Self {
        Self {
            ..Default::default()
        }
    }
}

impl From<OptCall> for CallExpr {
    fn from(
        OptCall {
            span,
            ctxt,
            callee,
            args,
            type_args,
        }: OptCall,
    ) -> Self {
        Self {
            span,
            callee: Callee::Expr(callee),
            args,
            type_args,
            ctxt,
        }
    }
}

bridge_expr_from!(CallExpr, OptCall);

test_de!(
    jsx_element,
    JSXElement,
    r#"{
      "type": "JSXElement",
      "span": {
        "start": 0,
        "end": 5,
        "ctxt": 0
      },
      "opening": {
        "type": "JSXOpeningElement",
        "name": {
          "type": "Identifier",
          "span": {
            "start": 1,
            "end": 2,
            "ctxt": 0
          },
          "ctxt": 0,
          "value": "a",
          "optional": false
        },
        "span": {
          "start": 1,
          "end": 5,
          "ctxt": 0
        },
        "selfClosing": true
      },
      "children": [],
      "closing": null
    }"#
);
