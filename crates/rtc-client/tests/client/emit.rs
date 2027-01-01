//! What the browser gets for a program: its text, with the types taken out, the integers and
//! the elements of JSX.

use crate::support::{client, text};

/// The JavaScript of `f` in a file with `code`, in a development build and in a release one.
fn both(code: &str) -> [String; 2] {
    [false, true].map(|is_release| {
        let made = client(&[("main.ts", code)], &["f"], is_release);
        assert_eq!(made.problems, []);
        text(&made, "main.js").to_owned()
    })
}

/// The body of `f`, without what is before it in the module.
fn body(code: &str, is_release: bool) -> String {
    let made = &both(code)[usize::from(is_release)];
    let from = made.find("function").expect("a function");
    let to = made.find("export").expect("its export");
    made[from..to].split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_types_go_away() {
    let code = "interface Point { x: number; y?: number }\n\
                type Name = string;\n\
                export function f<T extends Point>(this: void, p: T, name?: Name): number {\n\
                  const q = p as Point;\n\
                  const r = { ...q, name } satisfies object;\n\
                  return r.x + (p.y ?? 0);\n\
                }\n";
    let expected = "function f(p, name) { const q = p; const r = { ...q, name: name }; return r.x + (p.y ?? 0); }";
    assert_eq!(body(code, false), expected);
    assert_eq!(both(code)[1], "function e(e,t){const n=e,r={...n,name:t};return r.x+(e.y??0)}export{e as f};");
}

#[test]
fn an_integer_that_overflows_is_an_error_in_development_and_wraps_in_release() {
    let code = "export function f(a: i32, b: i32): i32 { return a + b; }\n";
    assert_eq!(body(code, false), "function f(a, b) { return fits(a + b, -2147483648, 2147483647); }");
    assert_eq!(body(code, true), "function e(e,t){return e+t|0}");
    let code = "export function f(a: u8, b: u8): u8 { return a * b; }\n";
    assert_eq!(body(code, true), "function e(e,t){return e*t&255}");
    let code = "export function f(a: i32, b: i32): i32 { return a * b; }\n";
    assert_eq!(body(code, true), "function e(e,t){return Math.imul(e,t)}");
}

#[test]
fn an_integer_of_64_bits_is_a_bigint() {
    let code = "export function f(a: i64): i64 { const one: i64 = 1; return a + one; }\n";
    assert_eq!(body(code, true), "function e(e){const t=1n;return BigInt.asIntN(64,e+t)}");
}

#[test]
fn an_enum_is_its_values() {
    let code = "enum Color { Red, Blue = 5 }\n\
                export function f(c: Color): string { return c === Color.Blue ? \"b\" : \"o\"; }\n";
    assert_eq!(both(code)[1], "function e(e){return e===5?\"b\":\"o\"}export{e as f};");
}

#[test]
fn a_class_keeps_what_its_constructor_declares() {
    let code = "class A { constructor(protected readonly n: number) {} }\n\
                class B extends A { constructor(readonly m: number) { super(m); } sum(): number { return this.n + this.m; } }\n\
                export function f(): number { return new B(1).sum(); }\n";
    let made = both(code)[0].split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(made.contains("class A { constructor(n){ this.n = n; } }"), "{made}");
    assert!(made.contains("constructor(m){ super(m); this.m = m; }"), "{made}");
}

#[test]
fn what_nothing_uses_is_left_out() {
    let files = [
        (
            "main.ts",
            "import { used, unused } from \"./other.ts\";\nexport const g = unused;\nexport function f(): number { return used(); }\n",
        ),
        (
            "other.ts",
            "const kept = 1;\nexport function used(): number { return kept; }\nexport function unused(): number { return 2; }\n",
        ),
    ];
    let made = client(&files, &["f"], true);
    assert_eq!(text(&made, "other.js"), "const e=1;function t(){return e}export{t as used};");
    assert_eq!(text(&made, "main.js"), "import{used as e}from\"./other.js\";function t(){return e()}export{t as f};");
}

#[test]
fn modules_in_a_circle_are_one() {
    let files = [
        (
            "main.ts",
            "import { odd } from \"./odd.ts\";\nexport function f(n: number): boolean { return n === 0 || odd(n - 1); }\n",
        ),
        (
            "odd.ts",
            "import { f } from \"./main.ts\";\nexport function odd(n: number): boolean { return n !== 0 && f(n - 1); }\n",
        ),
    ];
    let made = client(&files, &["f"], true);
    let names: Vec<&str> =
        made.modules.iter().map(|module| module.name.as_str()).filter(|name| *name != "rt.js").collect();
    assert_eq!(names.len(), 1);
}

#[test]
fn an_island_claims_the_nodes_of_the_server() {
    let code = "import { signal } from \"rt:ui\";\n\
                export function Likes(props: { start: number }): JSX.Element {\n\
                  const [count, setCount] = signal(props.start);\n\
                  return <button class=\"like\" disabled={count() > 9} onClick={() => setCount(count() + 1)}>Likes: {count()}</button>;\n\
                }\n\
                import type { JSX } from \"rt:ui\";\n";
    let made = client(&[("likes.tsx", code)], &["Likes"], false);
    assert_eq!(made.problems, []);
    let likes = text(&made, "likes.js").split_whitespace().collect::<Vec<_>>().join(" ");
    for part in [
        "open(_1, \"button\")",
        "fixed(_2, \"class\", \"like\")",
        "attribute(_2, \"disabled\", ()=>count() > 9)",
        "on(_2, \"click\", ()=>()=>setCount(count() + 1))",
        "text(_2, \"Likes: \")",
        "child(_2, ()=>count())",
        "close(_2)",
    ] {
        assert!(likes.contains(part), "{part}: {likes}");
    }
}

#[test]
fn the_private_names_of_a_class_are_short_in_release() {
    let code = "class Counter {\n\
                  #count = 0;\n\
                  #step: number;\n\
                  constructor(step: number) { this.#step = step; }\n\
                  #add(): void { this.#count += this.#step; }\n\
                  next(): number { this.#add(); return this.#count; }\n\
                  static has(one: object): boolean { return #count in one; }\n\
                }\n\
                class Other { #step = 1; get step(): number { return this.#step; } }\n\
                export function f(): number { return new Counter(2).next() + new Other().step; }\n";
    let [development, release] = both(code);
    assert!(development.contains("this.#count += this.#step"), "{development}");
    for part in ["#e=0;#t;", "this.#t=e}", "#n(){this.#e+=this.#t}", "this.#n();return this.#e}", "#e in e"] {
        assert!(release.contains(part), "{part} in {release}");
    }
    assert!(release.contains("{#e=1;get step(){return this.#e}}"), "each class has its own names: {release}");
}

#[test]
fn the_variable_of_a_loop_does_not_hide_what_the_loop_goes_through() {
    let code = "export function f(all: string[]): void { for (const one of all) { console.log(one); } }\n";
    assert_eq!(body(code, true), "function e(e){for(const t of e)console.log(t)}");
}

#[test]
fn a_variable_has_another_name_than_a_parameter_that_nothing_uses() {
    let code = "export function f(unused: string): string { const text = String(1); return text; }\n";
    assert_eq!(body(code, true), "function e(e){const t=String(1);return t}");
    let code = "export function f(): string {\n\
                \x20 try { return String(1); } catch (unused) { const text = String(2); return text; }\n}\n";
    assert_eq!(body(code, true), "function e(){try{return String(1)}catch(e){const t=String(2);return t}}");
}

#[test]
fn a_block_of_one_statement_has_no_braces_in_release() {
    let code = "export function f(a: number[]): number {\n\
                \x20 let n = 0;\n\
                \x20 for (const one of a) { if (one > 1) { n += one; } else { n -= one; } }\n\
                \x20 for (let i = 0; i < 3; i++) { }\n\
                \x20 while (n > 9) { n--; }\n\
                \x20 if (n > 5) { if (n > 6) { return 1; } } else { return 2; }\n\
                \x20 if (n > 4) { const m = n * 2; } else if (n > 3) { throw new Error(\"\"); }\n\
                \x20 do { n++; } while (n < 2);\n\
                \x20 return n;\n}\n";
    let made = "function e(e){let t=0;for(const n of e)if(n>1)t+=n;else t-=n;for(let e=0;e<3;++e){}while(t>9)--t;\
                if(t>5){if(t>6)return 1}else return 2;if(t>4){const e=t*2}else if(t>3)throw new Error(\"\");\
                do{++t}while(t<2)return t}";
    assert_eq!(body(code, true), made);
}

#[test]
fn the_runtime_of_a_release_build_has_no_hot_reload() {
    let code = "import { signal, type JSX } from \"rt:ui\";\n\
                export function Likes(): JSX.Element { const [count] = signal(1); return <b>{count()}</b>; }\n";
    let has_hot = |is_release| {
        let made = client(&[("likes.tsx", code)], &["Likes"], is_release);
        made.modules.iter().any(|module| module.text.contains("rt:hmr"))
    };
    assert_eq!([has_hot(false), has_hot(true)], [true, false]);
}

#[test]
fn a_release_build_writes_the_truth_and_undefined_as_operations() {
    let code = "export function f(a: boolean | undefined): boolean {\n\
                \x20 const b = a === undefined; const c = true; let d = false;\n  d = !d; let e = b && c;\n\
                \x20 e = (e === false) === d;\n  return e;\n}\n";
    let made = "function e(e){const r=e===void 0,i=!0;let t=!1;t=!t;let n=r&&i;n=n===!1===t;return n}";
    assert_eq!(body(code, true), made);
}
