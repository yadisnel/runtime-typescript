//! The schedules that a program writes (044 FR-019): what `rt check` says of them and of their zones, and the zones that
//! the executable keeps for them.

#[path = "support/library.rs"]
mod library;

use library::{check, checked};

const SOURCE: &str = r#"import { schedule } from "rt:http";
import * as http from "rt:http";
const NIGHTLY = "0 3 * *";
const run = async () => {};
export function declare(cron: string): void {
  schedule("a", "61 * * * *", run);
  schedule("b", NIGHTLY, run);
  http.schedule("c", "0 0 * * FUN", run, { retries: 2 });
  schedule("d", cron, run);
  schedule("e", "@daily", run, { timezone: "Europe/Madird" });
  schedule("f", "*/15 8-18 * JAN,JUL MON-FRI", run, { timezone: "Europe/Madrid" });
}
"#;

fn file(text: &str) -> Vec<(String, String)> {
    vec![("src/main.ts".to_owned(), text.to_owned())]
}

#[test]
fn a_text_that_is_no_schedule_is_reported_where_it_is_written() {
    let (mut codes, shown) = checked(&file(SOURCE));
    codes.sort_unstable();
    assert_eq!(codes, ["job::bad-cron", "job::bad-cron", "job::bad-cron", "time::unknown-zone"], "{shown}");
    let messages = [
        ("`61 * * * *` is not a cron schedule: the minute field does not take \"61\"", "6:17"),
        ("`0 3 * *` is not a cron schedule: a cron schedule has five fields, not 4", "7:17"),
        ("`0 0 * * FUN` is not a cron schedule: the day of the week field does not take \"FUN\"", "8:22"),
        ("`Europe/Madird` is not a time zone of the IANA database", "10:44"),
    ];
    for (message, place) in messages {
        assert!(shown.contains(&format!("{message}\n")), "{message}\n{shown}");
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}

/// The zones that the executable of a program with this call keeps, or nothing for all of them.
fn kept(call: &str) -> Option<Vec<String>> {
    let text = format!(
        "import {{ schedule }} from \"rt:http\";\nconst run = async () => {{}};\n\
         export function declare(zone: string, options: {{ timezone?: string }}): unknown {{\n  return {call};\n}}\n"
    );
    let named = rt_project::zones::named(&check(&file(&text)).checked)?;
    Some(named.into_iter().collect())
}

#[test]
fn the_executable_keeps_the_zones_of_its_schedules() {
    assert_eq!(kept(r#"schedule("a", "@daily", run)"#), Some(vec![]));
    let madrid = Some(vec!["Europe/Madrid".to_owned()]);
    assert_eq!(kept(r#"schedule("a", "@daily", run, { retries: 1, timezone: "Europe/Madrid" })"#), madrid);
    for unknown in [
        r#"schedule("a", "@daily", run, { timezone: zone })"#,
        r#"schedule("a", "@daily", run, options)"#,
        r#"schedule("a", "@daily", run, { ...options })"#,
        "schedule",
    ] {
        assert_eq!(kept(unknown), None, "{unknown}");
    }
}
