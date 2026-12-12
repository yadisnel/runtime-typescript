//! A return or throw argument that starts with a comment is printed in parentheses, so a line comment cannot end the
//! statement (ASI). The parser gives a node and its first part the same start, so these tests build the case the
//! printer also checks: an argument whose own span is synthetic (`DUMMY_SP`) and whose first part, at its real place,
//! carries the comment.

use rtc_swc::ast::{
    AssignTarget, AssignTargetPat, Callee, ClassMember, Decl, EsVersion, Expr, Module, ModuleItem,
    OptChainBase, SimpleAssignTarget, Stmt,
};
use rtc_swc::atoms::Atom;
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::comments::{Comment, CommentKind, Comments, SingleThreadedComments};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, DUMMY_SP, SourceMap, Spanned};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// Parses `stmt` as the body of a method of a class with a parent, and gives the module with the comment store.
fn parse(stmt: &str) -> (Lrc<SourceMap>, Module, SingleThreadedComments) {
    let cm = Lrc::new(SourceMap::default());
    let fm = cm.new_source_file(format!(
        "class B {{}} class C extends B {{ m() {{ {stmt} }} }}"
    ));
    let comments = SingleThreadedComments::default();
    let input = StringInput::new(&fm.src, fm.start_pos, fm.end_pos);
    let syntax = Syntax::Typescript(TsSyntax::default());
    let mut parser = Parser::new_from(Lexer::new(
        syntax,
        EsVersion::latest(),
        input,
        Some(&comments),
    ));
    let module = parser.parse_module().expect("a module");
    (cm, module, comments)
}

/// The argument of the return or throw statement in the method.
fn argument(module: &mut Module) -> &mut Box<Expr> {
    let ModuleItem::Stmt(Stmt::Decl(Decl::Class(class))) = &mut module.body[1] else {
        panic!("the class")
    };
    let ClassMember::Method(method) = &mut class.class.body[0] else {
        panic!("the method")
    };
    let body = method.function.body.as_mut().expect("a body");
    match &mut body.stmts[0] {
        Stmt::Return(ret) => ret.arg.as_mut().expect("an argument"),
        Stmt::Throw(throw) => &mut throw.arg,
        _ => panic!("a return or a throw"),
    }
}

/// The printed module.
fn emit(cm: Lrc<SourceMap>, module: &Module, comments: &SingleThreadedComments) -> String {
    let mut buf = Vec::new();
    {
        let wr = JsWriter::new(cm.clone(), "\n", &mut buf, None);
        let mut emitter = Emitter {
            cfg: Config::default(),
            cm,
            comments: Some(comments),
            wr,
        };
        emitter.emit_module(module).expect("printed");
    }
    String::from_utf8(buf).expect("UTF-8")
}

/// Prints `stmt` after `patch` makes the argument's span synthetic and gives the place of its first part, where a line
/// comment goes.
fn print(stmt: &str, patch: impl FnOnce(&mut Expr) -> BytePos) -> String {
    let (cm, mut module, comments) = parse(stmt);
    let at = patch(argument(&mut module));
    comments.add_leading(
        at,
        Comment {
            kind: CommentKind::Line,
            span: DUMMY_SP,
            text: Atom::from(" c"),
        },
    );
    emit(cm, &module, &comments)
}

/// Asserts the argument went into parentheses with the comment inside.
fn wrapped(code: &str) {
    assert!(
        code.contains("return(// c") || code.contains("throw(// c"),
        "{code}"
    );
}

#[test]
fn a_call_member_binary_conditional_or_sequence_starting_with_a_comment_is_wrapped() {
    wrapped(&print("return f(1);", |e| {
        let Expr::Call(call) = e else { panic!("{e:?}") };
        call.span = DUMMY_SP;
        let Callee::Expr(callee) = &call.callee else {
            panic!("a callee")
        };
        callee.span_lo()
    }));
    wrapped(&print("return o.p;", |e| {
        let Expr::Member(member) = e else {
            panic!("{e:?}")
        };
        member.span = DUMMY_SP;
        member.obj.span_lo()
    }));
    wrapped(&print("return a + b;", |e| {
        let Expr::Bin(bin) = e else { panic!("{e:?}") };
        bin.span = DUMMY_SP;
        bin.left.span_lo()
    }));
    wrapped(&print("throw a ? b : c;", |e| {
        let Expr::Cond(cond) = e else { panic!("{e:?}") };
        cond.span = DUMMY_SP;
        cond.test.span_lo()
    }));
    wrapped(&print("return (a, b);", |e| {
        let Expr::Paren(paren) = e else {
            panic!("{e:?}")
        };
        let Expr::Seq(seq) = &mut *paren.expr else {
            panic!("a sequence")
        };
        seq.span = DUMMY_SP;
        let lo = seq.exprs[0].span_lo();
        let seq = seq.clone();
        *e = Expr::Seq(seq);
        lo
    }));
}

