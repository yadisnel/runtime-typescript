//! A variable of a union holds the member that an object literal is after it is assigned one (007 FR-003), as in the
//! official compiler.

use rtc_types::{File, check};

const DECLARED: &str = r#"
interface User { name: string }
type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number };
"#;

/// The codes of the errors of a function with `body`.
fn codes(body: &str) -> Vec<&'static str> {
    let text = format!("{DECLARED}export function f(given: User | null) {{ {body} }}\n");
    check(&[File { name: "main.ts", text: &text }]).diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn an_object_literal_leaves_the_member_of_the_union_that_it_is() {
    for body in [
        r#"let user = given; if (user === null) { user = { name: "x" }; } return user.name;"#,
        r#"let user = given; if (!user) { user = { name: "x" }; } return user.name;"#,
        r#"let user: User | undefined = undefined; user = { name: "x" }; return user.name;"#,
        r#"let user: User | number; user = { name: "x" }; return user.name;"#,
        r#"let user: User | null = { name: "x" }; return user.name;"#,
        r#"let user: User | null = null; user = ({ name: "x" }); return user.name;"#,
        r#"let shape: Shape; shape = { kind: "circle", radius: 1 }; return shape.radius;"#,
    ] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn a_later_assignment_takes_the_member_away() {
    let body = r#"let user: User | null = null; user = { name: "x" }; user = given; return user.name;"#;
    assert_eq!(codes(body), ["type::possibly-null"]);
}

#[test]
fn an_object_literal_that_does_not_fit_leaves_the_declared_type() {
    let body = "let user: User | null = null; user = { name: 1 }; return user.name;";
    assert_eq!(codes(body), ["type::not-assignable", "type::possibly-null"]);
}
