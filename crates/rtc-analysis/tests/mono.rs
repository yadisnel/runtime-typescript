//! Monomorphization: the instantiations a program reaches, the limit of their depth, and the
//! merging of those with the same code.

use rtc_analysis::model::{FunctionKind, Model};
use rtc_analysis::mono::{Mono, monomorphize};
use rtc_analysis::parallel::Here;
use rtc_analysis::reach::{Receivers, reach};
use rtc_types::ir::Program;
use rtc_types::{File, check};

mod support;

use support::program;

fn mono(program: &Program) -> (Model<'_>, Mono) {
    let model = Model::new(program);
    let found = reach(&model, &[], Receivers::Types);
    let mono = monomorphize(&model, &found, &Here);
    (model, mono)
}

/// The instantiations of the functions named `name`: their type arguments, and `=n` with the position in the list of
/// the one they are merged into.
fn of(model: &Model<'_>, mono: &Mono, name: &str) -> Vec<String> {
    let ids: Vec<usize> = (0..mono.instances.len())
        .filter(|i| {
            let f = &model.functions[mono.instances[*i].function];
            f.name == name && f.kind != FunctionKind::Module
        })
        .collect();
    let show = |id: &usize| {
        let instance = &mono.instances[*id];
        let env: Vec<String> = instance.env.iter().map(|(n, t)| format!("{n}={}", mono.types.display(*t))).collect();
        let into = ids.iter().position(|i| *i == instance.merged_into).expect("merged into one of the same function");
        format!("{} ={into}", env.join(" "))
    };
    ids.iter().map(|id| show(id).trim_start().to_owned()).collect()
}

fn instances(text: &str, name: &str) -> Vec<String> {
    let program = program(&[("main.ts", text)]);
    let (model, mono) = mono(&program);
    of(&model, &mono, name)
}

#[test]
fn each_list_of_type_arguments_makes_one_instantiation() {
    let text = concat!(
        "function wrap<T>(value: T): T[] { return [value]; }\nfunction plain(): number { return 1; }\n",
        "show(wrap(1), wrap(2), wrap(true), plain(), plain());\n",
    );
    assert_eq!(instances(text, "wrap"), ["T=number =0", "T=boolean =1"]);
    assert_eq!(instances(text, "plain"), ["=0"]);
}

#[test]
fn arguments_flow_through_generic_calls_and_closures() {
    let text = concat!(
        "function inner<A, B>(a: A, b: B): B { return b; }\n",
        "function outer<T>(value: T): T {\n  const twice = (): T => inner(1, value);\n  function deep<U>(u: U): T { return inner(u, value); }\n  deep(true);\n  return twice();\n}\n",
        "show(outer(1), outer(\"a\"));\n",
    );
    let inner = instances(text, "inner");
    let expected = ["A=number B=number =0", "A=number B=string =1", "A=boolean B=number =2", "A=boolean B=string =3"];
    let mut sorted: Vec<&str> = inner.iter().map(|s| s.split(" =").next().expect("the arguments")).collect();
    sorted.sort_unstable();
    let mut wanted: Vec<&str> = expected.iter().map(|s| s.split(" =").next().expect("the arguments")).collect();
    wanted.sort_unstable();
    assert_eq!(sorted, wanted);
    assert_eq!(instances(text, "twice"), ["T=number =0", "T=string =1"]);
    assert_eq!(instances(text, "deep"), ["T=number U=boolean =0", "T=string U=boolean =1"]);
}

const BOX: &str = concat!(
    "class Box<T> {\n  constructor(readonly value: T) {}\n  get(): T { return this.value; }\n",
    "  map<U>(f: (v: T) => U): Box<U> { return new Box(f(this.value)); }\n  static of<S>(value: S): Box<S> { return new Box(value); }\n}\n",
);

#[test]
fn a_generic_class_has_its_methods_per_list_of_arguments() {
    let text = format!(
        "{BOX}const a = new Box(1);\nconst b = new Box(\"s\");\nshow(a.get(), b.get(), a.map((n) => n > 1).get(), Box.of(2n).get());\n"
    );
    let get = instances(&text, "get");
    let arguments: Vec<&str> = get.iter().map(|s| s.split(" =").next().expect("the arguments")).collect();
    assert_eq!(arguments, ["T=number", "T=string", "T=boolean", "T=bigint"]);
    assert_eq!(instances(&text, "of"), ["S=bigint =0"]);
    assert_eq!(instances(&text, "map").len(), 4, "one per class instantiation");
}

