//! The typed IR (007 T010, FR-007, SC-004, `contracts/typed-ir.md`): every expression of the rt corpus has a type,
//! a program the official compiler accepts has no expression of the error type, names resolve to their symbols,
//! calls to their callees, and modules come in initialization order.

use rtc_swc::ast::{Expr, ObjectPat, Pat};
use rtc_types::intern::{Type, well_known};
use rtc_types::ir::{Callee, Program, SymbolKind};
use rtc_types::walk::{Visit, walk_expr, walk_module, walk_pat};
use rtc_types::{File, check};

mod support;

use support::{files, programs};

/// Every expression of a module, outer ones first.
#[derive(Default)]
struct Walk<'a> {
    exprs: Vec<&'a Expr>,
}

impl<'a> Visit<'a> for Walk<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        self.exprs.push(expr);
        walk_expr(self, expr);
    }
}

/// The program of a corpus file, checked, with its official error count.
fn corpus() -> Vec<(String, Program, bool)> {
    programs("m0")
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a program");
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            let parts = files(&name, &text);
            let inputs: Vec<File<'_>> = parts.iter().map(|(n, t)| File { name: n, text: t }).collect();
            let checked = check(&inputs);
            let accepted = std::fs::read_to_string(path.with_extension("expected")).expect("expected").is_empty();
            (name, checked.program, accepted)
        })
        .collect()
}

#[test]
fn every_expression_of_the_corpus_has_a_type() {
    let mut missing = Vec::new();
    for (name, program, _) in corpus() {
        let mut walked = 0;
        for module in &program.modules {
            let mut walk = Walk::default();
            walk_module(&mut walk, &module.ast);
            walked += walk.exprs.len();
            for expr in walk.exprs {
                if program.type_of(module.file, expr).is_none() {
                    missing.push(format!("{name} {}: {expr:?}", module.name));
                }
            }
        }
        assert!(walked > 0, "{name}");
    }
    let shown: Vec<String> = missing.iter().take(5).map(|m| m.chars().take(200).collect()).collect();
    assert!(missing.is_empty(), "{} without a type:\n{}", missing.len(), shown.join("\n"));
}

#[test]
fn an_accepted_program_has_no_expression_of_the_error_type() {
    let mut accepted_programs = 0;
    for (name, program, accepted) in corpus() {
        if !accepted {
            continue;
        }
        accepted_programs += 1;
        for module in &program.modules {
            let mut walk = Walk::default();
            walk_module(&mut walk, &module.ast);
            for expr in walk.exprs {
                let ty = program.type_of(module.file, expr).expect("a type");
                assert_ne!(ty, well_known::ERROR, "{name}: {expr:?}");
            }
        }
    }
    assert!(accepted_programs > 0);
}

fn one(text: &str) -> Program {
    check(&[File { name: "main.ts", text }]).program
}

/// The first expression of the module's walk that `pick` accepts.
fn find(program: &Program, file: usize, pick: impl Fn(&Expr) -> bool) -> &Expr {
    let module = program.module(file).expect("the module");
    let mut walk = Walk::default();
    walk_module(&mut walk, &module.ast);
    walk.exprs.into_iter().find(|e| pick(e)).expect("the expression")
}

#[test]
fn a_type_is_the_one_after_narrowing_at_that_use() {
    let program = one(
        "function f(x: string | undefined): number {\n  if (x !== undefined) {\n    return x.length;\n  }\n  return 0;\n}\nexport { f };\n",
    );
    let read = find(&program, 0, |e| matches!(e, Expr::Member(_)));
    let Expr::Member(member) = read else { unreachable!() };
    assert_eq!(program.type_of(0, &member.obj), Some(well_known::STRING));
    assert_eq!(program.type_of(0, read), Some(well_known::NUMBER));
}

#[test]
fn names_resolve_to_their_symbols_with_their_kinds() {
    let program = check(&[
        File { name: "a.ts", text: "export const base = 1;\n" },
        File {
            name: "main.ts",
            text: "import { base } from \"./a\";\nconst top = base;\nfunction f(p: number): number {\n  const inner = p + top;\n  return inner;\n}\nexport { f };\n",
        },
    ])
    .program;
    let kinds: Vec<(String, SymbolKind)> =
        program.symbols.iter().filter(|s| s.file == 1).map(|s| (s.name.clone(), s.kind)).collect();
    for (name, kind) in [
        ("base", SymbolKind::Import),
        ("top", SymbolKind::ModuleBinding),
        ("f", SymbolKind::ModuleBinding),
        ("p", SymbolKind::Parameter),
        ("inner", SymbolKind::Local),
    ] {
        assert!(kinds.contains(&(name.to_owned(), kind)), "{name}: {kinds:?}");
    }
    let Expr::Ident(read) = find(&program, 1, |e| matches!(e, Expr::Ident(i) if &*i.sym == "base")) else {
        unreachable!()
    };
    let symbol = program.symbol_of(1, read).expect("a symbol");
    let target = program.symbols[symbol].target.expect("an import target");
    assert_eq!(program.symbols[target].name, "base");
    assert_eq!(program.symbols[target].file, 0);
    assert_eq!(program.symbols[symbol].ty, program.symbols[target].ty);
}

