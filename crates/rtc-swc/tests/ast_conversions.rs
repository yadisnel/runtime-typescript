//! The conversions, defaults and spans of the syntax tree's enums that rt's printing of built trees (043) uses and that
//! the parser reaches rarely: each conversion gives its variant, each default is the invalid or empty node, and each
//! enum's span is its variant's.

use rtc_swc::ast::{
    ArrowFunctionBody, AssignTarget, AssignTargetPat, BindingIdent, BlockStmt, Callee, ClassMember,
    EmptyStmt, ExportDefaultSpecifier, ExportSpecifier, Expr, ExprOrSpread, ForHead, Ident,
    IdentName, Import, ImportPhase, Invalid, JSXAttrName, JSXAttrValue, JSXClosingElement,
    JSXClosingFragment, JSXElementName, JSXEmptyExpr, JSXExpr, JSXMemberExpr, JSXNamespacedName,
    JSXObject, JSXOpeningFragment, Key, Lit, MemberExpr, MemberProp, ModuleExportName, Null,
    Number, OptCall, OptChainBase, ParenExpr, Pat, PropName, SimpleAssignTarget, Stmt, Str, Super,
    SuperProp, SuperPropExpr, VarDeclOrExpr,
};
use rtc_swc::atoms::Atom;
use rtc_swc::common::util::take::Take;
use rtc_swc::common::{BytePos, DUMMY_SP, Span, Spanned, SyntaxContext};

/// A span that is not the dummy one, to see that an enum gives its variant's span.
fn at() -> Span {
    Span {
        lo: BytePos(3),
        hi: BytePos(7),
    }
}

fn ident() -> Ident {
    Ident {
        span: at(),
        ctxt: SyntaxContext::default(),
        sym: Atom::default(),
        optional: false,
    }
}

fn name() -> IdentName {
    IdentName {
        span: at(),
        sym: Atom::default(),
    }
}

fn null() -> Box<Expr> {
    Box::new(Expr::Lit(Lit::Null(Null { span: at() })))
}

fn string() -> Str {
    Str {
        span: at(),
        value: "s".into(),
        raw: None,
    }
}

fn namespaced() -> JSXNamespacedName {
    JSXNamespacedName {
        span: at(),
        ns: name(),
        name: name(),
    }
}

fn jsx_member() -> JSXMemberExpr {
    JSXMemberExpr {
        span: at(),
        obj: JSXObject::from(ident()),
        prop: name(),
    }
}

#[test]
fn defaults_are_the_invalid_or_empty_node() {
    assert!(matches!(Stmt::default(), Stmt::Empty(_)));
    assert!(matches!(Pat::default(), Pat::Invalid(_)));
    assert!(matches!(Pat::dummy(), Pat::Invalid(_)));
    assert!(matches!(ForHead::default(), ForHead::Pat(_)));
    assert!(matches!(ForHead::dummy(), ForHead::Pat(_)));
    assert!(matches!(
        AssignTargetPat::default(),
        AssignTargetPat::Invalid(_)
    ));
    assert!(matches!(
        AssignTargetPat::dummy(),
        AssignTargetPat::Invalid(_)
    ));
    assert!(matches!(
        SimpleAssignTarget::dummy(),
        SimpleAssignTarget::Invalid(_)
    ));
    assert!(matches!(
        AssignTarget::default(),
        AssignTarget::Simple(SimpleAssignTarget::Invalid(_))
    ));
    assert!(matches!(MemberProp::default(), MemberProp::Ident(_)));
    assert!(matches!(SuperProp::default(), SuperProp::Ident(_)));
    assert!(matches!(Key::default(), Key::Public(_)));
    assert!(matches!(OptChainBase::default(), OptChainBase::Member(_)));
    assert!(matches!(
        ArrowFunctionBody::default(),
        ArrowFunctionBody::FunctionBody(_)
    ));
    assert_eq!(Invalid::dummy().span, DUMMY_SP);
}

