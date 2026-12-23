//! The options that the constructors of `Intl` take and what `resolvedOptions` gives, against Node.

use std::collections::BTreeSet;

use rt_cldr::{BUNDLES, Bundles};
use rt_std_lang::intl::number::{Number, joined};
use rt_std_lang::intl::resolve::{InvalidOptions, Locales, Options, number_format, number_options};
use rt_std_lang::intl::tag::Tag;

/// The options of `name=value|name=value`.
fn options(text: &str) -> Options {
    let mut options = Options::default();
    for (name, value) in text.split('|').filter_map(|pair| pair.split_once('=')) {
        options.put(name, value);
    }
    options
}

fn tags(bundles: &Bundles<'_>, text: &str) -> Vec<Tag> {
    text.split(' ').map(|tag| Tag::canonical(bundles, tag).unwrap()).collect()
}

fn answer(resolved: &Result<Options, InvalidOptions>) -> String {
    match resolved {
        Ok(resolved) => resolved.to_string().replace('\u{1f}', "=").replace('\u{1e}', "|"),
        Err(InvalidOptions::Range(_)) => "!RangeError|".to_owned(),
        Err(InvalidOptions::Type(_)) => "!TypeError|".to_owned(),
    }
}

#[test]
fn the_options_of_numbers_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("number-options.tsv").lines() {
        let [locales, asked, expected, value, text] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("five fields: {line}")
        };
        let asked_tags = tags(&bundles, locales);
        let resolved = number_options(&bundles, &Locales { asked: &asked_tags, usual: "en-US" }, &options(asked));
        let given = answer(&resolved);
        let shown = resolved.map(|resolved| {
            let format = number_format(&bundles, &Options::parse(&resolved.to_string()));
            joined(&format.parts(&Number::from(value.parse::<f64>().unwrap())))
        });
        if given.strip_suffix('|') != Some(expected) || shown.as_deref().unwrap_or_default() != text {
            wrong.push(format!("{line}\n    gives\t{given}\t{shown:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_locales_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let of_node: BTreeSet<String> = include_str!("available.txt").lines().map(str::to_owned).collect();
    let own: BTreeSet<String> = bundles.all_names().iter().map(|name| name.replace('_', "-")).collect();
    let canonical = |name: &String| Tag::canonical(&bundles, name).is_some_and(|tag| tag.to_string() == *name);
    let more: Vec<_> = own.difference(&of_node).filter(|name| canonical(name)).collect();
    let less: Vec<_> = of_node.difference(&own).collect();
    // Node has some of the texts of the first ones, not those of numbers, and takes `nb-NO` for `nb`.
    assert_eq!(more, ["lag", "lag-TZ", "lkt", "lkt-US", "mgo", "mgo-CM", "nb-NO", "nb-SJ", "za", "za-CN"]);
    // Kurdish of Iraq has no texts in its script. Node gives those of no language, and here they are those of `ku`.
    assert_eq!(less, ["ku-IQ"]);
}
