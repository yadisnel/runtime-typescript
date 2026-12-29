//! Generates the names of the months and of the days of the week that the patterns of `rt:time` write (028 FR-005), from
//! the Gregorian calendar of CLDR. A locale with the names of the one it inherits from is left out.

use std::fmt::Write as _;
use std::path::PathBuf;

use rt_cldr::{BUNDLES, Bundles};

const MONTHS: &str = "calendar/gregorian/monthNames/format/wide";
const DAYS: &str = "calendar/gregorian/dayNames/format/abbreviated";
/// The places of the days in CLDR, where the week starts on Sunday, from Monday on.
const WEEK: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let bundles = Bundles::new(BUNDLES).expect("the bundles of rt-cldr");
    let mut locales = bundles.locales();
    locales.push("root");
    locales.sort_unstable();
    let mut rows = String::new();
    let mut count = 0;
    for locale in locales {
        let own = names(&bundles, locale);
        let parent = bundles.chain(locale).get(1).map(|parent| names(&bundles, parent));
        if parent.as_ref() != Some(&own) {
            writeln!(rows, "    ({locale:?}, {own:?}),").expect("a string");
            count += 1;
        }
    }
    let mut parents = String::new();
    let mut said = 0;
    for locale in bundles.locales() {
        let chain = bundles.chain(locale);
        let parent = chain.get(1).map_or("root", |parent| parent);
        // The others have the parent that their name says.
        if locale.rsplit_once('_').is_some_and(|(named, _)| named != parent) {
            writeln!(parents, "    ({locale:?}, {parent:?}),").expect("a string");
            said += 1;
        }
    }
    let out = format!(
        "static NAMES: [(&str, [&str; 19]); {count}] = [\n{rows}];\n\
         static PARENTS: [(&str, &str); {said}] = [\n{parents}];\n"
    );
    let folder = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets the folder"));
    std::fs::write(folder.join("names.rs"), out).expect("the names are written");
}

/// The twelve months and the seven days of a locale.
fn names<'a>(bundles: &Bundles<'a>, locale: &str) -> Vec<&'a str> {
    let bundle = bundles.open("locales", locale);
    let months = (0..12).map(|month| format!("{MONTHS}/{month}"));
    let days = WEEK.map(|day| format!("{DAYS}/{day}"));
    months.chain(days).map(|path| bundle.str(&path).expect("a name of CLDR")).collect()
}