#[test]
fn conversions_give_their_variant_and_enums_their_variant_span() {
    assert!(matches!(Expr::from(jsx_member()), Expr::JSXMember(_)));
    assert!(matches!(
        Expr::from(namespaced()),
        Expr::JSXNamespacedName(_)
    ));
    assert!(matches!(
        Expr::from(JSXEmptyExpr { span: at() }),
        Expr::JSXEmpty(_)
    ));
    assert!(matches!(
        ClassMember::from(EmptyStmt { span: at() }),
        ClassMember::Empty(_)
    ));
    assert!(matches!(Key::from(PropName::Ident(name())), Key::Public(_)));
    assert!(matches!(MemberProp::from(name()), MemberProp::Ident(_)));
    let computed = rtc_swc::ast::ComputedPropName {
        span: at(),
        expr: null(),
    };
    assert!(matches!(
        MemberProp::from(computed.clone()),
        MemberProp::Computed(_)
    ));
    assert!(matches!(SuperProp::from(name()), SuperProp::Ident(_)));
    assert!(matches!(SuperProp::from(computed), SuperProp::Computed(_)));

    let import = Import {
        span: at(),
        phase: ImportPhase::default(),
    };
    assert_eq!(import.span(), at());
    let callee = Callee::from(import);
    assert_eq!(callee.span(), at());
    assert!(matches!(Callee::from(null()), Callee::Expr(_)));

    let spread = ExprOrSpread::from(null());
    assert!(spread.spread.is_none());
    assert_eq!((spread.span_lo(), spread.span_hi()), (at().lo, at().hi));

    let body = ArrowFunctionBody::from(null());
    assert_eq!(body.span(), at());

    let binding = BindingIdent {
        id: ident(),
        type_ann: None,
    };
    let simple = SimpleAssignTarget::from(binding);
    assert_eq!(simple.span(), at());
    let member = MemberExpr {
        span: at(),
        obj: null(),
        prop: MemberProp::from(name()),
    };
    assert!(matches!(
        SimpleAssignTarget::from(member.clone()),
        SimpleAssignTarget::Member(_)
    ));
    let sup = SuperPropExpr {
        span: at(),
        obj: Super { span: at() },
        prop: SuperProp::from(name()),
    };
    assert!(matches!(
        SimpleAssignTarget::from(sup),
        SimpleAssignTarget::SuperProp(_)
    ));
    assert!(matches!(
        SimpleAssignTarget::from(ParenExpr {
            span: at(),
            expr: null()
        }),
        SimpleAssignTarget::Paren(_)
    ));
    assert!(matches!(
        SimpleAssignTarget::from(Invalid { span: at() }),
        SimpleAssignTarget::Invalid(_)
    ));
    let target = AssignTarget::Simple(simple);
    assert_eq!(target.span(), at());
    let pat = AssignTargetPat::from(Invalid { span: at() });
    assert_eq!(pat.span(), at());

    let base = OptChainBase::from(member);
    assert_eq!(base.span(), at());
    let call = OptCall {
        span: at(),
        ctxt: SyntaxContext::default(),
        callee: null(),
        args: vec![],
        type_args: None,
    };
    assert_eq!(call.span(), at());
    // Out of its chain, a link is a plain call or member.
    assert!(matches!(
        Expr::from(OptChainBase::from(call.clone())),
        Expr::Call(_)
    ));
    let member = MemberExpr {
        span: at(),
        obj: null(),
        prop: MemberProp::from(name()),
    };
    assert!(matches!(
        Expr::from(OptChainBase::from(member)),
        Expr::Member(_)
    ));
    let as_call = rtc_swc::ast::CallExpr::from(call);
    assert!(matches!(as_call.callee, Callee::Expr(_)));
}

#[test]
fn jsx_conversions_give_their_variant_and_enums_their_variant_span() {
    let object = JSXObject::from(Box::new(jsx_member()));
    assert_eq!(object.span(), at());
    assert_eq!(JSXObject::from(ident()).span(), at());
    assert_eq!(namespaced().span(), at());
    assert_eq!(JSXEmptyExpr { span: at() }.span(), at());
    let expr = JSXExpr::from(JSXEmptyExpr { span: at() });
    assert_eq!(expr.span(), at());
    assert!(matches!(JSXExpr::from(null()), JSXExpr::Expr(_)));
    assert!(matches!(
        JSXElementName::from(ident()),
        JSXElementName::Ident(_)
    ));
    assert!(matches!(
        JSXElementName::from(jsx_member()),
        JSXElementName::JSXMemberExpr(_)
    ));
    let element_name = JSXElementName::from(namespaced());
    let closing = JSXClosingElement {
        span: at(),
        name: element_name,
    };
    assert_eq!(closing.span(), at());
    let attr = JSXAttrName::from(name());
    assert_eq!(attr.span(), at());
    assert!(matches!(
        JSXAttrName::from(namespaced()),
        JSXAttrName::JSXNamespacedName(_)
    ));
    let value = JSXAttrValue::from(string());
    assert_eq!(value.span(), at());
    assert_eq!(JSXOpeningFragment { span: at() }.span(), at());
    assert_eq!(JSXClosingFragment { span: at() }.span(), at());
}

#[test]
fn statement_and_module_conversions_give_their_variant() {
    let block = BlockStmt {
        span: at(),
        ctxt: SyntaxContext::default(),
        stmts: vec![],
    };
    assert!(matches!(Stmt::from(block), Stmt::Block(_)));
    let head = ForHead::from(Box::new(Pat::default()));
    assert_eq!(head.span(), DUMMY_SP);
    let init = VarDeclOrExpr::from(null());
    assert_eq!(init.span(), at());
    let specifier = ExportDefaultSpecifier { exported: ident() };
    assert_eq!(specifier.span(), at());
    assert!(matches!(
        ExportSpecifier::from(specifier),
        ExportSpecifier::Default(_)
    ));
    let module_name = ModuleExportName::from(ident());
    assert_eq!(module_name.span(), at());
    assert!(matches!(
        ModuleExportName::from(string()),
        ModuleExportName::Str(_)
    ));
}

#[test]
fn numbers_compare_by_span_value_and_text() {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    let number = |span: Span, value: f64| Number {
        span,
        value,
        raw: None,
    };
    let hash = |n: &Number| BuildHasherDefault::<DefaultHasher>::default().hash_one(n);
    // NaN equals NaN, whatever its payload, as the hash agrees.
    let (nan, other_nan) = (
        number(at(), f64::NAN),
        number(at(), f64::from_bits(f64::NAN.to_bits() | 1)),
    );
    assert_eq!(nan, other_nan);
    assert_eq!(hash(&nan), hash(&other_nan));
    // The sign of zero is observable.
    assert_ne!(number(at(), 0.0), number(at(), -0.0));
    assert_ne!(number(at(), 1.0), number(DUMMY_SP, 1.0));
    assert_ne!(
        number(at(), 1.0),
        Number {
            raw: Some("1".into()),
            ..number(at(), 1.0)
        }
    );
}

#[test]
fn a_span_from_two_positions_puts_them_in_order() {
    assert_eq!(Span::from((BytePos(7), BytePos(3))), at());
    assert_eq!(Span::from((BytePos(3), BytePos(7))), at());
}
