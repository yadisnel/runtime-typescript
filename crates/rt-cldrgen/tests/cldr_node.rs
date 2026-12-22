//! The bundles against the pinned Node: names and symbols of every locale that Node has.
#![cfg(target_os = "linux")]

use std::process::Command;

use rt_cldr::{BUNDLES, Bundles, Value};

/// For each locale, a line with its answers separated by tabs.
const PROGRAM: &str = r"
const out = [];
// ICU has names that are no language tag, `no_NO_NY`.
const isTag = name => { try { return new Intl.Locale(name).toString() === name; } catch { return false; } };
for (const tag of require('fs').readFileSync(0, 'utf8').trim().split('\n')) {
  // Node answers in English for a locale that a formatter does not have.
  if (!isTag(tag) || [Intl.DisplayNames, Intl.NumberFormat].some(of => of.supportedLocalesOf(tag).length === 0)) continue;
  const names = (type, codes, style) => {
    const of = new Intl.DisplayNames(tag, { type, style, fallback: 'none' });
    return codes.map(code => of.of(code) ?? '');
  };
  const parts = new Intl.NumberFormat(tag, { minimumFractionDigits: 1, useGrouping: false }).formatToParts(1.5);
  const day = new Intl.DateTimeFormat(tag, { weekday: 'long', timeZone: 'UTC', calendar: 'gregory' });
  out.push([
    tag,
    ...names('region', ['ES', 'US', 'JP', 'BR'], 'long'),
    ...names('language', ['es', 'en', 'ja', 'pt'], 'long'),
    ...names('script', ['Latn', 'Cyrl'], 'long'),
    ...names('currency', ['EUR', 'USD', 'JPY'], 'long'),
    ...['EUR', 'USD', 'JPY'].map(currency => new Intl.NumberFormat(tag, { style: 'currency', currency })
      .formatToParts(1).find(part => part.type === 'currency').value),
    parts.find(part => part.type === 'decimal').value,
    day.format(new Date('2026-12-21T00:00:00Z')),
  ].join('\t'));
}
process.stdout.write(out.join('\n'));
";

fn answers(all: &Bundles<'_>, locale: &str) -> Vec<String> {
    let [locales, region, lang, curr] =
        ["locales", "region", "lang", "curr"].map(|c| all.open(c, locale));
    let mut out = Vec::new();
    out.extend(["ES", "US", "JP", "BR"].map(|code| region.str(&format!("Countries/{code}"))));
    out.extend(["es", "en", "ja", "pt"].map(|code| lang.str(&format!("Languages/{code}"))));
    out.extend(["Latn", "Cyrl"].map(|code| {
        lang.str(&format!("Scripts%stand-alone/{code}"))
            .or_else(|| lang.str(&format!("Scripts/{code}")))
    }));
    for at in [1, 0] {
        // The root names a currency by its code, which Node takes as no name.
        let name = |code| {
            curr.str(&format!("Currencies/{code}/{at}")).filter(|name| at == 0 || *name != code)
        };
        out.extend(["EUR", "USD", "JPY"].map(name));
    }
    let digits = locales.str("NumberElements/default").unwrap_or("latn");
    out.push(locales.str(&format!("NumberElements/{digits}/symbols/decimal")));
    let days =
        ["stand-alone", "format"].map(|form| format!("calendar/gregorian/dayNames/{form}/wide"));
    let days = days.iter().find_map(|path| locales.get(path)).and_then(Value::as_array);
    out.push(days.and_then(|days| days.get(1)?.as_str()));
    out.into_iter().map(|answer| answer.unwrap_or_default().to_owned()).collect()
}

#[test]
fn names_and_symbols_are_those_of_node() {
    let all = Bundles::new(BUNDLES).unwrap();
    let tags: Vec<String> = all.locales().iter().map(|name| name.replace('_', "-")).collect();
    let file = std::env::temp_dir().join(format!("rt-cldr-node-{}.txt", std::process::id()));
    std::fs::write(&file, tags.join("\n")).unwrap();
    let node = std::env::var("RT_NODE").expect("RT_NODE, the pinned Node");
    let stdin = std::fs::File::open(&file).unwrap();
    let out = Command::new(node).args(["-e", PROGRAM]).stdin(stdin).output().unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(said.lines().count() > 700, "{} locales", said.lines().count());
    // ICU has no currencies of its own for this locale and takes those of `sr_ME`, which are in the Latin alphabet.
    for line in said.lines().filter(|line| !line.starts_with("sr-Cyrl-ME")) {
        let (tag, theirs) = line.split_once('\t').unwrap();
        assert_eq!(
            answers(&all, &tag.replace('-', "_")),
            theirs.split('\t').collect::<Vec<_>>(),
            "{tag}"
        );
    }
}
