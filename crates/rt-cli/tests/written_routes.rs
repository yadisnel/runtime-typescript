//! The routes that a program writes with `route` and `router`: what `rt check` says of their patterns, and the types that
//! their parameters have.

#[path = "support/library.rs"]
mod library;

use library::checked;

const WRONG: &str = r#"import { route, router } from "rt:http";
import * as http from "rt:http";
const HOME = "home";
const of = (pattern: string) => route(pattern, {});
export const app = router([
  route("/users/:id", { GET: (ctx) => ctx.text(ctx.params.id) }),
  route("/users/:name", { GET: (ctx) => ctx.text(ctx.params.name) }),
  http.route(HOME, {}),
  route("/a//b", {}),
  route<{ user: string }>("/teams/:id", {}),
  route<{ path: string }>("/files/*path", {}),
  route<{ id: Date }>("/days/:id", {}),
  route<{ id: i64; path: string[] }>("/right/:id/*path", {
    GET: (ctx) => ctx.json([ctx.params.id + 1, ctx.params.path.length]),
  }),
  of("nothing known"),
]);
"#;

const TYPES: &str = r#"import { route } from "rt:http";
export const all = [
  route("/users/:id", { GET: (ctx) => ctx.text(ctx.params.name) }),
  route("/files/*path", { GET: (ctx) => ctx.text(ctx.params.path) }),
  route("/about", { GET: () => "no answer" }),
];
"#;

fn main_of(text: &str) -> Vec<(String, String)> {
    vec![("src/main.ts".to_owned(), text.to_owned())]
}

#[test]
fn a_wrong_route_is_reported_where_it_is_written() {
    let (mut codes, shown) = checked(&main_of(WRONG));
    codes.sort_unstable();
    let expected = [
        "route::duplicate",
        "route::parameter",
        "route::parameter",
        "route::parameter",
        "route::pattern",
        "route::pattern",
    ];
    assert_eq!(codes, expected, "{shown}");
    let messages = [
        ("`/users/:id` and `/users/:name` are the same route", "7:9"),
        ("`home` is not the pattern of a route: it does not begin with `/`", "8:14"),
        ("`/a//b` is not the pattern of a route: it has an empty segment", "9:9"),
        ("the pattern of the route has no parameter `user`", "10:8"),
        ("`path` takes all the segments that are left, so its type is a list, such as `string[]`", "11:8"),
        ("`id` of the path is a `Date`, which no text gives", "12:8"),
    ];
    for (message, place) in messages {
        assert!(shown.contains(&format!("{message}\n")), "{message}\n{shown}");
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}

#[test]
fn the_parameters_have_the_types_of_their_pattern() {
    let (codes, shown) = checked(&main_of(TYPES));
    assert_eq!(codes.len(), 3, "{shown}");
    for place in ["3:59", "4:50", "5:21"] {
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}
