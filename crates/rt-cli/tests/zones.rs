//! The time zones that a program names: what `rt check` says of them.

#[path = "support/library.rs"]
mod library;

use library::{check, checked};

const SOURCE: &str = r#"import { TimeZone, Timestamp, ZonedDateTime } from "rt:time";
import * as time from "rt:time";
const KNOWN = "Europe/Nowhere";
class Other {
  withZone(zone: string): string {
    return zone;
  }
}
export function read(at: Timestamp, text: string, either: "UTC" | "Mars/Base"): unknown[] {
  return [
    TimeZone.of("Europe/Madird"),
    time.TimeZone.of("Europe/Madrid"),
    at.toZoned(KNOWN),
    at.toZoned(either),
    at.toZoned(TimeZone.UTC),
    at.toZoned(text),
    ZonedDateTime.parse("2026-01-01T00:00:00[Mars/Base]"),
    ZonedDateTime.parse("2026-01-01T00:00:00[!UTC]"),
    TimeZone.of("asia/tokyo"),
    new Other().withZone("mine"),
  ];
}
"#;

#[test]
fn a_zone_that_does_not_exist_is_reported_where_it_is_written() {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), SOURCE.to_owned())]);
    assert_eq!(codes, vec!["time::unknown-zone"; 4], "{shown}");
    let messages =
        [("Europe/Madird", "11:17"), ("Europe/Nowhere", "13:16"), ("Mars/Base", "14:16"), ("Mars/Base", "17:25")];
    for (zone, place) in messages {
        assert!(shown.contains(&format!("`{zone}` is not a time zone of the IANA database\n")), "{zone}\n{shown}");
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}

#[test]
fn a_text_of_json_may_name_any_zone() {
    let kept = |call: &str| {
        let text = format!(
            "import {{ json }} from \"rt:json\";\nimport type {{ Timestamp, ZonedDateTime }} from \"rt:time\";\n\
             export function read<T>(text: string): unknown {{\n  return {call}(text);\n}}\n"
        );
        rt_project::zones::named(&check(&[("src/main.ts".to_owned(), text)]).checked)
    };
    assert_eq!(kept("json.parse<{ at: Timestamp }>"), Some(std::collections::BTreeSet::new()));
    for any in ["json.parse<{ at: ZonedDateTime[] }>", "json.tryParse<ZonedDateTime | null>", "json.parse<T>"] {
        assert_eq!(kept(any), None, "{any}");
    }
}

#[test]
fn a_zone_written_in_lower_case_keeps_its_name() {
    let text = "import { TimeZone } from \"rt:time\";\nexport const zone = TimeZone.of(\"asia/tokyo\");\n";
    let named = rt_project::zones::named(&check(&[("src/main.ts".to_owned(), text.to_owned())]).checked);
    assert_eq!(named, Some(std::collections::BTreeSet::from(["Asia/Tokyo".to_owned()])));
}
