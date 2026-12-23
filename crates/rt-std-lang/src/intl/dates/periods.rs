//! The parts of a day of a language: `de la madrugada`, `de la tarde`.

use std::iter::successors;

use rt_cldr::{Bundles, Table};

#[derive(Clone, Copy, Debug)]
pub(super) struct Periods<'a>(Table<'a>);

fn hour(text: &str) -> Option<u32> {
    text.split(':').next()?.parse().ok()
}

impl<'a> Periods<'a> {
    /// Those of a locale written as CLDR does, or of its language.
    pub(super) fn new(bundles: &Bundles<'a>, locale: &str) -> Option<Periods<'a>> {
        let all = bundles.supplemental("dayPeriods")?;
        let (sets, rules) = (all.get("locales")?.as_table()?, all.get("rules")?.as_table()?);
        let set = successors(Some(locale), |locale| Some(locale.rsplit_once('_')?.0))
            .find_map(|locale| sets.get(locale)?.as_str())?;
        Some(Periods(rules.get(set)?.as_table()?))
    }

    /// The names of the part of the day at an hour, the most particular first. `is_sharp` says that the minutes and the
    /// seconds are 0. Midnight has none: it could be the one that starts the day or the one that ends it.
    pub(super) fn at(self, at: u32, is_sharp: bool) -> impl Iterator<Item = &'a str> {
        let rules = self.0;
        let bound = move |name: &str, key: &str| hour(rules.get(name)?.as_table()?.get(key)?.as_str()?);
        let exact = Some("noon").filter(|name| is_sharp && bound(name, "at") == Some(at));
        let within = rules.iter().map(|(name, _)| name).find(|name| {
            let (Some(from), Some(before)) = (bound(name, "from"), bound(name, "before")) else { return false };
            if from < before { (from..before).contains(&at) } else { at >= from || at < before }
        });
        exact.into_iter().chain(within)
    }
}
