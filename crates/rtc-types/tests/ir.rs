//! The typed IR (007 T010, FR-007, SC-004, `contracts/typed-ir.md`): every expression of the rt corpus has a type,
//! a program the official compiler accepts has no expression of the error type, names resolve to their symbols,
//! calls to their callees, and modules come in initialization order.

use rtc_swc::ast::Expr;
use rtc_types::intern::{Type, well_known};
use rtc_types::ir::{Callee, Program, SymbolKind};
use rtc_types::walk::{Visit, walk_expr, walk_module};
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
fn calls_resolve_to_their_callees() {
    let program = one(concat!(
        "function g(n: number): number {\n  return n;\n}\n",
        "function h(a: string): string;\nfunction h(a: number): number;\nfunction h(a: string | number): string | number {\n  return a;\n}\n",
        "const k = (n: number) => n;\n",
        "const s = \"ab\";\n",
        "export const out = [g(1), h(2), k(3), s.charAt(0)];\n",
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
    assert!(
        matches!(program.types.get(receiver), Type::StringLiteral(s) if s == "ab"),
        "{:?}",
        program.types.get(receiver)
    );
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
fn a_file_that_does_not_parse_has_no_module() {
    let program =
        check(&[File { name: "bad.ts", text: "let = ;" }, File { name: "ok.ts", text: "export {};\n" }]).program;
    assert!(program.module(0).is_none());
    assert_eq!(program.module(1).map(|m| m.file), Some(1));
    assert!(matches!(program.types.get(well_known::STRING), Type::String));
}