#[test]
fn super_and_import_calls_and_optional_chains_starting_with_a_comment_are_wrapped() {
    wrapped(&print("return super.m();", |e| {
        let Expr::Call(call) = e else { panic!("{e:?}") };
        call.span = DUMMY_SP;
        let Callee::Expr(callee) = &mut call.callee else {
            panic!("a callee")
        };
        let Expr::SuperProp(prop) = &mut **callee else {
            panic!("super.m")
        };
        prop.span.lo
    }));
    // The printer keeps no comment at the place of `import`, and still wraps the call.
    let code = print("return import(\"x\");", |e| {
        let Expr::Call(call) = e else { panic!("{e:?}") };
        call.span = DUMMY_SP;
        let Callee::Import(import) = &call.callee else {
            panic!("import")
        };
        import.span.lo
    });
    assert!(code.contains("return(import(\"x\"))"), "{code}");
    wrapped(&print("return o?.p;", |e| {
        let Expr::OptChain(chain) = e else {
            panic!("{e:?}")
        };
        chain.span = DUMMY_SP;
        let OptChainBase::Member(member) = &mut *chain.base else {
            panic!("a member")
        };
        member.span = DUMMY_SP;
        member.obj.span_lo()
    }));
    wrapped(&print("return f?.();", |e| {
        let Expr::OptChain(chain) = e else {
            panic!("{e:?}")
        };
        chain.span = DUMMY_SP;
        let OptChainBase::Call(call) = &mut *chain.base else {
            panic!("a call")
        };
        call.span = DUMMY_SP;
        call.callee.span_lo()
    }));
}

#[test]
fn assignments_whose_target_starts_with_a_comment_are_wrapped() {
    for stmt in ["return a = 1;", "return o.p = 1;", "return super.x = 1;"] {
        wrapped(&print(stmt, |e| {
            let Expr::Assign(assign) = e else {
                panic!("{e:?}")
            };
            assign.span = DUMMY_SP;
            match &mut assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(i)) => i.span().lo,
                AssignTarget::Simple(SimpleAssignTarget::Member(m)) => {
                    m.span = DUMMY_SP;
                    m.obj.span_lo()
                }
                AssignTarget::Simple(SimpleAssignTarget::SuperProp(s)) => s.span.lo,
                other => panic!("{stmt}: {other:?}"),
            }
        }));
    }
    for stmt in ["return [a] = b;", "return ({ a } = b);"] {
        wrapped(&print(stmt, |e| {
            if let Expr::Paren(paren) = e {
                let inner = (*paren.expr).clone();
                *e = inner;
            }
            let Expr::Assign(assign) = e else {
                panic!("{e:?}")
            };
            assign.span = DUMMY_SP;
            match &assign.left {
                AssignTarget::Pat(AssignTargetPat::Array(a)) => a.span.lo,
                AssignTarget::Pat(AssignTargetPat::Object(o)) => o.span.lo,
                other => panic!("{other:?}"),
            }
        }));
    }
}

#[test]
fn an_argument_without_a_leading_comment_is_printed_bare() {
    let (cm, module, comments) = parse("return a + b;");
    let code = emit(cm, &module, &comments);
    assert!(code.contains("return a + b;"), "{code}");
}

#[test]
fn an_assignment_after_any_comment_is_wrapped() {
    // A block comment on one line wraps an assignment too, where other forms need a line comment.
    let (cm, mut module, comments) = parse("return a = 1;");
    let at = argument(&mut module).span_lo();
    comments.add_leading(
        at,
        Comment {
            kind: CommentKind::Block,
            span: DUMMY_SP,
            text: Atom::from(" c "),
        },
    );
    let code = emit(cm, &module, &comments);
    assert!(code.contains("return(/* c */ a = 1)"), "{code}");
}
