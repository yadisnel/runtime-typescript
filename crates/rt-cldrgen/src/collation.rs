//! The tables of `rt-collation`: the root from ICU's `FractionalUCA.txt` and the Unicode Character Database, and the
//! tailorings of the locales from ICU's collation bundles.

use std::collections::BTreeSet;

use rt_collation::{Ce, FIRST_UNASSIGNED, LocaleTables, Reordering, Root, Tables, TailoringData};

use crate::builder::Builder;
use crate::locales::IcuCollations;
use crate::parse;
use crate::root_elements::RootElements;
use crate::source::Source;

/// The prefix of the types that only other rules import; no locale offers them.
const PRIVATE: &str = "private-";

/// The first primary of the Han group: that of the root's script marker `FDD1 x` whose `x` is an
/// ideograph (ICU's `[last regular]`).
#[must_use]
pub fn han_first_primary(t: &Tables) -> Option<u32> {
    let ideograph = |cp: u32| t.han.place(cp).is_some();
    t.contractions
        .iter()
        .find(|(cps, _, _)| cps.len() == 2 && cps[0] == 0xFDD1 && ideograph(cps[1]))
        .map(|(_, start, _)| t.ces[*start as usize].primary)
}

/// The tables of the root and its elements that are no string's (the `FDD0 …` lines), from the files of the Unicode
/// Character Database and of ICU's data.
///
/// # Errors
///
/// When a file is missing or a line does not read.
pub fn root(ucd: &dyn Source, icu: &dyn Source) -> Result<(Tables, Vec<Ce>), String> {
    let mut t = Tables::default();
    let err = |e: parse::ParseError| e.0;
    parse::unicode_data(&ucd.read("UnicodeData.txt")?, &mut t).map_err(err)?;
    let homeless =
        parse::fractional_uca(&icu.read("data/unidata/FractionalUCA.txt")?, &mut t).map_err(err)?;
    let (scripts, aliases) = (ucd.read("Scripts.txt")?, ucd.read("PropertyValueAliases.txt")?);
    parse::groups(&scripts, &aliases, FIRST_UNASSIGNED, &mut t).map_err(err)?;
    Ok((t, homeless))
}

/// The tailorings of every locale, built over the `root` and its elements without a string. The root's own `standard`
/// collation is the root itself and has none.
///
/// # Errors
///
/// When the rules of a locale do not read or do not build.
pub fn tailorings(
    icu: &IcuCollations,
    (tables, homeless): (Tables, &[Ce]),
) -> Result<LocaleTables, String> {
    let elements = RootElements::new(&tables, homeless);
    let han = han_first_primary(&tables).ok_or("no Han script marker in the root")?;
    let variable_top = tables.variable_top;
    let base = Root::new(tables);
    let mut built = BTreeSet::from([("root".to_owned(), "standard".to_owned())]);
    let mut tailorings = Vec::new();
    for id in icu.accepted() {
        let resolved = icu.resolve(&id);
        let key = (resolved.locale, resolved.collation);
        if key.1.starts_with(PRIVATE) || !built.insert(key.clone()) {
            continue;
        }
        let at = |e: String| format!("{} {}: {e}", key.0, key.1);
        let (_, text) = icu.rules(&key.0, &key.1).ok_or_else(|| at("no rules".to_owned()))?;
        let t = Builder::new(&base, &elements, icu, variable_top, han)
            .build(text)
            .map_err(|e| at(e.to_string()))?;
        Reordering::new(t.settings.reorder.as_deref().unwrap_or_default(), base.groups())
            .map_err(at)?;
        let data =
            TailoringData { settings: t.settings, mappings: t.mappings, suppressed: t.suppressed };
        tailorings.push((key.0, key.1, data));
    }
    let mut bundles = icu.model().bundles().clone();
    for bundle in bundles.values_mut() {
        bundle.types.retain(|ty| !ty.starts_with(PRIVATE));
    }
    Ok(LocaleTables { bundles, tailorings })
}
