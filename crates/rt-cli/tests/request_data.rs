//! The cached functions that read the request (066 FR-005): what `rt check` says of them.

#[path = "support/library.rs"]
mod library;

use library::checked;

const SOURCE: &str = r#"import { cached, connection } from "rt:cache";
import * as cache from "rt:cache";
import type { Ctx } from "rt:http";
interface Shared { user: string }
function agent(ctx: Ctx): string {
  return ctx.headers.get("user-agent") ?? "";
}
function shown(name: string): string {
  return name.trim();
}
class Page { headers = "none" }
export function declare(ctx: Ctx<{ id: string }, Shared>, plain: Ctx, page: Page): unknown[] {
  const read = () => ctx.url.pathname;
  return [
    cached(() => ctx.params.id),
    cached(() => agent(plain)),
    cache.cached(async () => {
      await connection();
      return [1].map(() => ctx.get("user"));
    }),
    cached((name: string) => shown(name) + page.headers),
    cached(() => plain.text("the same for everyone").status),
    read(),
  ];
}
"#;

#[test]
fn what_a_cached_function_reads_of_the_request_is_reported() {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), SOURCE.to_owned())]);
    assert_eq!(codes, vec!["cache::request-data"; 4], "{shown}");
    let messages = [
        ("`ctx.headers` is of one request", "6:10"),
        ("`ctx.params` is of one request", "15:18"),
        ("`connection()` waits for a request", "18:13"),
        ("`ctx.get` is of one request", "19:28"),
    ];
    for (message, place) in messages {
        assert!(shown.contains(&format!("{message}, and this code runs in a cached function\n")), "{message}\n{shown}");
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}
