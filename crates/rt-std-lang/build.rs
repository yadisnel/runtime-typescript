//! Generates the names of the time zones that `Date.prototype.toString` writes (019 FR-010), from the English names of
//! CLDR: those of a zone, or those of the group of zones that it is in today, its metazone.

use std::fmt::Write as _;
use std::path::PathBuf;

use rt_cldr::{BUNDLES, Bundle, Bundles, Table, Value};

/// The keys of the name of the standard time and of that of the daylight saving time.
const KEYS: [&str; 2] = ["ls", "ld"];
/// The year at the end of the last group of a zone that is still in it.
const NEVER: &str = "9999";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let bundles = Bundles::new(BUNDLES).expect("the bundles of rt-cldr");
    let zones = Zones {
        aliases: table(bundles.supplemental("timezoneTypes"), &["typeAlias", "timezone"]),
        metazones: table(bundles.supplemental("metaZones"), &["metazoneInfo"]),
        names: bundles.open("zone", "en_US"),
    };
    let all: Vec<&str> = rt_tz::names().collect();
    let mut out = format!("static NAMES: [(&str, [Option<&str>; 2]); {}] = [\n", all.len());
    for zone in all {
        writeln!(out, "    ({zone:?}, {:?}),", KEYS.map(|key| zones.name(zone, key))).expect("a string");
    }
    out.push_str("];\n");
    let folder = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets the folder"));
    std::fs::write(folder.join("zone_names.rs"), out).expect("the names are written");
}

/// The table at `path` of a table that has to have it.
fn table<'a>(from: Option<Table<'a>>, path: &[&str]) -> Table<'a> {
    let first = from.expect("a table of CLDR");
    path.iter().fold(first, |table, key| table.get(key).and_then(Value::as_table).expect("a table of CLDR"))
}

struct Zones<'a> {
    /// The name that CLDR gives to each zone with several.
    aliases: Table<'a>,
    /// The metazones of each zone, the one of today last.
    metazones: Table<'a>,
    names: Bundle<'a>,
}

impl<'a> Zones<'a> {
    fn name(&self, zone: &str, key: &str) -> Option<&'a str> {
        // The keys of CLDR have `:` where a zone has `/`.
        let written = zone.replace('/', ":");
        let zone = match self.aliases.get(&written).and_then(Value::as_str) {
            Some(name) => name.replace('/', ":"),
            None => written,
        };
        self.of_group(&zone, key).or_else(|| {
            let last = self.metazones.get(&zone)?.as_array()?.iter().last()?.as_array()?;
            // A zone with one group for ever has no dates, and one that left its last group has none.
            if last.get(2).and_then(Value::as_str).is_some_and(|end| !end.starts_with(NEVER)) {
                return None;
            }
            let metazone = last.get(0)?.as_str()?;
            self.of_group(&format!("meta:{metazone}"), key)
        })
    }

    fn of_group(&self, group: &str, key: &str) -> Option<&'a str> {
        self.names.str(&format!("zoneStrings/{group}/{key}"))
    }
}
