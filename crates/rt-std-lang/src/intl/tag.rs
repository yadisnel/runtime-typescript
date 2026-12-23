//! The canonical form of a language tag: `iw-latn-u-nu-latn-ca-gregory` is `he-Latn-u-ca-gregory-nu-latn` (UTS #35).

use std::collections::BTreeMap;
use std::fmt;

use rt_cldr::{Bundles, Table};

use crate::locale::is_well_formed;

/// How many aliases follow one another at most.
const LONGEST_CHAIN: usize = 8;
/// The language of the rules for any language.
const ANY: &str = "und";
/// The keys whose value is a part of a country.
const SUBDIVISIONS: [&str; 2] = ["rg", "sd"];

/// The part of a tag that says a language.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Language {
    name: String,
    script: Option<String>,
    region: Option<String>,
    variants: Vec<String>,
}

/// The region of a locale written as CLDR does (`es_MX`), or the usual one of its language.
pub(super) fn region_of(bundles: &Bundles<'_>, locale: &str) -> String {
    let parts: Vec<&str> = locale.split('_').collect();
    let (language, _) = Language::read(&parts);
    if let Some(region) = language.region {
        return region;
    }
    let likely = |key: &str| bundles.supplemental("likelySubtags")?.get(key)?.as_str();
    let usual = language.script.and_then(|script| likely(&format!("{}_{script}", language.name)));
    let usual = usual.or_else(|| likely(&language.name)).and_then(|tag| tag.rsplit('_').next());
    usual.unwrap_or("001").to_owned()
}

fn titled(text: &str) -> String {
    let (first, rest) = text.split_at(1);
    first.to_ascii_uppercase() + &rest.to_ascii_lowercase()
}

impl Language {
    /// Reads the parts from the start of `parts` and gives the others.
    fn read<'t>(parts: &'t [&'t str]) -> (Language, &'t [&'t str]) {
        let mut read = Language::default();
        for (at, part) in parts.iter().enumerate() {
            let starts_with_digit = part.starts_with(|c: char| c.is_ascii_digit());
            match part.len() {
                _ if at == 0 => read.name = part.to_ascii_lowercase(),
                4 if !starts_with_digit => read.script = Some(titled(part)),
                3 if starts_with_digit => read.region = Some((*part).to_owned()),
                2 if part.bytes().all(|b| b.is_ascii_alphabetic()) => read.region = Some(part.to_ascii_uppercase()),
                4.. => read.variants.push(part.to_ascii_lowercase()),
                _ => return (read, &parts[at..]),
            }
        }
        (read, &[])
    }

    /// With each alias replaced by what it means, and the variants in order.
    fn canonical(mut self, aliases: Table<'_>, bundles: &Bundles<'_>) -> Language {
        let replacement =
            |kind: &str, code: &str| aliases.get(kind)?.as_table()?.get(code)?.as_table()?.get("replacement")?.as_str();
        self.variants.sort_unstable();
        for _ in 0..LONGEST_CHAIN {
            let rule =
                self.language_keys().into_iter().find_map(|(key, used)| Some((replacement("language", &key)?, used)));
            let Some((meant, used)) = rule else { break };
            let before = self.clone();
            self.become_language(meant, &used);
            if self == before {
                break;
            }
        }
        if let Some(meant) = self.region.as_deref().and_then(|region| replacement("territory", region)) {
            self.region = Some(self.likely_among(meant, bundles));
        }
        if let Some(meant) = self.script.as_deref().and_then(|script| replacement("script", script)) {
            self.script = Some(meant.to_owned());
        }
        for variant in &mut self.variants {
            if let Some(meant) = replacement("variant", variant) {
                meant.clone_into(variant);
            }
        }
        self.variants.sort_unstable();
        self.variants.dedup();
        self
    }

    /// The keys of the rules that may apply, the most particular first, each with the parts it takes away.
    fn language_keys(&self) -> Vec<(String, Vec<String>)> {
        let mut keys = Vec::new();
        keys.extend(self.region.iter().map(|region| (format!("{}_{region}", self.name), vec![region.clone()])));
        for variant in &self.variants {
            keys.push((format!("{}_{variant}", self.name), vec![variant.clone()]));
        }
        keys.push((self.name.clone(), Vec::new()));
        for (at, variant) in self.variants.iter().enumerate() {
            let pairs = self.variants[at + 1..].iter();
            keys.extend(pairs.map(|other| (format!("{ANY}_{variant}_{other}"), vec![variant.clone(), other.clone()])));
        }
        keys.extend(self.variants.iter().map(|variant| (format!("{ANY}_{variant}"), vec![variant.clone()])));
        keys
    }

    /// Takes the parts `used` away and puts what `meant` says where there is nothing.
    fn become_language(&mut self, meant: &str, used: &[String]) {
        let parts: Vec<&str> = meant.split('_').collect();
        let (meant, _) = Language::read(&parts);
        self.region.take_if(|region| used.contains(region));
        self.variants.retain(|variant| !used.contains(variant));
        if meant.name != ANY {
            self.name = meant.name;
        }
        self.script = self.script.take().or(meant.script);
        self.region = self.region.take().or(meant.region);
        self.variants.extend(meant.variants);
        self.variants.sort_unstable();
    }

    /// Of the `regions` that a country became, the usual one of the language, or the first.
    fn likely_among(&self, regions: &str, bundles: &Bundles<'_>) -> String {
        let likely = |key: String| bundles.supplemental("likelySubtags")?.get(&key)?.as_str();
        let with_script = self
            .script
            .as_ref()
            .and_then(|script| likely(format!("{}_{script}", self.name)).or_else(|| likely(format!("{ANY}_{script}"))));
        let usual = with_script.or_else(|| likely(self.name.clone()));
        let usual = usual.and_then(|tag| tag.rsplit('_').next());
        let mut all = regions.split(' ');
        let first = all.clone().next().unwrap_or(regions);
        all.find(|region| Some(*region) == usual).unwrap_or(first).to_owned()
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        self.script.iter().chain(&self.region).chain(&self.variants).try_for_each(|part| write!(f, "-{part}"))
    }
}

/// A tag in its canonical form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    language: Language,
    /// The fields of the extension `u` without a key.
    attributes: Vec<String>,
    /// Its keys and values, in order; the value of `true` is empty.
    keywords: BTreeMap<String, String>,
    /// The texts of the other extensions but the one of `x`, by their letter.
    extensions: BTreeMap<char, String>,
    /// What goes after `x`.
    private: Option<String>,
}

