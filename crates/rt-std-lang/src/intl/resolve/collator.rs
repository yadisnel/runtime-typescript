//! The options of `Intl.Collator`.

use rt_cldr::Bundles;
use rt_collation::{Alternate, CaseFirst, Collation, Collations, Strength};

use super::locale::{Found, Locales, bundle_of};
use super::{InvalidOptions, Options, meant, names};

const SORT: &str = "sort";
const SEARCH: &str = "search";
const DEFAULT: &str = "default";
const STANDARD: &str = "standard";
const TRUE: &str = "true";
const FALSE: &str = "false";
/// The booleans of a program.
const IS_TRUE: &str = "!true";

/// `sensitivity`, with the strength and whether there is a level for the case.
const SENSITIVITIES: [(&str, (Strength, bool)); 4] = [
    ("base", (Strength::Primary, false)),
    ("accent", (Strength::Secondary, false)),
    ("case", (Strength::Primary, true)),
    ("variant", (Strength::Tertiary, false)),
];
const CASES: [(&str, CaseFirst); 3] =
    [("upper", CaseFirst::Upper), ("lower", CaseFirst::Lower), (FALSE, CaseFirst::Off)];
/// The names of some collations in a tag and in the data.
const RENAMED: [(&str, &str); 4] =
    [("phonebk", "phonebook"), ("trad", "traditional"), ("dict", "dictionary"), ("gb2312", "gb2312han")];

/// The name in the data of a collation of a tag.
fn in_data(name: &str) -> &str {
    RENAMED.iter().find(|(of_tag, _)| *of_tag == name).map_or(name, |(_, in_data)| in_data)
}

/// The names of the collations in a tag, in order, without those that only have a use inside.
#[must_use]
pub fn collation_names(collations: &Collations) -> Vec<&str> {
    let bundles = collations.model().bundles().values();
    let of_tag = |name: &'_ str| RENAMED.iter().find(|(_, in_data)| *in_data == name).map(|(of_tag, _)| *of_tag);
    let mut all: Vec<&str> =
        bundles.flat_map(|bundle| &bundle.types).map(|name| of_tag(name).unwrap_or(name)).collect();
    all.sort_unstable();
    all.dedup();
    all.retain(|name| ![SEARCH, STANDARD].contains(name) && !name.starts_with("private-"));
    all
}

/// The options of a comparison of texts, completed.
///
/// # Errors
///
/// When an option has a value that it does not take.
pub fn collator_options(
    bundles: &Bundles<'_>,
    collations: &Collations,
    locales: &Locales<'_>,
    asked: &Options,
) -> Result<Options, InvalidOptions> {
    let usage = asked.one_or_first("usage", &[SORT, SEARCH])?;
    asked.matcher()?;
    let mut found = Found::new(bundles, locales);
    let bundle = found.bundle();
    let option = asked.type_name("collation")?;
    let is_known = |name: &str| {
        usage == SORT
            && ![SEARCH, STANDARD].contains(&name)
            && collations.model().owner(&bundle, in_data(name)).is_some()
    };
    let collation = found.key(bundles, "co", option, is_known);
    let numeric = asked.get("numeric").map(|numeric| if numeric == IS_TRUE { "" } else { FALSE }.to_owned());
    let numeric = found.key(bundles, "kn", numeric, |value| ["", TRUE, FALSE].contains(&value));
    let case = asked.one_of("caseFirst", &names(&CASES))?.map(str::to_owned);
    let case = found.key(bundles, "kf", case, |value| names(&CASES).contains(&value));
    let own = open(collations, &bundle, usage, collation.as_deref());
    let sensitivity = asked.one_of("sensitivity", &names(&SENSITIVITIES))?.unwrap_or("variant");
    let usual_case = CASES.iter().find(|(_, first)| *first == own.case_first).map_or(FALSE, |(name, _)| *name);
    let shifts = asked.get("ignorePunctuation").map(|value| value == IS_TRUE);
    let mut resolved = Options::default();
    resolved.put("locale", found.tag());
    resolved.put("usage", usage);
    resolved.put("sensitivity", sensitivity);
    resolved.put("ignorePunctuation", shifts.unwrap_or(own.alternate == Alternate::Shifted));
    resolved.put("collation", collation.as_deref().unwrap_or(DEFAULT));
    resolved.put("numeric", numeric.is_some_and(|value| value != FALSE));
    resolved.put("caseFirst", case.as_deref().unwrap_or(usual_case));
    Ok(resolved)
}

/// The collation of a locale, with the options that it sets.
fn open(collations: &Collations, bundle: &str, usage: &str, collation: Option<&str>) -> Collation {
    let name = if usage == SEARCH { Some(SEARCH) } else { collation.map(in_data) };
    collations.collation(&name.map_or_else(|| bundle.to_owned(), |name| format!("{bundle}@collation={name}")))
}

/// The collation with the options that [`collator_options`] resolved.
#[must_use]
pub fn collation(collations: &Collations, options: &Options) -> Collation {
    let own = options.get("collation").filter(|name| *name != DEFAULT);
    let bundle = bundle_of(options.get("locale").unwrap_or_default());
    let opened = open(collations, &bundle, options.get("usage").unwrap_or(SORT), own);
    let (strength, case_level) = meant(&SENSITIVITIES, options, "sensitivity").unwrap_or((Strength::Tertiary, false));
    let is_true = |name: &str| options.get(name) == Some(TRUE);
    Collation {
        strength,
        case_level,
        alternate: if is_true("ignorePunctuation") { Alternate::Shifted } else { Alternate::NonIgnorable },
        case_first: meant(&CASES, options, "caseFirst").unwrap_or(CaseFirst::Off),
        numeric_ordering: is_true("numeric"),
        // Texts that are canonically equivalent are the same one for ECMA-402.
        normalization: true,
        ..opened
    }
}