#[test]
fn a_global_of_the_library_is_the_base_of_the_class_that_extends_it() {
    let program = one(concat!(
        "class Cache<K, V> extends Map<K, V> {}\nclass Names extends Cache<string, string> {}\n",
        "export const names = new Names([[\"a\", \"b\"]]);\n",
    ));
    let class = |name: &str| program.classes.iter().find(|c| c.name == name).expect("the class");
    let base = |name: &str| class(name).base.map(|base| &program.classes[base]).expect("its base");
    assert_eq!(base("Cache").name, "Map");
    assert_eq!(base("Cache").library.as_deref(), Some("Map"));
    assert_eq!(base("Names").name, "Cache");
    assert_eq!(base("Names").library, None);
}

#[test]
fn calls_resolve_to_their_callees() {
    let program = one(concat!(
        "function g(n: number): number {\n  return n;\n}\n",
        "function h(a: string): string;\nfunction h(a: number): number;\nfunction h(a: string | number): string | number {\n  return a;\n}\n",
        "const k = (n: number) => n;\nconst date = new Date(0);\n",
        "export const out = [g(1), h(2), k(3), date.getTime()];\n",
    ));
    let calls: Vec<Option<Callee>> = {
        let module = program.module(0).expect("the module");
        let mut walk = Walk::default();
        walk_module(&mut walk, &module.ast);
        walk.exprs
            .into_iter()
            .filter_map(|e| match e {
                Expr::Call(call) => Some(program.callee_of(0, call)),
                _ => None,
            })
            .collect()
    };
    let g = program.symbols.iter().position(|s| s.name == "g").expect("g");
    assert_eq!(calls[0], Some(Callee::Function(g)));
    assert_eq!(calls[1], Some(Callee::Overload(1)));
    assert_eq!(calls[2], Some(Callee::Closure));
    let Some(Callee::Method { receiver }) = calls[3] else { panic!("a method: {:?}", calls[3]) };
    assert_eq!(program.types.display(receiver), "Date");
}

#[test]
fn modules_come_after_what_they_import_and_entries_are_what_nothing_imports() {
    let program = check(&[
        File { name: "main.ts", text: "import { b } from \"./b\";\nexport const m = b;\n" },
        File { name: "b.ts", text: "export { c as b } from \"./c\";\n" },
        File { name: "c.ts", text: "export const c = 1;\n" },
        File { name: "tool.ts", text: "export const t = 2;\n" },
    ])
    .program;
    let order: Vec<&str> = program.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(order, ["c.ts", "b.ts", "main.ts", "tool.ts"]);
    assert_eq!(program.entries, [0, 3]);
    let cycle = check(&[
        File { name: "x.ts", text: "import { y } from \"./y\";\nexport const x = 1;\nexport { y };\n" },
        File { name: "y.ts", text: "import { x } from \"./x\";\nexport const y = 2;\nexport { x };\n" },
    ])
    .program;
    assert_eq!(cycle.entries, [0]);
    let order: Vec<&str> = cycle.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(order, ["y.ts", "x.ts"]);
    assert!(cycle.instantiations.is_empty());
}

#[test]
fn the_class_of_patterns_is_read_only_where_a_pattern_may_be() {
    let has_library = |text: &str| !check(&[File { name: "main.ts", text }]).program.instantiations.is_empty();
    for text in [
        "export const n = 6 / 2;\n",
        "const o = { n: 6 };\nexport const n = o[\"n\"] / 2;\n",
        "export const path = \"a/b\" + '/c' + \"./d\" + `/e`;\n",
        "// one / two\nexport const url = \"https://rt.dev\"; /* three */\n",
    ] {
        assert!(!has_library(text), "{text}");
    }
    for text in [
        "export const p = /a/;\n",
        "export function f() { return /a/; }\n",
        "export const list = [\n  // the first\n  /a/,\n];\n",
        "let n = 1;\nif (n > 0) /a/g;\n",
    ] {
        assert!(has_library(text), "{text}");
    }
}

