//! The walk that changes expressions meets every one, wherever it is.

use rtc_swc::ast::{Class, Decl, EmptyStmt, Expr, Ident, Lit, Number, PrivateName, Stmt};
use rtc_swc::common::DUMMY_SP;
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_syntax::walk_mut::{Change, change_expression, change_expressions, change_module};

/// Every place an expression can be in, each with a number.
const EVERYWHERE: &str = r"
@d(1) class A extends (2, B) {
  [3] = 4; #p = 5; static { 6; } accessor q = 7;
  constructor(a = 8, private b = 9) { super(10); }
  [11](@d(12) c = 13) { return 14; }
  #m() { 15; }
  get g() { return 16; } set g(v) { 17; }
}
export default function (a = 18) { throw 19; }
export const { [20]: x = 21, y = 22, ...z } = 23, [w = 24, ...v] = 25;
if (26) 27; else 28;
label: while (29) { 30; }
do 31; while (32);
for (let i = 33; 34; 35) 36;
for (36; ; ) break;
for (const o of 37) 38;
for ([a[39]] of 40) 41;
for (const k in 42) 43;
switch (44) { case 45: 46; default: 47; }
try { 48; } catch ({ e = 49 }) { 50; } finally { 51; }
`${52}`; tag`${53}`; [54, , ...55]; ({ [56]: 57, ...58, [59]() { 60; }, get [61]() { return 62; }, set [63](v) { 64; } });
a[65]; f(66, ...67); new C(68); 69 + 70; -71; a[72]++;
a[73] = 74; (a[75] as any) = 76; a[77]! = 78; (a[79]) = 80; [a[81]] = 82; ({ p: a[83], q = 84 } = 85);
86 ? 87 : 88; 89, 90;
(p = 91) => 92; () => { 93; }; (function (r = 94) { 95; }); (class { s = 96; });
97 as number; 98 satisfies number; <number>99; 100!; 101 as const; f<string>;
a?.[102]; a?.b(103); (a?.b)(104);
async function* h() { await 105; yield 106; for await (const j of 107) 108; }
enum E { F = 109 }
namespace N.M { 110; }
using u = 111; for (using v = 113; 114; 115) 116;
export default 112;
";

#[derive(Default)]
struct Numbers(Vec<f64>);

impl<'a> Visit<'a> for Numbers {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Lit(Lit::Num(number)) = expr {
            self.0.push(number.value);
        }
        walk_expr(self, expr);
    }
}

fn change(text: &str, kind: FileKind) -> (Vec<f64>, Vec<f64>) {
    let mut module = parse_file(text.as_bytes(), kind).program.expect("the text parses");
    let mut met = Vec::new();
    change_expressions(&mut module, &mut |expr| {
        if let Expr::Lit(Lit::Num(Number { value, .. })) = expr {
            met.push(*value);
            *value += 1000.0;
        }
    });
    let mut after = Numbers::default();
    walk_module(&mut after, &module);
    (met, after.0)
}

#[test]
fn every_expression_is_met_once_and_changed_in_place() {
    let (mut met, after) = change(EVERYWHERE, FileKind::Ts);
    met.sort_by(f64::total_cmp);
    let numbers = EVERYWHERE.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<f64>().ok());
    let mut expected: Vec<f64> = numbers.collect();
    expected.sort_by(f64::total_cmp);
    assert_eq!(met, expected);
    assert!(after.iter().all(|value| *value > 1000.0), "{after:?}");
}

