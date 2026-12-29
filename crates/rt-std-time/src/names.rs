//! The names of the months and of the days of the week by locale (028 FR-005).

include!(concat!(env!("OUT_DIR"), "/names.rs"));

const ROOT: &str = "root";

/// The name at `place` in a locale, from the tag of the locale: the months as they go in a date from 0, and the short
/// names of the days of the week from 12, which is Monday. Empty for another place.
///
/// ```
/// assert_eq!(rt_std_time::names::name("es-MX", 11), "diciembre");
/// ```
#[must_use]
pub fn name(tag: &str, place: usize) -> &'static str {
    row(tag).get(place).copied().unwrap_or_default()
}

/// The names of the nearest locale that has its own.
fn row(tag: &str) -> &'static [&'static str; 19] {
    // What follows a single letter says options, as the calendar of `es-u-ca-buddhist`.
    let subtags = tag.split(['-', '_']);
    let own: Vec<&str> = subtags.enumerate().take_while(|(at, s)| *at == 0 || s.len() > 1).map(|(_, s)| s).collect();
    let mut locale = own.join("_");
    loop {
        let place = NAMES.binary_search_by(|(name, _)| (*name).cmp(&locale));
        if let Ok(at) = place {
            return &NAMES[at].1;
        }
        locale = parent(&locale).to_owned();
    }
}

fn parent(locale: &str) -> &str {
    let said = PARENTS.binary_search_by(|(name, _)| (*name).cmp(locale));
    said.map_or_else(|_| locale.rsplit_once('_').map_or(ROOT, |(parent, _)| parent), |at| PARENTS[at].1)
}
