//! Two checks of a program give each expression and each symbol a type with the same number: those that are made once
//! every module is checked come in an order that the program says.

use rtc_swc::ast::Expr;
use rtc_swc::common::Spanned;
use rtc_types::ir::Program;
use rtc_types::walk::{Visit, walk_expr, walk_module};
use rtc_types::{File, check};

/// Classes whose members name their `this` type, each read in several places.
const TEXT: &str = "class Chain<T> {\n  #all: T[] = [];\n  add(one: T): this {\n    this.#all.push(one);\n    \
    return this;\n  }\n  each(run: (one: T, of: this) => void): this {\n    \
    this.#all.forEach((one) => run(one, this));\n    return this;\n  }\n}\n\
    class Named<T> extends Chain<T> {\n  constructor(readonly name: string) { super(); }\n  \
    pair(): [this, this] { return [this, this]; }\n  \
    later(): Promise<this> { return Promise.resolve(this); }\n}\n\
    export async function main(): Promise<string> {\n  const one = new Named<number>(\"a\").add(1);\n  \
    const two = new Named<string>(\"b\").add(\"c\").each((text, of) => void of.pair().length);\n  \
    return (await one.later()).name + two.name;\n}\n";

/// The types of the expressions of a module.
struct Types<'p> {
    program: &'p Program,
    file: usize,
    found: Vec<String>,
}

impl<'a> Visit<'a> for Types<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        let ty = self.program.type_of(self.file, expr);
        self.found.push(format!("{} {:?} {ty:?}", self.file, expr.span()));
        walk_expr(self, expr);
    }
}

/// The number of the type of each expression and of each symbol.
fn numbers() -> Vec<String> {
    let checked = check(&[File { name: "main.ts", text: TEXT }]);
    assert_eq!(checked.diagnostics, []);
    let mut types = Types { program: &checked.program, file: 0, found: Vec::new() };
    for module in &checked.program.modules {
        types.file = module.file;
        walk_module(&mut types, &module.ast);
    }
    let symbols = checked.program.symbols.iter().map(|symbol| format!("{} {:?}", symbol.name, symbol.ty));
    types.found.into_iter().chain(symbols).collect()
}

#[test]
fn two_checks_give_the_types_the_same_numbers() {
    let first = numbers();
    for _ in 0..3 {
        let again = numbers();
        assert_eq!(first.len(), again.len());
        assert_eq!(first.iter().zip(&again).find(|(one, other)| one != other), None);
    }
}