#[test]
fn a_base_class_takes_the_arguments_of_the_extends_clause() {
    let text = format!(
        "{BOX}class Pair<K> extends Box<K[]> {{ constructor(k: K) {{ super([k]); }} }}\nclass Names extends Pair<string> {{}}\nshow(new Names(\"a\").get());\n"
    );
    assert_eq!(instances(&text, "get"), ["T=string[] =0"]);
    let program = program(&[("main.ts", &text)]);
    let (_, mono) = mono(&program);
    let classes: Vec<&str> = mono.classes.iter().map(|(c, _)| program.classes[*c].name.as_str()).collect();
    assert_eq!(classes, ["Names", "Pair", "Box"]);
}

#[test]
fn instantiations_over_pointers_only_moved_are_merged() {
    let text = concat!(
        "interface User { name: string }\nfunction first<T>(items: T[]): T | undefined { return items[0]; }\n",
        "function longest<T extends { length: number }>(a: T, b: T): T { return a.length > b.length ? a : b; }\n",
        "const users: User[] = [];\nconst names: string[] = [];\n",
        "show(first(users), first(names), first([1]), longest(names, names), longest(\"a\", \"b\"));\n",
    );
    assert_eq!(instances(text, "first"), ["T=User =0", "T=string =0", "T=number =2"]);
    assert_eq!(instances(text, "longest"), ["T=string[] =0", "T=string =1"]);
}

#[test]
fn a_function_that_calls_two_kinds_of_code_is_not_merged() {
    let text = concat!(
        "function same<T>(a: T, b: T): boolean { return a === b; }\nfunction pass<T>(a: T): boolean { return same(a, a); }\n",
        "function keep<T>(a: T): T { return a; }\nfunction hold<T>(a: T): T { return keep(a); }\n",
        "const list = [1];\nshow(pass(\"a\"), pass(list), hold(\"a\"), hold(list));\n",
    );
    assert_eq!(instances(text, "pass"), ["T=string =0", "T=number[] =1"]);
    assert_eq!(instances(text, "hold"), ["T=string =0", "T=number[] =0"]);
}

#[test]
fn what_makes_objects_that_take_other_keys_is_not_merged() {
    let program = |member: &str| {
        format!(
            "class Box<T> {{ {member} }}\nfunction made<T>(): Box<T> {{ return new Box<T>(); }}\n\
             show(made<{{ a: string }}>(), made<{{ b: string }}>());\n"
        )
    };
    let keyed = program("put<K extends keyof T>(key: K, value: T[K]): void { show(key, value); }");
    assert_eq!(instances(&keyed, "made"), ["T={ a: string; } =0", "T={ b: string; } =1"]);
    let plain = program("put(value: T): void { show(value); }");
    assert_eq!(instances(&plain, "made"), ["T={ a: string; } =0", "T={ b: string; } =0"]);
}

#[test]
fn every_way_of_looking_into_a_value_keeps_the_instantiations_apart() {
    for body in [
        "if (a) { return 1; } return 2;",
        "while (a) { return 1; } return 2;",
        "do { return 1; } while (a);",
        "for (; a; ) { return 1; } return 2;",
        "switch (a) { default: return 1; }",
        "return a ? 1 : 2;",
        "return typeof a === \"string\" ? 1 : 2;",
        "return !a ? 1 : 2;",
        "show(a); return 1;",
        "show?.(a); return 1;",
        "return [a].indexOf(a);",
        "return [a]?.indexOf(a);",
        "return (a as unknown as string).length;",
        "let s = \"\"; s = s + String(a); return 1;",
        "return new Set([a]).size + new Set<unknown>(a as unknown as unknown[]).size;",
    ] {
        let text = format!("function look<T>(a: T): number {{ {body} }}\nlook(\"a\");\nlook([1]);\nexport {{}};\n");
        let checked = check(&[File { name: "main.ts", text: &text }]).link();
        let (model, mono) = mono(&checked.program);
        assert_eq!(of(&model, &mono, "look"), ["T=string =0", "T=number[] =1"], "{body}");
    }
}

#[test]
fn a_pattern_looks_into_a_value() {
    for (params, body) in [
        ("a: T", "const { n } = a; return n;"),
        ("a: T", "let n = 0; ({ n } = a); return n;"),
        ("a: T", "for (const { n } of [a]) { return n; } return 0;"),
        ("{ n }: T", "return n;"),
        ("a: T", "const read = ({ n }: T): number => n; return read(a);"),
    ] {
        let text = format!(
            "function look<T extends {{ n: number }}>({params}): number {{ {body} }}\n\
             look({{ n: 1 }});\nlook({{ a: 1, n: 1 }});\nexport {{}};\n"
        );
        let name = if body.contains("read") { "read" } else { "look" };
        assert_eq!(instances(&text, name), ["T={ n: number; } =0", "T={ a: number; n: number; } =1"], "{body}");
    }
}

