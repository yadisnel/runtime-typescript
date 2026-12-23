//! crates: rt-std-web
//! URLs read, from the other half of the input when it is a URL itself, and changed (021 T026). What a URL writes is
//! read again as the same one, whatever was changed in it, and a domain in ASCII stays as it is.

use rt_std_web::url::{Part, Url, form_pairs, form_text, places};

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let (text, other) = text.split_once('\0').unwrap_or((text, ""));
    let pairs = form_pairs(text);
    let form = form_text(pairs.iter().map(|(name, value)| (name.as_str(), value.as_str())));
    assert_eq!(form_pairs(&form), pairs);
    let base = Url::parse(other, None);
    let Some(mut url) = Url::parse(text, base.as_ref()) else { return };
    let check = |url: &Url| {
        let href = url.to_string();
        let again = Url::parse(&href, None).expect("a URL that was written is read");
        assert_eq!(again.to_string(), href);
        assert_eq!(again.origin(), url.origin());
        for (part, place) in Part::ALL.into_iter().zip(places(&href)) {
            assert_eq!(href[place], url.part(part));
        }
    };
    check(&url);
    for part in Part::ALL {
        url.set(part, other);
        check(&url);
    }
}