#[test]
fn the_expressions_of_jsx_are_met() {
    let text =
        "<a {...1} b={2} c=<i>{3}</i> d=<>{4}</> e='x'>text{5}{...6}<b>{7}</b><>{8}{/* none */}</></a>; <>{9}</>;";
    let (met, after) = change(text, FileKind::Tsx);
    assert_eq!(met, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    assert_eq!(after.len(), met.len());
}

#[test]
fn the_parts_of_an_expression_come_before_it() {
    let mut module = parse_file(b"a.b(c).d(e);", FileKind::Ts).program.expect("the text parses");
    let mut order = Vec::new();
    change_expressions(&mut module, &mut |expr| order.push(std::mem::discriminant(expr)));
    let calls: Vec<usize> =
        order.iter().enumerate().filter(|(_, kind)| Some(**kind) == order.last().copied()).map(|(at, _)| at).collect();
    assert_eq!((calls.len(), calls.last().copied()), (2, Some(order.len() - 1)));
}

/// Puts an empty statement after each enum.
#[derive(Default)]
struct AfterEnums {
    expressions: usize,
    empties: usize,
}

impl Change for AfterEnums {
    fn expr(&mut self, _expr: &mut Expr) {
        self.expressions += 1;
    }

    fn decl(&mut self, decl: &mut Decl) -> Vec<Stmt> {
        if !matches!(decl, Decl::TsEnum(_)) {
            return Vec::new();
        }
        // The initializers of the enum are met before it.
        assert_eq!(self.expressions, self.empties + 1);
        self.empties += 1;
        vec![Stmt::Empty(EmptyStmt { span: DUMMY_SP })]
    }
}

impl<'a> Visit<'a> for AfterEnums {
    fn stmt(&mut self, stmt: &'a Stmt) {
        self.empties += usize::from(matches!(stmt, Stmt::Empty(_)));
        rtc_syntax::walk::walk_stmt(self, stmt);
    }
}

#[test]
fn a_statement_goes_after_a_declaration_in_every_list() {
    let text =
        "enum A { a = 1 } export enum B { b = 2 } function f() { enum C { c = 3 } } namespace N { enum D { d = 4 } }";
    let mut module = parse_file(text.as_bytes(), FileKind::Ts).program.expect("the text parses");
    let mut change = AfterEnums::default();
    change_module(&mut module, &mut change);
    assert_eq!((change.expressions, change.empties), (4, 4));
    let mut found = AfterEnums::default();
    walk_module(&mut found, &module);
    assert_eq!(found.empties, 4);
    assert_eq!(module.body.len(), 6);
}

#[test]
fn one_expression_is_changed_alone() {
    let mut value = Expr::Lit(Lit::Num(Number { span: DUMMY_SP, value: 1.0, raw: None }));
    change_expression(&mut value, &mut |expr| {
        if let Expr::Lit(Lit::Num(number)) = expr {
            number.value += 1.0;
        }
    });
    assert!(matches!(value, Expr::Lit(Lit::Num(Number { value: 2.0, .. }))));
}

/// Writes down each private name with the classes around it.
#[derive(Default)]
struct PrivateNames {
    around: Vec<String>,
    found: Vec<String>,
}

impl Change for PrivateNames {
    fn expr(&mut self, _expr: &mut Expr) {}

    fn enter_class(&mut self, name: Option<&Ident>, class: &Class) {
        let name = name.map_or("-", |name| &*name.sym);
        self.around.push(format!("{name}{}", class.body.len()));
    }

    fn leave_class(&mut self) {
        self.around.pop();
    }

    fn private_name(&mut self, name: &mut PrivateName) {
        self.found.push(format!("{}#{}", self.around.join("."), name.name));
    }
}

#[test]
fn each_private_name_is_met_inside_its_class() {
    let text = "export default class { #a = 1; accessor #b = 2; }
        class C extends f(class { #c; }) { #d() { this.#e; o?.#f; #g in o; this.#h = 3; } }
        const v = class N { static { class I { static #i; } this.#j; } };";
    let mut module = parse_file(text.as_bytes(), FileKind::Ts).program.expect("the text parses");
    let mut names = PrivateNames::default();
    change_module(&mut module, &mut names);
    let expected = "-2#a -2#b -1#c C1#d C1#e C1#f C1#g C1#h N1.I1#i N1#j";
    assert_eq!(names.found.join(" "), expected);
    assert!(names.around.is_empty());
}

/// Takes out each statement that is a number, and counts the expressions met.
#[derive(Default)]
struct WithoutNumbers {
    statements: usize,
    expressions: usize,
}

impl Change for WithoutNumbers {
    fn expr(&mut self, _expr: &mut Expr) {
        self.expressions += 1;
    }

    fn before_statement(&mut self, stmt: &mut Stmt) {
        self.statements += 1;
        if matches!(stmt, Stmt::Expr(statement) if matches!(&*statement.expr, Expr::Lit(_))) {
            *stmt = Stmt::Empty(EmptyStmt { span: DUMMY_SP });
        }
    }
}

#[test]
fn a_statement_is_changed_before_its_parts() {
    let text = "1; a; function f() { 2; b; } { 3; c; }";
    let mut module = parse_file(text.as_bytes(), FileKind::Ts).program.expect("the text parses");
    let mut change = WithoutNumbers::default();
    change_module(&mut module, &mut change);
    // The numbers are gone when the parts are walked.
    assert_eq!((change.statements, change.expressions), (8, 3));
}
