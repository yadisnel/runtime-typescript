//! The assertions between types that overlap without fitting either way (007 FR-002): the official compiler takes them,
//! so what is left of them is the strict rule on casts that nothing checks at run time.

use rtc_types::{File, check};

const DECLARED: &str = r#"
enum Phase { None = "", Time = "time" }
interface Skin { id: string }
interface Settings { skins: Skin[]; mode: { value: Phase } }
interface Foo { a: string; b: string; c?: string }
class P { private x = 1; y = 2 }
declare const o1: { k?: string };
declare const fn1: { (x: string): void; k: string };
declare const u1: { k: "a" | "b" };
"#;

const OVERLAPS: [&str; 9] = [
    r#"{ skins: [], mode: { value: "" } } as Settings"#,
    r#"{ a: "x", c: "y" } as Foo"#,
    "{ y: 1 } as P",
    r#"[1, "a"] as (string | boolean)[]"#,
    r#"[{ a: "x", c: "y" }] as Foo[]"#,
    "o1 as { k: string }",
    r#"{ k: "a" } as typeof fn1"#,
    r#"u1 as { k: "b" | "c" }"#,
    "<T extends unknown>() => o1 as T",
];

#[test]
fn an_assertion_between_types_that_overlap_only_breaks_the_strict_rule_on_casts() {
    for assertion in OVERLAPS {
        let text = format!("{DECLARED}export const value = {assertion};\n");
        let found = check(&[File { name: "main.ts", text: &text }]).diagnostics;
        let codes: Vec<&str> = found.iter().map(|d| d.code).collect();
        assert_eq!(codes, ["strict::unchecked-cast"], "{assertion}");
    }
}
