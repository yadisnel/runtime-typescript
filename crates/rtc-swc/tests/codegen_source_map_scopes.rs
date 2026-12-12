//! The source map entries and the scopes the generator records while it prints.

use rtc_swc::ast::EsVersion;
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::text_writer::{ScopeKind, ScopeRecord};
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::comments::SingleThreadedComments;
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, LineCol, SourceMap};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// The code printed for `src`, the source map entries and the scopes, in plain or minified form.
fn print(src: &str, minify: bool) -> (String, Vec<(BytePos, LineCol)>, Vec<ScopeRecord>) {
    let cm = Lrc::new(SourceMap::default());
    let fm = cm.new_source_file(src);
    let comments = SingleThreadedComments::default();
    let input = StringInput::new(&fm.src, fm.start_pos, fm.end_pos);
    let mut parser = Parser::new_from(Lexer::new(
        Syntax::Typescript(TsSyntax::default()),
        EsVersion::latest(),
        input,
        Some(&comments),
    ));
    let module = parser.parse_module().expect("a module");
    let (mut buf, mut srcmap, mut scopes) = (Vec::new(), Vec::new(), Vec::new());
    {
        let wr = JsWriter::new_with_scopes(
            cm.clone(),
            "\n",
            &mut buf,
            Some(&mut srcmap),
            Some(&mut scopes),
        );
        let mut emitter = Emitter {
            cfg: Config::default().with_minify(minify),
            cm,
            comments: Some(&comments),
            wr,
        };
        emitter.emit_module(&module).expect("printed");
    }
    (String::from_utf8(buf).expect("UTF-8"), srcmap, scopes)
}

const SRC: &str = "// lead\nconst o = { m(a: number) { return a; }, get g() { return 1; }, set s(v) {} };\nfunction f(x) {\n  if (x) {\n    return `t${x}`;\n  }\n  return \"s\";\n}\n";

#[test]
fn a_source_map_maps_printed_positions_to_the_source() {
    for minify in [false, true] {
        let (code, srcmap, _) = print(SRC, minify);
        assert!(code.contains("function f"), "{code}");
        assert!(srcmap.len() > 10, "{minify}: {}", srcmap.len());
        assert!(
            srcmap
                .windows(2)
                .all(|w| (w[0].1.line, w[0].1.col) <= (w[1].1.line, w[1].1.col)),
            "in printed order"
        );
    }
}

#[test]
fn scopes_record_the_functions_and_their_bindings() {
    let (_, _, scopes) = print(SRC, false);
    assert!(
        scopes.iter().any(|s| s.kind == ScopeKind::Function),
        "{scopes:?}"
    );
    assert!(
        scopes.iter().all(|s| s.generated_end.is_some()),
        "every scope is closed"
    );
    assert!(
        scopes
            .iter()
            .flat_map(|s| &s.bindings)
            .any(|b| b.name == "a"),
        "{scopes:?}"
    );
    assert_eq!(ScopeKind::Block.as_str(), "block");
}

#[test]
fn a_property_with_one_synthetic_side_maps_its_other_side() {
    use rtc_swc::ast::{Expr, ModuleItem, Prop, PropOrSpread, Stmt};
    use rtc_swc::common::{DUMMY_SP, Spanned};

    let cm = Lrc::new(SourceMap::default());
    let fm = cm.new_source_file("({ a: 1, b: 2 });");
    let input = StringInput::new(&fm.src, fm.start_pos, fm.end_pos);
    let mut parser = Parser::new_from(Lexer::new(
        Syntax::Es(Default::default()),
        EsVersion::latest(),
        input,
        None,
    ));
    let mut module = parser.parse_module().expect("a module");
    let ModuleItem::Stmt(Stmt::Expr(stmt)) = &mut module.body[0] else {
        panic!("an expression statement")
    };
    let Expr::Paren(paren) = &mut *stmt.expr else {
        panic!("parentheses")
    };
    let Expr::Object(object) = &mut *paren.expr else {
        panic!("an object")
    };
    let mut kept = Vec::new();
    for (index, prop) in object.props.iter_mut().enumerate() {
        let PropOrSpread::Prop(prop) = prop else {
            panic!("a property")
        };
        let Prop::KeyValue(kv) = &mut **prop else {
            panic!("a key and a value")
        };
        let Expr::Lit(rtc_swc::ast::Lit::Num(value)) = &mut *kv.value else {
            panic!("a number")
        };
        if index == 0 {
            // A synthetic value: the end of the key is mapped before the colon.
            kept.push(kv.key.span().hi);
            value.span = DUMMY_SP;
        } else {
            // A synthetic key: the start of the value is mapped after the colon.
            kept.push(value.span.lo);
            let rtc_swc::ast::PropName::Ident(key) = &mut kv.key else {
                panic!("a name")
            };
            key.span = DUMMY_SP;
        }
    }
    let (mut buf, mut srcmap) = (Vec::new(), Vec::new());
    let mut emitter = Emitter {
        cfg: Config::default(),
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut buf, Some(&mut srcmap)),
    };
    emitter.emit_module(&module).expect("printed");
    for pos in kept {
        assert!(
            srcmap.iter().any(|(p, _)| *p == pos),
            "{pos:?} in {srcmap:?}"
        );
    }
}