/// Splits the parts of an extension into those before the first key and the keys with their values.
fn fields<'t>(parts: &[&'t str], is_key: impl Fn(&str) -> bool) -> (Vec<&'t str>, Vec<(&'t str, String)>) {
    let first = parts.iter().position(|part| is_key(part)).unwrap_or(parts.len());
    let (before, after) = parts.split_at(first);
    let mut keyed: Vec<(&str, Vec<&str>)> = Vec::new();
    for part in after {
        match keyed.last_mut() {
            Some((_, values)) if !is_key(part) => values.push(part),
            _ => keyed.push((part, Vec::new())),
        }
    }
    (before.to_vec(), keyed.into_iter().map(|(key, values)| (key, values.join("-"))).collect())
}

/// The value of an extension that `value` is another name of.
pub(super) fn meant_value(bundles: &Bundles<'_>, key: &str, value: String) -> String {
    let types = |bundle: &str, table: &str, name: &str| {
        bundles.supplemental(bundle)?.get(table)?.as_table()?.get(name)?.as_table()?.get(&value)?.as_str()
    };
    if SUBDIVISIONS.contains(&key) {
        let meant = || {
            let aliases = bundles.supplemental("metadata")?.get("alias")?.as_table()?.get("subdivision")?.as_table()?;
            aliases.get(&value)?.as_table()?.get("replacement")?.as_str()?.split(' ').next()
        };
        let Some(meant) = meant() else { return value };
        // A part that is now a country is written with `zzzz` after it.
        return if meant.len() < 4 { meant.to_ascii_lowercase() + "zzzz" } else { meant.to_ascii_lowercase() };
    }
    let names = bundles.supplemental("keyTypeData").and_then(|table| table.get("keyMap")?.as_table());
    let long = names.and_then(|names| names.iter().find(|(_, short)| short.as_str() == Some(key))).map(|named| named.0);
    let meant = types("keyTypeData", "bcpTypeAlias", key)
        .or_else(|| types("timezoneTypes", "bcpTypeAlias", key))
        .or_else(|| types("keyTypeData", "typeMap", long.unwrap_or(key)).filter(|meant| !meant.is_empty()));
    meant.map_or(value, str::to_owned)
}