#[test]
fn moving_a_value_does_not_keep_the_instantiations_apart() {
    for body in [
        "const items = [a]; items.push(a); return items.slice().length;",
        "const o = { a }; const b = o.a ?? a; void b; return 1;",
        "let b = a; b = a; return [b, a].length;",
        "const f = (): T => a; f(); return 1;",
    ] {
        let text = format!("function move<T>(a: T): number {{ {body} }}\nmove(\"a\");\nmove([1]);\nexport {{}};\n");
        assert_eq!(instances(&text, "move"), ["T=string =0", "T=number[] =0"], "{body}");
    }
}

#[test]
fn a_type_that_grows_at_each_call_stops_at_the_limit() {
    let text = "function grow<T>(value: T, n: number): number { return n > 0 ? grow([value], n - 1) : n; }\ngrow(1, 3);\nexport {};\n";
    let checked = check(&[File { name: "main.ts", text }]).link();
    let (model, mono) = mono(&checked.program);
    assert_eq!(of(&model, &mono, "grow").len(), 65);
    assert_eq!(mono.too_deep.len(), 1);
}

#[test]
fn a_generic_function_used_as_a_value_takes_anything() {
    let text = "function id<T>(value: T): T { return value; }\nconst fs: unknown[] = [id];\nshow(fs.length);\n";
    assert_eq!(instances(text, "id"), ["T=unknown =0"]);
}

#[test]
fn a_function_called_with_an_unknown_is_not_one_that_is_only_a_value() {
    let text = concat!(
        "class Box<T> { constructor(readonly v: T) {} read(): () => T { return () => this.v; } }\n",
        "class Named<T> extends Box<T> { name(): string { return \"\"; } }\n",
        "function id<T>(value: T): T { return value; }\nfunction only<T>(value: T): T { return id(value); }\n",
        "function both<T>(value: T): T { return value; }\n",
        "const u: unknown = 1;\nconst fs: ((value: number) => number)[] = [only];\nconst gs: ((value: number) => number)[] = [both];\n",
        "show(fs.length, gs.length, both(u), new Named(u).read()(), new Named(u).name());\n",
    );
    let program = program(&[("main.ts", text)]);
    let (model, mono) = mono(&program);
    let asked = |name: &str| {
        let named = mono.instances.iter().filter(|instance| model.functions[instance.function].name == name);
        named.map(|instance| instance.is_asked).collect::<Vec<_>>()
    };
    assert_eq!([asked("only"), asked("id")], [[false, true], [false, true]]);
    assert_eq!([asked("both"), asked("read"), asked("name")], [vec![true, true], vec![true], vec![true]]);
    let is_inside =
        |i: &&rtc_analysis::mono::Instance| model.functions[i.function].name.is_empty() && !i.env.is_empty();
    assert!(mono.instances.iter().filter(is_inside).all(|instance| instance.is_asked));
}

#[test]
fn a_call_by_name_knows_its_instantiation() {
    let program = program(&[(
        "main.ts",
        "function wrap<T>(value: T): T { return value; }\nclass Box<T> { constructor(readonly v: T) {} }\nshow(wrap(1), wrap(\"a\"), new Box(true).v);\n",
    )]);
    let (model, mono) = mono(&program);
    let targets: Vec<String> = mono
        .calls
        .values()
        .map(|id| {
            let instance = &mono.instances[*id];
            let env: Vec<String> = instance.env.iter().map(|(_, t)| mono.types.display(*t)).collect();
            format!("{}<{}>", model.functions[instance.function].name, env.join(","))
        })
        .collect();
    assert_eq!(targets, ["wrap<number>", "wrap<string>", "Box<boolean>"]);
}

#[test]
fn a_generic_class_expression_and_an_optional_generic_call_are_instantiated() {
    let text = concat!(
        "const Holder = class<T> { constructor(readonly v: T) {} read(): T { return this.v; } pass<U>(u: U): U { return u; } };\n",
        "const h = new Holder(1);\nshow(h.read(), h?.pass<string>(\"x\"));\n",
    );
    assert_eq!(instances(text, "read"), ["T=number =0"]);
    assert_eq!(instances(text, "pass"), ["T=number U=string =0"]);
}

#[test]
fn a_static_method_called_with_an_unknown_has_its_instantiation() {
    let text = concat!(
        "class Lists {\n  static size<T>(list: readonly T[] | number): number {\n",
        "    return typeof list === \"number\" ? list : list.length;\n  }\n",
        "  static idle<T>(list: readonly T[] | number): number { return Lists.size<T>(list); }\n}\n",
        "show(Lists.size(3));\n",
    );
    let program = program(&[("main.ts", text)]);
    let (model, mono) = mono(&program);
    let named = mono.instances.iter().filter(|instance| model.functions[instance.function].name == "size");
    assert_eq!(named.map(|instance| instance.is_asked).collect::<Vec<_>>(), [true]);
}

