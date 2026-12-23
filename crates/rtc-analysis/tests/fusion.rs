//! The chains of `map` and `filter` that run as one loop (019 T040, `contracts/inlining.md`).

use rtc_analysis::parallel::Here;
use rtc_analysis::{Options, analyze};

mod support;

use support::program;

/// What is declared before the expression of every case.
const BEFORE: &str = concat!(
    "interface Item { n: number; s: string; list: number[] }\n",
    "class Read { get late(): number { return 1; } }\n",
    "let count = 0;\n",
    "function half(n: number): number { if (n < 0) { throw new RangeError(\"n\"); } return n / 2; }\n",
    "export const read = new Read();\n",
);

/// How many calls each chain has in a function that returns `expr`, which may read `xs`, `items` and `f`.
fn chains(expr: &str) -> Vec<usize> {
    let params = "xs: number[], items: Item[], f: (n: number) => number";
    let text = format!("{BEFORE}export function run({params}): unknown {{ return {expr}; }}\n");
    let program = program(&[("main.ts", &text)]);
    let options = Options { handlers: vec![(0, "run".to_owned())], ..Options::default() };
    analyze(&program, &options, &Here).chains.into_values().collect()
}

#[test]
fn calls_whose_functions_only_compute_are_one_chain() {
    for (expr, expected) in [
        ("xs.map((n) => n + 1).filter((n) => n > 2)", vec![2]),
        ("xs.filter((n, i) => i > 0 && n > 2).map((n) => -n)", vec![2]),
        ("items.map((o) => ({ n: o.n, t: `#${o.s}` })).filter(function (o) { return !(o.n === 1); })", vec![2]),
        ("items.filter((o) => { if (o.n > 1) { return true; } return false; }).map((o) => [o.n, count])", vec![2]),
        ("xs.map((n) => { const m = n * 2; ; m; { return m; } }).map((n) => n satisfies number)", vec![2]),
        // One of them may throw.
        ("xs.map((n) => half(n)).filter((n) => n > 2)", vec![2]),
        ("xs.map((n) => n + 1).filter((n) => half(n) > 2)", vec![2]),
    ] {
        assert_eq!(chains(expr), expected, "{expr}");
    }
}

#[test]
fn every_call_of_a_longer_chain_ends_one() {
    // A shorter chain is of use only when the longer one is not made.
    assert_eq!(chains("xs.map((n) => n + 1).filter((n) => n > 2).map((n) => n * 2)"), [2, 3]);
    assert_eq!(chains("xs.map((n) => half(n)).map((n) => half(n)).map((n) => n * 2)"), [2]);
}

#[test]
fn calls_whose_order_is_seen_are_not_a_chain() {
    for expr in [
        "xs.map((n) => n + 1)",
        "xs.map((n) => n + 1).slice(1)",
        "xs.slice(1).filter((n) => n > 1)",
        "xs.map(f).filter((n) => n > 2)",
        "xs.map((n) => half(n)).filter((n) => half(n) > 2)",
        "xs.map((n) => { count += n; return n; }).filter((n) => n > 2)",
        "xs.map((n, i, all) => all.length + n + i).filter((n) => n > 2)",
        "xs.map((n) => n + 1).filter((n, i, all) => all.length > i + n)",
        "items.map((o) => { o.n = 1; return o; }).filter((o) => o.n > 2)",
        "items.map((o) => { o.list.push(1); return o; }).filter((o) => o.n > 2)",
        "[read].map((o) => o.late + half(1)).filter((n) => half(n) > 1)",
        "[1n].map((n) => 1n / n).filter((n) => 2n / n > 1n)",
        "xs.map((n) => { while (n > 3) { } return n; }).filter((n) => { for (;;) { if (n > 1) { return true; } } })",
        "xs.map(async (n) => n).filter((p) => p !== undefined)",
        "xs.map((...n) => n.length).filter((n) => n > 1)",
        "items.map(({ n }) => half(n)).filter((n) => half(n) > 1)",
    ] {
        let expected: [usize; 0] = [];
        assert_eq!(chains(expr), expected, "{expr}");
    }
}
