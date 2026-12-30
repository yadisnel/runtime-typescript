//! The literals that widen in what is inferred from a value with several branches (007 FR-002), as in the official
//! compiler: one that a branch has by its declared type stays, also when another branch writes it.

use rtc_types::{File, check};

const DECLARED: &str = r#"
type Overlap = "skip" | "queue" | "allow";
interface Options { overlap?: Overlap; other: Overlap; size?: 1 | 2; is: boolean }
declare function take(policy: { readonly overlap: Overlap }): void;
declare function sized(policy: { readonly size: 1 | 2 }): void;
"#;

/// The codes of the errors of a function with `body`.
fn codes(body: &str) -> Vec<&'static str> {
    let text = format!("{DECLARED}export function f(options: Options): void {{ {body} }}\n");
    check(&[File { name: "main.ts", text: &text }]).diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn a_literal_that_a_branch_declares_stays() {
    for body in [
        r#"const policy = { overlap: options.overlap ?? "skip" }; take(policy);"#,
        r#"const policy = { overlap: options.other || "skip" }; take(policy);"#,
        r#"const policy = { overlap: options.is ? options.other : "skip" }; take(policy);"#,
        r#"const policy = { overlap: options.is ? "skip" : (options.overlap ?? "queue") }; take(policy);"#,
        r#"let overlap = options.overlap ?? "skip"; overlap = "queue"; take({ overlap });"#,
        "const policy = { size: options.size ?? 1 }; sized(policy);",
    ] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn a_literal_that_only_the_value_writes_widens() {
    for body in [
        r#"const policy = { overlap: options.overlap ?? "other" }; take(policy);"#,
        r#"const policy = { overlap: options.is ? "queue" : "skip" }; take(policy);"#,
        "const policy = { size: options.is ? 1 : 2 }; sized(policy);",
    ] {
        assert_eq!(codes(body), ["type::not-assignable"], "{body}");
    }
}