#[test]
fn a_method_takes_the_keys_of_its_own_class_alone() {
    let text = concat!(
        "class Held<A extends object> {\n  held: unknown = 0;\n",
        "  holdAt<K extends keyof A & string>(key: K, value: A[K]): void { this.held = `${key} ${value}`; }\n}\n",
        "const one = new Held<{ a: number; b: string }>();\none.holdAt(\"a\", 1);\none.holdAt(\"b\", \"x\");\n",
        "const other = new Held<{ c: boolean }>();\nother.holdAt(\"c\", true);\n",
        "const none = new Held<object>();\nconsole.log(one.held, other.held, none.held);\n",
    );
    // The library has no method of this name, whose calls would be of this one too.
    let made = instances(text, "holdAt");
    let mut found: Vec<&str> = made.iter().map(|s| s.split(" =").next().expect("the arguments")).collect();
    // `console` calls the `set` of its maps, whose class has `K` and `V`.
    found.retain(|arguments| *arguments != "K=string V=number");
    found.sort_unstable();
    let expected =
        ["A={ a: number; b: string; } K=\"a\"", "A={ a: number; b: string; } K=\"b\"", "A={ c: boolean; } K=\"c\""];
    assert_eq!(found, expected);
}

#[test]
fn a_method_takes_no_types_from_a_call_on_an_object_of_another_kind() {
    let text = concat!(
        "class Box {\n  held: unknown = 0;\n  put<T>(value: T): void { this.held = value; }\n}\n",
        "class Pile {\n  size: number = 0;\n  put(value: string): void { this.size += value.length; }\n}\n",
        "interface Taker { put(value: boolean): void }\n",
        "const pile = new Pile();\npile.put(\"a\");\nconst box = new Box();\nbox.put(1);\n",
        "const takers: Taker[] = [box];\nfor (const taker of takers) taker.put(true);\nconsole.log(pile.size, box.held);\n",
    );
    let made = instances(text, "put");
    let mut found: Vec<&str> = made.iter().map(|s| s.split(" =").next().expect("the arguments")).collect();
    found.sort_unstable();
    // The first one, without arguments, is the method of `Pile`.
    assert_eq!(found, ["=0", "T=boolean", "T=number"]);
}

#[test]
fn a_method_takes_the_types_of_the_calls_on_a_class_that_extends_its_own() {
    let text = concat!(
        "class Box {\n  held: unknown = 0;\n  put<T>(value: T): void { this.held = value; }\n}\n",
        "class Full extends Box {\n  more: number = 1;\n  fill(): void { this.put(\"a\"); }\n}\n",
        "const full = new Full();\nfull.put(true);\nfull.fill();\nconsole.log(full.held, full.more);\n",
    );
    let made = instances(text, "put");
    let mut found: Vec<&str> = made.iter().map(|s| s.split(" =").next().expect("the arguments")).collect();
    found.sort_unstable();
    assert_eq!(found, ["T=boolean", "T=string"]);
}

#[test]
fn a_method_is_not_of_the_objects_that_its_this_parameter_leaves_out() {
    let text = concat!(
        "class Asked<T> {\n  readonly value: T;\n  constructor(value: T) { this.value = value; }\n",
        "  run(this: Asked<() => number>): number { return this.value(); }\n  kept(): T { return this.value; }\n}\n",
        "console.log(new Asked(1).kept(), new Asked((): number => 1).run());\n",
    );
    assert_eq!(instances(text, "run"), ["T=() => number =0"]);
    assert_eq!(instances(text, "kept").len(), 2);
}

#[test]
fn a_call_that_only_an_instantiation_makes_reaches_the_methods_seen_before() {
    let text = concat!(
        "class Box { static of<S>(value: S): S { return value; } keep<K>(value: K): K { return value; }\n",
        "  next<N>(value: N): N[] { Box.of([value]); return [this.keep([value])[0]!]; } }\n",
        "class Late<L> { last(box: Box, value: L): void { box.next(value); } }\n",
        "const box = new Box();\nbox.keep(1);\nbox.next(true);\nnew Late<string>().last(box, 'a');\n",
    );
    assert_eq!(instances(text, "next"), ["N=boolean =0", "N=string =1"]);
    assert_eq!(instances(text, "keep"), ["K=number =0", "K=boolean[] =1", "K=string[] =1"]);
    assert_eq!(instances(text, "of"), ["S=boolean[] =0", "S=string[] =0"]);
}
