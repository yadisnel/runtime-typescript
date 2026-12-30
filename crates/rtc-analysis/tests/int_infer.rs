//! Integer inference: which `number` variables are held as `i64`, with the proof, and
//! which stay `f64`.

use rtc_analysis::int_infer::{Integers, Proof, infer};
use rtc_analysis::model::Model;
use rtc_analysis::parallel::Here;
use rtc_analysis::stale::Stale;

mod support;

use support::program;

/// The proof of the variable `name` of the program, or none when it stays `f64`.
fn proof(text: &str, name: &str) -> Option<Proof> {
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let integers: Integers = infer(&model, &Stale::default(), &Here);
    let symbol = program.symbols.iter().rposition(|s| s.name == name).expect("the variable");
    integers.get(&symbol).copied()
}

/// The proof of `v` in a function with the parameters `xs`, `s` and `n` whose body is `body`.
fn of(body: &str) -> Option<Proof> {
    proof(&format!("export function f(xs: number[], s: string, n: number): unknown {{ {body} }}\n"), "v")
}

#[test]
fn induction_variables_bounded_by_a_length_or_a_literal_are_integers() {
    for body in [
        "for (let v = 0; v < xs.length; v++) { xs.push(v); } return n + s.length;",
        "for (let v = 0; v <= 100; v += 2) {} return 0;",
        "for (let v = 0; xs.length > v; v = v + 1) {} return 0;",
        "for (let v = s.length - 1; v >= 0; v--) {} return 0;",
        "for (let v = 10; 0 < v; v -= 3) {} return 0;",
        "let v = 0; while (n > 1 && v < s.length) { if (n > 2) { v += 2; continue; } v++; } return v;",
        "let v = 0; do { v++; } while (v < 10); return v;",
        "const end = xs.length; for (let v = 0; v < end; v++) {} return 0;",
        "for (let v = 0; v !== 10 && v < 10; v++) {} return 0;",
        "for (let v = 0; (v < 10) as boolean; ++v) {} return 0;",
    ] {
        assert_eq!(of(body), Some(Proof::Induction), "{body}");
    }
}

#[test]
fn values_made_of_integers_in_range_are_integers() {
    for body in [
        "const v = xs.length * 2 + 1; return v;",
        "const v = n | 0; return v;",
        "const v = (n >>> 0) % 10; return v;",
        "const v = n & 255; return v;",
        "const v = ~n; return v;",
        "const v = s.indexOf(\"a\"); return v;",
        "const v = Math.min(xs.length, 10); return v;",
        "const v = Math.max(1, 2, xs.length) + Math.abs(-3); return v;",
        "const v = n > 0 ? 1 : -1; return v;",
        "let v = 1; v += xs.length; v -= s.length; return v;",
        "for (const x of xs) { let v = n | 0; v++; v += xs.length; n = v + x; } return n;",
        "let v = 5; for (const x of xs) { v = (v * 3) % 7; v &= 3; n = x; } return v;",
        "const a = [1, 2] as const; const v = a[0]; return v;",
        "const v = (n > 0 && xs.length) || 3; return v;",
        "const v = -(xs.length + 1); return v;",
        "const v = (n++, 3); return v;",
        "const v = -3 * 4; return v;",
        "let i = 1; const v = (i = 5); return v + i;",
        "const v = Math.trunc(xs.length) - Math.floor(3) + Math.sign(4); return v;",
        "const v = xs!.length; return v;",
        "const v = 7 % xs.length + 0; return s;",
    ] {
        let expected = if body.contains("7 %") { None } else { Some(Proof::Range) };
        assert_eq!(of(body), expected, "{body}");
    }
    assert_eq!(of("const v = 3; return v;"), Some(Proof::Literal));
    assert_eq!(of("let v: number; v = 1; if (n > 0) { v = 2; } return v;"), Some(Proof::Literal));
    assert_eq!(
        proof("enum E { A = 1, B = 2 }\nexport function f(e: E): number { const v = e; return v; }\n", "v"),
        Some(Proof::Range)
    );
    assert_eq!(proof("const v = 5;\nexport function f(): number { return v; }\n", "v"), Some(Proof::Literal));
}