#[test]
fn a_file_that_does_not_parse_has_no_module() {
    let program =
        check(&[File { name: "bad.ts", text: "let = ;" }, File { name: "ok.ts", text: "export {};\n" }]).program;
    assert!(program.module(0).is_none());
    assert_eq!(program.module(1).map(|m| m.file), Some(1));
    assert!(matches!(program.types.get(well_known::STRING), Type::String));
}

#[test]
fn a_logical_operator_keeps_what_its_left_side_can_give() {
    let program = one(concat!(
        "function f(b: boolean, n: number, s: string, u: string | undefined, z: string | null): void {\n",
        "  const list = [b && u, n && u, s && u, b || u, z || n, z ?? n];\n  let t = z;\n  let r = z;\n",
        "  t ??= s;\n  const read: string = t;\n  r &&= s;\n  list.length + read.length;\n}\nexport { f };\n",
    ));
    let types: Vec<String> = {
        let module = program.module(0).expect("the module");
        let mut walk = Walk::default();
        walk_module(&mut walk, &module.ast);
        let shown = walk.exprs.into_iter().filter(|e| match e {
            Expr::Assign(_) => true,
            Expr::Bin(bin) => ["&&", "||", "??"].contains(&bin.op.as_str()),
            _ => false,
        });
        shown.map(|e| program.types.display(program.type_of(0, e).expect("a type"))).collect()
    };
    let members = |text: &str| {
        let mut members: Vec<String> = text.split(" | ").map(str::to_owned).collect();
        members.sort();
        members
    };
    // What the official compiler gives for each one.
    let expected = [
        "false | string | undefined",
        "0 | string | undefined",
        "string | undefined",
        "true | string | undefined",
        "string | number",
        "string | number",
        "string",
        "string | null",
    ];
    assert_eq!(types.iter().map(|t| members(t)).collect::<Vec<_>>(), expected.map(members));
}

#[test]
fn undefined_reaches_optional_parameters_and_the_text_of_a_string() {
    let errors = |text: &str| -> Vec<String> {
        let checked = check(&[File { name: "main.ts", text }]);
        checked.diagnostics.into_iter().map(|d| d.message).collect()
    };
    let start = "function f(a = \"x\", b?: string): string {\n  return a + b;\n}\nexport function g(u: number | undefined, t: string | undefined): string {\n";
    assert_eq!(errors(&format!("{start}  return f(undefined, t) + f(t) + u + null;\n}}\n")), Vec::<String>::new());
    assert_eq!(
        errors(&format!("{start}  return f(5);\n}}\n")),
        ["Argument of type 'number' is not assignable to parameter of type 'string'."]
    );
    assert_eq!(
        errors(&format!("{start}  return f(\"a\", u);\n}}\n")),
        ["Argument of type 'number | undefined' is not assignable to parameter of type 'string | undefined'."]
    );
    assert_eq!(errors(&format!("{start}  return \"\" + (1 + u);\n}}\n")), ["'u' is possibly 'undefined'."]);
}

/// The object patterns of a module.
#[derive(Default)]
struct Patterns<'a>(Vec<&'a ObjectPat>);

impl<'a> Visit<'a> for Patterns<'a> {
    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Object(object) = pat {
            self.0.push(object);
        }
        walk_pat(self, pat);
    }
}

#[test]
fn an_object_literal_and_an_object_pattern_have_the_type_that_declares_their_keys() {
    let program = one(concat!(
        "interface Inner {\n  n: number;\n}\ninterface Shape {\n  size: number;\n  inner: Inner;\n}\n",
        "function id<T>(value: T): T {\n  return value;\n}\n",
        "export const shape: Shape = { size: 1, inner: { n: 2 } };\n",
        "export const free = { size: 1 };\n",
        "export const same = id<Shape>({ size: 3, inner: { n: 4 } });\n",
        "const { size, inner: { n } } = shape;\nexport const total = size + n;\n",
        "export const area = ({ size }: Shape): number => size;\n",
    ));
    let module = program.module(0).expect("the module");
    let shown = |span| program.context_of(0, span).map(|ty| program.types.display(ty));
    let mut walk = Walk::default();
    walk_module(&mut walk, &module.ast);
    let literals =
        walk.exprs.iter().filter_map(|expr| if let Expr::Object(object) = expr { Some(object.span) } else { None });
    let literals: Vec<Option<String>> = literals.map(shown).collect();
    let (outer, inner) = (Some("Shape".to_owned()), Some("Inner".to_owned()));
    assert_eq!(literals, [outer.clone(), inner.clone(), None, outer.clone(), inner.clone()]);
    let mut patterns = Patterns::default();
    walk_module(&mut patterns, &module.ast);
    let patterns: Vec<Option<String>> = patterns.0.iter().map(|object| shown(object.span)).collect();
    assert_eq!(patterns, [outer.clone(), inner, outer]);
}
