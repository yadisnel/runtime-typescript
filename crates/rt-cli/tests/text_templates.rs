//! The templates of `rt:text` that `rt check` reads (025 FR-002).

#[path = "support/library.rs"]
mod library;

use library::checked;

const SOURCE: &str = r#"import { format as shown, formatTo, StringBuilder } from "rt:text";
import * as text from "rt:text";
class Point {
  constructor(readonly x: number) {}
}
const FIELD = "{y}";
function right(template: string, all: number[], one: string | number, open: object): string {
  const out = new StringBuilder();
  formatTo(out, "{} {x:.2}", 1, new Point(1));
  return shown("{} {:x} {{}}", ...all) + shown(template) + shown("{:x}", one) + shown("{name}", open) + shown(`{:?}`, "a");
}
function wrong(out: StringBuilder, name: string): string {
  formatTo(out, "{}");
  text.format("{2}", 1);
  shown("{} {} {}", 1, 2);
  shown(FIELD, new Point(1));
  shown("{name}", 1);
  shown("{name}");
  shown("{:x}", name);
  shown("{", 1);
  return shown("{:q}", 1);
}
export { right, wrong };
"#;

#[test]
fn a_template_of_format_is_checked_against_the_arguments_of_its_call() {
    let expected = [
        ("the template asks for the argument 0, and the call gives none", "13:17"),
        ("the template asks for the argument 2, and the call gives one", "14:15"),
        ("the template asks for the argument 2, and the call gives 2", "15:9"),
        ("the last argument has no field `y`", "16:9"),
        ("the last argument has no field `name`", "17:9"),
        ("the last argument has no field `name`", "18:9"),
        ("`x` is for a number, and the argument is of type `string`", "19:9"),
        ("a brace of the template has no pair; `{{` and `}}` are a brace", "20:9"),
        ("`q` is not a specifier of a format", "21:16"),
    ];
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), SOURCE.to_owned())]);
    assert_eq!(codes, ["text::format-args"; 9], "{shown}");
    let mut rest = shown.as_str();
    for (message, place) in expected {
        let start = format!("error[text::format-args]: {message}\n");
        let (_, after) = rest.split_once(&start).unwrap_or_else(|| panic!("no `{message}` in\n{rest}"));
        assert!(after.lines().next().is_some_and(|line| line.ends_with(&format!("src/main.ts:{place}"))), "{after}");
        rest = after;
    }
}