impl Tag {
    /// The canonical form of `text`; `None` if it is not the tag of a language that ECMA-402 takes.
    #[must_use]
    pub fn canonical(bundles: &Bundles<'_>, text: &str) -> Option<Tag> {
        if !is_well_formed(text) {
            return None;
        }
        let aliases = bundles.supplemental("metadata")?.get("alias")?.as_table()?;
        let lower = text.to_ascii_lowercase();
        let parts: Vec<&str> = lower.split('-').collect();
        let (language, mut rest) = Language::read(&parts);
        let mut tag = Tag {
            language: language.canonical(aliases, bundles),
            attributes: Vec::new(),
            keywords: BTreeMap::new(),
            extensions: BTreeMap::new(),
            private: None,
        };
        while let Some((letter, after)) = rest.split_first() {
            if *letter == "x" {
                tag.private = Some(after.join("-"));
                break;
            }
            let end = after.iter().position(|part| part.len() == 1).unwrap_or(after.len());
            let (own, next) = after.split_at(end);
            rest = next;
            match *letter {
                "u" => tag.read_keywords(bundles, own),
                "t" => {
                    tag.extensions.insert('t', transformed(aliases, bundles, own));
                }
                _ => tag.extensions.extend(letter.chars().map(|letter| (letter, own.join("-")))),
            }
        }
        Some(tag)
    }

    fn read_keywords(&mut self, bundles: &Bundles<'_>, parts: &[&str]) {
        let (attributes, keywords) = fields(parts, |part| part.len() == 2);
        self.attributes = attributes.into_iter().map(str::to_owned).collect();
        self.attributes.sort_unstable();
        self.attributes.dedup();
        for (key, value) in keywords {
            // The first of two equal keys is the one that counts.
            self.keywords.entry(key.to_owned()).or_insert_with(|| {
                let value = meant_value(bundles, key, value);
                if value == "true" { String::new() } else { value }
            });
        }
    }

    /// The tag without extensions, `es-MX`.
    #[must_use]
    pub fn language_tag(&self) -> String {
        self.language.to_string()
    }

    /// The value of a key of the extension `u`: empty for `kn`.
    #[must_use]
    pub fn keyword(&self, key: &str) -> Option<&str> {
        self.keywords.get(key).map(String::as_str)
    }
}

/// The text of the extension `t`: the language that something was in and how it became this one.
fn transformed(aliases: Table<'_>, bundles: &Bundles<'_>, parts: &[&str]) -> String {
    let is_key = |part: &str| part.len() == 2 && part.ends_with(|c: char| c.is_ascii_digit());
    let (language, mut keyed) = fields(parts, is_key);
    let mut all = Vec::new();
    if !language.is_empty() {
        all.push(Language::read(&language).0.canonical(aliases, bundles).to_string().to_ascii_lowercase());
    }
    keyed.sort_by_key(|(key, _)| *key);
    for (key, value) in keyed {
        all.push(format!("{key}-{}", meant_value(bundles, key, value)));
    }
    all.join("-")
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.language.fmt(f)?;
        let keywords = || {
            let mut text = String::from("u");
            for part in self.attributes.iter().chain(self.keywords.iter().flat_map(|(key, value)| [key, value])) {
                if !part.is_empty() {
                    text = text + "-" + part;
                }
            }
            text
        };
        let has_keywords = !self.attributes.is_empty() || !self.keywords.is_empty();
        let mut all: Vec<String> = self.extensions.iter().map(|(letter, text)| format!("{letter}-{text}")).collect();
        all.extend(has_keywords.then(keywords));
        all.sort_unstable_by_key(|text| text.as_bytes()[0]);
        all.extend(self.private.iter().map(|text| format!("x-{text}")));
        all.iter().try_for_each(|text| write!(f, "-{text}"))
    }
}
