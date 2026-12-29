//! The texts of `Duration.parse` that `rt check` refuses (028 FR-006).

#[path = "support/library.rs"]
mod library;

use library::checked;

const SOURCE: &str = r#"import { Duration as Time } from "rt:time";
import * as time from "rt:time";
const KNOWN = "1x";
class Duration {
  static parse(text: string): string {
    return text;
  }
}
export function read(text: string): unknown[] {
  return [
    Time.parse("10 m"),
    time.Duration.parse(`9999999d`),
    Time.parse(KNOWN),
    Time.parse(text),
    Time.parse("1h30m"),
    Duration.parse("10 m"),
  ];
}
"#;

#[test]
fn a_text_that_is_no_duration_is_reported_where_it_is_written() {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), SOURCE.to_owned())]);
    assert_eq!(codes, vec!["time::bad-duration"; 3], "{shown}");
    let messages = [
        ("`10 m` is not a duration", "11:16"),
        ("`9999999d` does not fit in 64 bits of nanoseconds", "12:25"),
        ("`1x` is not a duration", "13:16"),
    ];
    for (message, place) in messages {
        assert!(shown.contains(&format!("{message}\n")), "no `{message}` in\n{shown}");
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}