#[test]
fn growth_without_a_bound_stays_a_double() {
    for body in [
        "let v = 0; for (const x of xs) { v++; n += x; } return v;",
        "let v = 0; for (const x of xs) { v += x; } return v;",
        "for (let v = 0; v < n; v++) {} return 0;",
        "let v = 0; for (let i = 0; i < 3; i++) { while (v < 10) { v++; } v++; } return v;",
        "let v = 1; while (v < 10) { v *= 2; for (const x of xs) { v++; n = x; } } return v;",
        "let v = 1; for (let i = 0; i < 99; i++) { v = v * 2; } return v;",
        "let v = 1; for (let i = 0; i < 9; i++) { v **= 2; } return v;",
        "let v = 0; let w = 0; for (const x of xs) { w = v + 1; v = w + x * 0 + 1; } return v;",
        "for (let v = 0; v < 10; v--) {} return 0;",
        "let v = 0; while (n > 0 || v < 10) { v++; } return v;",
        "let v = 0; for (;;) { v++; if (v > 10) { break; } } return v;",
        "for (let v = 0; v++ < 10; ) {} return 0;",
        "for (let v = 0; v < 9007199254740992; v += 1) {} return 0;",
        "let v = 1; for (const x of xs) { v += xs.length; n = x; } return v;",
        "let v = 1; for (const x of xs) { v -= xs.length; n = x; } return v;",
        "let v = 3; v *= 9007199254740991; return v;",
        "let v = 1; v += n; return v;",
        "let v = 1; v += v; return v;",
        "let v = 1; v *= 2; v *= 3; return v;",
    ] {
        assert_eq!(of(body), None, "{body}");
    }
}

#[test]
fn fractions_negative_zero_and_nan_stay_doubles() {
    for body in [
        "const v = xs.length / 2; return v;",
        "const v = 0.5; return v;",
        "const v = -0; return v;",
        "const v = -xs.length; return v;",
        "const v = xs.length * -1; return v;",
        "const v = -5 % 5; return v;",
        "const v = 5 % (xs.length - 1); return v;",
        "const v = 2 ** 3; return v;",
        "const v = 9007199254740993; return v;",
        "const v = 9007199254740991 + xs.length; return v;",
        "const v = NaN; return v;",
        "const v = Number(s); return v;",
        "const v = s.charCodeAt(0); return v;",
        "const v = n; return v;",
        "const v = Math.sqrt(4); return v;",
        "const v = Math.max(n, 1); return v;",
        "const v = Math.min(); return v;",
        "if (n === 0) { const v = n; return 1 / v; } return 1;",
        "const v = Math.floor(n); return v;",
        "const v = xs[0] ?? 0; return v;",
        "const [v] = [1]; return v;",
        "let v = 1; [v] = [n]; return v;",
        "let v = 1; ({ v } = { v: n }); return v;",
        "let v = 0; for (v of xs) {} return v;",
        "let v = 0; const g = () => { v = n; }; g(); return v;",
        "let v = 1; (v) = n; return v;",
        "let v = 1; (v as number) = n; return v;",
        "let v = 1; class A { static { v = n; } } return [v, A];",
        "let v = 1; const g = (a = (v = n)) => a; return [v, g()];",
        "for (const v of xs) { return v; } return 0;",
        "try { return n; } catch (v) { return v; }",
        "let v = 1; v /= 2; return v;",
        "let v = 1; v ||= n; return v;",
    ] {
        assert_eq!(of(body), None, "{body}");
    }
    assert_eq!(proof("export let v = 1;\nexport function f(x: number): void { v = x; }\n", "v"), None);
    assert_eq!(proof("export function f(v: number): number { return v; }\n", "v"), None);
    assert_eq!(proof("export function f(v: number, a: boolean): number { if (a) { v = 3; } return v; }\n", "v"), None);
    assert_eq!(proof("export function f(v: number): number { v++; return v; }\n", "v"), None);
}

#[test]
fn a_variable_that_is_no_number_has_no_representation() {
    assert_eq!(of("const v = s; return v;"), None);
    assert_eq!(of("const v = 2n; return v;"), None);
}

#[test]
fn an_unproved_variable_leaves_the_ones_made_of_it_unproved() {
    assert_eq!(of("const w = n; const v = w + 1; return v;"), None);
    assert_eq!(of("let w = 0; for (const x of xs) { w += x; } const v = w | 0; return v;"), Some(Proof::Range));
}

#[test]
fn a_variable_only_read_by_closures_keeps_its_proof() {
    assert_eq!(of("const v = xs.length; const g = () => v; return g();"), Some(Proof::Range));
}
