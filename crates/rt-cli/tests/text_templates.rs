//! The templates of `rt:text` that `rt check` reads (025 FR-002, FR-006).

#[path = "support/library.rs"]
mod library;

use library::checked;

const SOURCE: &str = r#"import { format as shown, formatTo, StringBuilder } from "rt:text";
import * as text from "rt:text";
class Point {
  constructor(readonly x: number) {}
  get y(): number {
    return this.x;
  }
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
        ("the template asks for the argument 0, and the call gives none", "16:17"),
        ("the template asks for the argument 2, and the call gives one", "17:15"),
        ("the template asks for the argument 2, and the call gives 2", "18:9"),
        ("the last argument has no field `y`", "19:9"),
        ("the last argument has no field `name`", "20:9"),
        ("the last argument has no field `name`", "21:9"),
        ("`x` is for a number, and the argument is of type `string`", "22:9"),
        ("a brace of the template has no pair; `{{` and `}}` are a brace", "23:9"),
        ("`q` is not a specifier of a format", "24:16"),
    ];
    are_reported("text::format-args", SOURCE, &expected);
}

/// That checking `source` reports only these messages with `code`, in order and at these places.
fn are_reported(code: &str, source: &str, expected: &[(&str, &str)]) {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), source.to_owned())]);
    assert_eq!(codes, vec![code; expected.len()], "{shown}");
    let mut rest = shown.as_str();
    for (message, place) in expected {
        let start = format!("error[{code}]: {message}\n");
        let (_, after) = rest.split_once(&start).unwrap_or_else(|| panic!("no `{message}` in\n{rest}"));
        assert!(after.lines().next().is_some_and(|line| line.ends_with(&format!("src/main.ts:{place}"))), "{after}");
        rest = after;
    }
}

const TEMPLATES: &str = r#"import { Template as Shape } from "rt:text";
import * as text from "rt:text";
class Shop {
  constructor(readonly name: string) {}
  get city(): string {
    return "Vigo";
  }
}
interface Order {
  readonly customer: { readonly name: string } | null;
  readonly shop: Shop;
  readonly lines: readonly { readonly name: string; readonly price: number }[];
  readonly pairs: readonly [string, number][];
  readonly more?: string[];
  readonly open: object;
  readonly every: Iterable<number>;
}
const RIGHT = "{{ customer.name | upper }}{{#each lines}}{{name}}{{price}}{{shop.name}}{{else}}{{this}}{{/each}}{{#each pairs}}{{#each this}}{{this}}{{/each}}{{/each}}{{#each more}}{{this}}{{/each}}{{open.any.thing}}{{#each every}}{{any}}{{/each}}{{#each open}}{{any}}{{/each}}";
const KNOWN = "{{b}}";
function right(source: string, order: Order): string {
  return Shape.compile<Order>(RIGHT).render(order) + Shape.compile<{ a: 1 }>(source).render({ a: 1 });
}
function wrong(): unknown[] {
  return [
    Shape.compile<Order>("{{ client }}"),
    text.Template.compile<Order>("{{#if customer.age}}{{ total }}{{else}}{{shop.city}}{{/if}}"),
    Shape.compile<Order>("{{#each lines}}{{ this.cost }}{{ prize }}{{/each}}"),
    Shape.compile<Order>("{{#each customer}}{{name}}{{/each}}"),
    Shape.compile<{ a: string }>(`{{#each a}}{{b}}{{/each}}`),
    Shape.compile<{ a: string }>("{{#if a}}"),
    Shape.compile<{ a: string }>("\\t{{b}}"),
    Shape.compile<{ a: string }>(KNOWN),
  ];
}
export { right, wrong };
"#;

#[test]
fn a_template_is_checked_against_the_type_of_its_variables() {
    let shop = "`shop` has no field `city`: its type is `Shop`";
    let line = "`this` has no field `cost`: its type is `{ readonly name: string; readonly price: number; }`";
    let customer = "`customer` is not an array: its type is `{ readonly name: string; } | null`";
    let expected = [
        ("the variables of the template have no `client`", "25:30"),
        ("`customer` has no field `age`: its type is `{ readonly name: string; } | null`", "26:41"),
        ("the variables of the template have no `total`", "26:58"),
        (shop, "26:76"),
        (line, "27:45"),
        ("the variables of the template have no `prize`", "27:60"),
        (customer, "28:35"),
        ("`a` is not an array: its type is `string`", "29:43"),
        ("the block 'if' has no end", "30:37"),
        ("the variables of the template have no `b`", "31:34"),
        ("the variables of the template have no `b`", "32:34"),
    ];
    are_reported("text::template-var", TEMPLATES, &expected);
}

#[test]
fn the_groups_of_a_pattern_have_their_types() {
    let source = r#"import { re } from "rt:text";
const DATE = re`(?<year>\d{4})-(?<month>\d{2})(?:-(?<day>\d{2}))?`;
export function parts(text: string): string[] {
  const found = DATE.captures(text);
  const match = DATE.find(text);
  return found === null || match === null ? [] : [found.year, match.groups.month, found.day ?? "", found.hour];
}
export const wrong = re`(?<year>\d{4}`;
"#;
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), source.to_owned())]);
    assert_eq!(codes.len(), 2, "{shown}");
    assert!(
        shown.contains("'hour' does not exist on type '{ year: string; month: string; day: string | undefined; }'"),
        "{shown}"
    );
    assert!(shown.contains("')' expected"), "{shown}");
}
