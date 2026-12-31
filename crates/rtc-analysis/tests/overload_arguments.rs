//! The type arguments of an implementation with type parameters that its overloads do not have: the ones
//! that make its signature the overload that each call goes through.

use rtc_analysis::model::Model;
use rtc_analysis::mono::monomorphize;
use rtc_analysis::parallel::Here;
use rtc_analysis::reach::{Receivers, reach};

mod support;

use support::program;

/// The type arguments of the instantiations of `made` in the program `text`.
fn given(text: &str) -> Vec<String> {
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let mono = monomorphize(&model, &found, &Here);
    let of_made = mono.instances.iter().filter(|instance| model.functions[instance.function].name == "made");
    let shown = of_made.map(|instance| {
        let env: Vec<String> = instance.env.iter().map(|(n, ty)| format!("{n}={}", mono.types.display(*ty))).collect();
        env.join(" ")
    });
    shown.collect()
}

#[test]
fn the_parameters_and_then_the_result_tell_the_types() {
    let cases = [
        // (the overload, the implementation, a call, the type arguments)
        ("(v: string): string[]", "<T>(v: T): T[] { return [v]; }", "\"a\"", "T=string"),
        ("(v: string): number[]", "<T>(v: string): T[] { return []; }", "\"a\"", "T=number"),
        ("(v: string): unknown", "<T>(v: T): T { return v; }", "\"a\"", "T=string"),
        ("(v: string): void", "<T>(v: string): void {}", "\"a\"", "T=unknown"),
        ("(v: string): void", "<T extends object>(v: string): void {}", "\"a\"", "T=object"),
        ("(a: string, b: number): void", "<T>(a: T, b: T): void {}", "\"a\", 1", "T=string | number"),
        ("(a: string[], b: number): void", "<T, U>(a: T[], b: U): void {}", "[\"a\"], 1", "T=string U=number"),
        ("(a: [string, number]): void", "<T>(a: T[]): void {}", "[\"a\", 1]", "T=string | number"),
        ("(a: [string, number]): void", "<T, U>(a: [T, U]): void {}", "[\"a\", 1]", "T=string U=number"),
        ("(a: Map<string, number>): void", "<K, V>(a: Map<K, V>): void {}", "new Map()", "K=string V=number"),
        ("(a: { x: string }): void", "<T>(a: { x: T; y?: T }): void {}", "{ x: \"a\" }", "T=string"),
        ("(a: (v: string) => number): void", "<T, U>(a: (v: T) => U): void {}", "(v) => v.length", "T=string U=number"),
        ("(...a: string[]): void", "<T>(...a: T[]): void {}", "\"a\"", "T=string"),
        ("(a: string, b: number): void", "<T>(...a: T[]): void {}", "\"a\", 1", "T=string | number"),
        ("(...a: string[]): void", "<T>(a?: T, b?: T): void {}", "\"a\"", "T=string"),
        ("(): void", "<T>(a?: T): void {}", "", "T=unknown"),
        ("(v: object): void", "<T>(v: T[]): void {}", "[1]", "T=unknown"),
    ];
    for (overload, implementation, arguments, wanted) in cases {
        let text = format!("function made{overload};\nfunction made{implementation}\nmade({arguments});\n");
        assert_eq!(given(&text), [wanted], "{text}");
    }
}

#[test]
fn a_union_takes_each_member_in_its_place() {
    let cases = [
        ("(v: string): void", "<T>(v: T | T[]): void {}", "\"a\"", "T=string"),
        ("(v: string[]): void", "<T>(v: T | T[]): void {}", "[\"a\"]", "T=string"),
        ("(v: number | string[]): void", "<T, U>(v: T | U[]): void {}", "1", "T=number U=string"),
        ("(v: string | undefined): void", "<T>(v: T | undefined): void {}", "\"a\"", "T=string"),
        ("(v: string | Set<number>): void", "<T, U>(v: T | Set<U>): void {}", "\"a\"", "T=string U=number"),
        ("(v: string | [number]): void", "<T, U>(v: T | [U]): void {}", "\"a\"", "T=string U=number"),
        ("(v: string | { x: number }): void", "<T, U>(v: T | { x: U }): void {}", "\"a\"", "T=string U=number"),
        ("(v: string | (() => number)): void", "<T, U>(v: T | (() => U)): void {}", "\"a\"", "T=string U=number"),
    ];
    for (overload, implementation, arguments, wanted) in cases {
        let text = format!("function made{overload};\nfunction made{implementation}\nmade({arguments});\n");
        assert_eq!(given(&text), [wanted], "{text}");
    }
}

#[test]
fn a_method_takes_them_with_those_of_its_class() {
    let text = concat!(
        "class Held<A> {\n  constructor(readonly value: A) {}\n",
        "  made(other: string): (A | string)[];\n  made(other: A[]): A[];\n",
        "  made<T>(other: T | T[]): (A | T)[] { return [this.value]; }\n}\n",
        "new Held(1).made(\"a\");\nnew Held(true).made([false]);\n",
    );
    let mut found = given(text);
    found.sort();
    found.dedup();
    assert!(found.contains(&"A=number T=string".to_owned()), "{found:?}");
    assert!(found.contains(&"A=boolean T=boolean".to_owned()), "{found:?}");
}

#[test]
fn the_type_arguments_of_a_call_reach_the_implementation_through_its_overload() {
    let text = concat!(
        "function made<V, K>(value: V, key: K): [K, V];\n",
        "function made<K, V>(value: K, key: V): [V, K] { return [key, value]; }\n",
        "made(\"a\", 1);\nmade<string, number>(\"a\", 1);\n",
    );
    assert_eq!(given(text), ["K=string V=number"]);
}
