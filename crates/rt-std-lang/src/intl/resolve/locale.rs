//! The locale of a formatter: which texts it gets, and what the extension of its tag says.

use std::collections::BTreeMap;

use rt_cldr::{Bundles, Table, Value};

use crate::intl::tag::{Tag, meant_value};

/// The digits of any locale.
pub(super) const LATIN: &str = "latn";

/// The locales that a program asks for, in order, and the one it has without any of them.
#[derive(Clone, Copy, Debug)]
pub struct Locales<'l> {
    /// The canonical tags.
    pub asked: &'l [Tag],
    /// The tag of the usual one.
    pub usual: &'l str,
}

/// The tag, without extensions, of the texts that `tag` gets: its own or those of the nearest one that has it.
#[must_use]
pub fn available(bundles: &Bundles<'_>, tag: &Tag) -> Option<String> {
    let mut name = tag.language_tag();
    loop {
        if bundles.has(&name.replace('-', "_")) {
            return Some(name);
        }
        name.truncate(name.rfind('-')?);
    }
}

/// The name of the bundles of a tag.
pub(super) fn bundle_of(tag: &str) -> String {
    tag.split_once("-u-").map_or(tag, |(name, _)| name).replace('-', "_")
}

/// The locale of a formatter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Found {
    /// Its tag without extensions.
    name: String,
    /// The keys of the extension that have an effect.
    kept: BTreeMap<&'static str, String>,
    /// The tag that was asked for.
    asked: Option<Tag>,
}

impl Found {
    pub(super) fn new(bundles: &Bundles<'_>, locales: &Locales<'_>) -> Found {
        let found = locales.asked.iter().find_map(|tag| Some((available(bundles, tag)?, tag)));
        let (name, asked) = match found {
            Some((name, tag)) => (name, Some(tag.clone())),
            None => (locales.usual.to_owned(), None),
        };
        Found { name, kept: BTreeMap::new(), asked }
    }

    /// The name of its bundles.
    pub(super) fn bundle(&self) -> String {
        bundle_of(&self.name)
    }

    /// The value of a key: the one of the option, the one of the tag, or none. Values that `is_known` does not know do
    /// not count.
    pub(super) fn key(
        &mut self,
        bundles: &Bundles<'_>,
        key: &'static str,
        option: Option<String>,
        is_known: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let of_tag = self.asked.as_ref().and_then(|tag| tag.keyword(key)).filter(|value| is_known(value));
        let of_tag = of_tag.map(str::to_owned);
        let option = option.map(|value| meant_value(bundles, key, value)).filter(|value| is_known(value));
        if let Some(of_tag) = &of_tag
            && option.as_ref().is_none_or(|option| option == of_tag)
        {
            self.kept.insert(key, of_tag.clone());
        }
        option.or(of_tag)
    }

    /// `locale` of the resolved options.
    pub(super) fn tag(&self) -> String {
        let mut tag = self.name.clone();
        for (at, (key, value)) in self.kept.iter().enumerate() {
            tag += if at == 0 { "-u-" } else { "-" };
            tag += key;
            if !value.is_empty() {
                tag = tag + "-" + value;
            }
        }
        tag
    }
}

/// The numbering system of a locale: the one of the option `numberingSystem`, the one of the tag, or the usual one.
pub(super) fn numbering(bundles: &Bundles<'_>, found: &mut Found, option: Option<String>) -> String {
    let systems = numbering_systems(bundles);
    let own = found.key(bundles, "nu", option, |name| systems.contains(&name));
    own.unwrap_or_else(|| {
        let usual = bundles.open("locales", &found.bundle()).str("NumberElements/default").unwrap_or(LATIN);
        usual.to_owned()
    })
}

/// The numbering systems that have a digit for each of the ten.
#[must_use]
pub fn numbering_systems<'a>(bundles: &Bundles<'a>) -> Vec<&'a str> {
    let all = bundles.supplemental("numberingSystems").and_then(|table| table.get("numberingSystems")?.as_table());
    let has_digits = |system: Value<'_>| system.as_table()?.get("algorithmic")?.as_ints()?.iter().next();
    let all = all.into_iter().flat_map(Table::iter);
    all.filter(|(_, system)| has_digits(*system) == Some(0)).map(|(name, _)| name).collect()
}
