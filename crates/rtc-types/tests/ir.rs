//! The typed IR (007 T010, FR-007, SC-004, `contracts/typed-ir.md`): every expression of the rt corpus has a type,
//! a program the official compiler accepts has no expression of the error type, names resolve to their symbols,
//! calls to their callees, and modules come in initialization order.

use rtc_swc::ast::{
    ArrowFunctionBody, Callee as AstCallee, Decl, Expr, ForHead, Function, ModuleDecl, ModuleItem, OptChainBase, Pat,
    Prop, PropOrSpread, Stmt, VarDeclOrExpr,
};
use rtc_types::intern::{Type, well_known};
use rtc_types::ir::{Callee, Program, SymbolKind};
use rtc_types::{File, check};

mod support;

use support::{files, programs};

/// Every expression of a module, outer ones first.
#[derive(Default)]
struct Walk<'a> {
    exprs: Vec<&'a Expr>,
}

impl<'a> Walk<'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        match item {
            ModuleItem::Stmt(stmt) => self.stmt(stmt),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => self.decl(&export.decl),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => self.expr(&export.expr),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                if let rtc_swc::ast::DefaultDecl::Fn(f) = &export.decl {
                    self.function(&f.function);
                }
            }
            ModuleItem::ModuleDecl(_) => {}
        }
    }

    fn stmts(&mut self, stmts: &'a [Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Block(block) => self.stmts(&block.stmts),
            Stmt::Expr(expr) => self.expr(&expr.expr),
            Stmt::Decl(decl) => self.decl(decl),
            Stmt::Return(ret) => ret.arg.iter().for_each(|e| self.expr(e)),
            Stmt::Throw(throw) => self.expr(&throw.arg),
            Stmt::If(branch) => {
                self.expr(&branch.test);
                self.stmt(&branch.cons);
                branch.alt.iter().for_each(|s| self.stmt(s));
            }
            Stmt::While(_) | Stmt::DoWhile(_) | Stmt::For(_) | Stmt::ForOf(_) | Stmt::ForIn(_) => self.looping(stmt),
            Stmt::Labeled(labeled) => self.stmt(&labeled.body),
            Stmt::Switch(switch) => {
                self.expr(&switch.discriminant);
                for case in &switch.cases {
                    case.test.iter().for_each(|e| self.expr(e));
                    self.stmts(&case.cons);
                }
            }
            Stmt::Try(attempt) => {
                self.stmts(&attempt.block.stmts);
                if let Some(handler) = &attempt.handler {
                    self.stmts(&handler.body.stmts);
                }
                if let Some(finalizer) = &attempt.finalizer {
                    self.stmts(&finalizer.stmts);
                }
            }
            _ => {}
        }
    }

    fn looping(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::While(looping) => {
                self.expr(&looping.test);
                self.stmt(&looping.body);
            }
            Stmt::DoWhile(looping) => {
                self.stmt(&looping.body);
                self.expr(&looping.test);
            }
            Stmt::For(looping) => {
                match &looping.init {
                    Some(VarDeclOrExpr::VarDecl(var)) => self.decl_var(var),
                    Some(VarDeclOrExpr::Expr(e)) => self.expr(e),
                    None => {}
                }
                looping.test.iter().chain(&looping.update).for_each(|e| self.expr(e));
                self.stmt(&looping.body);
            }
            Stmt::ForOf(looping) => {
                self.head(&looping.left);
                self.expr(&looping.right);
                self.stmt(&looping.body);
            }
            Stmt::ForIn(looping) => {
                self.head(&looping.left);
                self.expr(&looping.right);
                self.stmt(&looping.body);
            }
            _ => {}
        }
    }

    fn head(&mut self, head: &'a ForHead) {
        if let ForHead::VarDecl(var) = head {
            self.decl_var(var);
        }
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Var(var) => self.decl_var(var),
            Decl::Fn(f) => self.function(&f.function),
            _ => {}
        }
    }

    fn decl_var(&mut self, var: &'a rtc_swc::ast::VarDecl) {
        for declarator in &var.decls {
            self.pat(&declarator.name);
            declarator.init.iter().for_each(|e| self.expr(e));
        }
    }

    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Assign(assign) => {
                self.pat(&assign.left);
                self.expr(&assign.right);
            }
            Pat::Array(array) => array.elems.iter().flatten().for_each(|p| self.pat(p)),
            Pat::Object(object) => {
                for prop in &object.props {
                    match prop {
                        rtc_swc::ast::ObjectPatProp::KeyValue(kv) => self.pat(&kv.value),
                        rtc_swc::ast::ObjectPatProp::Assign(assign) => assign.value.iter().for_each(|e| self.expr(e)),
                        rtc_swc::ast::ObjectPatProp::Rest(rest) => self.pat(&rest.arg),
                    }
                }
            }
            Pat::Rest(rest) => self.pat(&rest.arg),
            _ => {}
        }
    }

    fn function(&mut self, function: &'a Function) {
        function.params.iter().for_each(|p| self.pat(&p.pat));
        if let Some(body) = &function.body {
            self.stmts(&body.stmts);
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        self.exprs.push(expr);
        match expr {
            Expr::Paren(e) => self.expr(&e.expr),
            Expr::Tpl(t) => t.exprs.iter().for_each(|e| self.expr(e)),
            Expr::Array(a) => a.elems.iter().flatten().for_each(|e| self.expr(&e.expr)),
            Expr::Object(o) => self.object(o),
            Expr::Member(m) => self.member(m),
            Expr::Call(c) => {
                if let AstCallee::Expr(callee) = &c.callee {
                    self.expr(callee);
                }
                c.args.iter().for_each(|a| self.expr(&a.expr));
            }
            Expr::New(n) => {
                self.expr(&n.callee);
                n.args.iter().flatten().for_each(|a| self.expr(&a.expr));
            }
            Expr::Bin(b) => {
                self.expr(&b.left);
                self.expr(&b.right);
            }
            Expr::Unary(u) => self.expr(&u.arg),
            Expr::Update(u) => self.expr(&u.arg),
            Expr::Assign(a) => self.expr(&a.right),
            Expr::Cond(c) => [&c.test, &c.cons, &c.alt].into_iter().for_each(|e| self.expr(e)),
            Expr::Arrow(a) => {
                a.params.iter().for_each(|p| self.pat(p));
                match a.body.as_ref() {
                    ArrowFunctionBody::FunctionBody(block) => self.stmts(&block.stmts),
                    ArrowFunctionBody::Expr(e) => self.expr(e),
                }
            }
            Expr::Fn(f) => self.function(&f.function),
            Expr::Seq(s) => s.exprs.iter().for_each(|e| self.expr(e)),
            Expr::TsAs(e) => self.expr(&e.expr),
            Expr::TsNonNull(e) => self.expr(&e.expr),
            Expr::TsSatisfies(e) => self.expr(&e.expr),
            Expr::TsConstAssertion(e) => self.expr(&e.expr),
            Expr::OptChain(chain) => self.chain(chain),
            _ => {}
        }
    }

    fn object(&mut self, o: &'a rtc_swc::ast::ObjectLit) {
        for prop in &o.props {
            match prop {
                PropOrSpread::Spread(s) => self.expr(&s.expr),
                PropOrSpread::Prop(p) => match p.as_ref() {
                    Prop::KeyValue(kv) => self.expr(&kv.value),
                    Prop::Method(m) => self.function(&m.function),
                    _ => {}
                },
            }
        }
    }

    fn chain(&mut self, chain: &'a rtc_swc::ast::OptChainExpr) {
        match chain.base.as_ref() {
            OptChainBase::Member(m) => self.member(m),
            OptChainBase::Call(c) => {
                self.expr(&c.callee);
                c.args.iter().for_each(|a| self.expr(&a.expr));
            }
        }
    }

    fn member(&mut self, member: &'a rtc_swc::ast::MemberExpr) {
        self.expr(&member.obj);
        if let rtc_swc::ast::MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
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
            module.ast.body.iter().for_each(|item| walk.item(item));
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
            module.ast.body.iter().for_each(|item| walk.item(item));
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
    module.ast.body.iter().for_each(|item| walk.item(item));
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
        module.ast.body.iter().for_each(|item| walk.item(item));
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
