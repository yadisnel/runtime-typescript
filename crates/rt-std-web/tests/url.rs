//! URLs against the Web Platform Tests, and what they do not have.

mod support;

use rt_std_web::url::{Host, Part, Url, form_pairs, form_text, is_written, places};
use support::{cases, field, json};

/// Checks that the place of each part in what `url` writes has the text of the part.
fn check_places(url: &Url) {
    let href = url.to_string();
    for (part, place) in Part::ALL.into_iter().zip(places(&href)) {
        assert_eq!(href[place], url.part(part), "{part:?} of {href}");
    }
}

/// The name of a part in the tests.
const fn name(part: Part) -> &'static str {
    match part {
        Part::Protocol => "protocol",
        Part::Username => "username",
        Part::Password => "password",
        Part::Host => "host",
        Part::Hostname => "hostname",
        Part::Port => "port",
        Part::Pathname => "pathname",
        Part::Search => "search",
        Part::Hash => "hash",
    }
}

fn url(text: &str) -> Url {
    Url::parse(text, None).unwrap_or_else(|| panic!("{text:?} is a URL"))
}

#[test]
fn the_platform_tests_of_parsing() {
    let tests = json(include_str!("data/wpt/urltestdata.json"));
    let mut wrong = Vec::new();
    let mut read = 0;
    for case in cases(&tests) {
        let input = field(case, "input").unwrap();
        let base = field(case, "base");
        let base_url = base.map(|base| Url::parse(base, None));
        let given = match &base_url {
            Some(None) => None,
            Some(Some(base)) => Url::parse(input, Some(base)),
            None => Url::parse(input, None),
        };
        read += 1;
        if case.get("failure").is_some() {
            wrong.extend(given.map(|url| format!("{input:?} from {base:?} gives {url}")));
            continue;
        }
        let Some(given) = given else {
            wrong.push(format!("{input:?} from {base:?} gives nothing"));
            continue;
        };
        let mut check = |what: &str, given: &str| {
            if let Some(expected) = field(case, what)
                && expected != given
            {
                wrong.push(format!("{what} of {input:?} from {base:?}: {given:?}, not {expected:?}"));
            }
        };
        check("href", &given.to_string());
        check("origin", &given.origin());
        for part in Part::ALL {
            check(name(part), &given.part(part));
        }
        check_places(&given);
        // What is written is read as the same URL.
        assert_eq!(url(&given.to_string()).to_string(), given.to_string());
    }
    assert!(wrong.is_empty(), "{} of {read}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(read > 800, "{read} tests");
}

#[test]
fn the_platform_tests_of_changes() {
    let tests = json(include_str!("data/wpt/setters_tests.json"));
    let (mut wrong, mut read) = (Vec::new(), 0);
    for part in Part::ALL {
        for case in cases(tests.get(name(part)).unwrap()) {
            let (href, value) = (field(case, "href").unwrap(), field(case, "new_value").unwrap());
            let mut changed = url(href);
            changed.set(part, value);
            let expected = case.get("expected").unwrap();
            read += 1;
            check_places(&changed);
            let mut check = |what: &str, given: &str| {
                if let Some(expected) = field(expected, what)
                    && expected != given
                {
                    let change = format!("{} = {value:?} in {href:?}", name(part));
                    wrong.push(format!("{what} after {change}: {given:?}, not {expected:?}"));
                }
            };
            check("href", &changed.to_string());
            for part in Part::ALL {
                check(name(part), &changed.part(part));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {read}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(read > 200, "{read} tests");
}

#[test]
fn the_platform_tests_of_percent_encoding() {
    let tests = json(include_str!("data/wpt/percent-encoding.json"));
    for case in cases(&tests) {
        let (input, expected) = (field(case, "input").unwrap(), field(case.get("output").unwrap(), "utf-8").unwrap());
        let given = url(&format!("https://doesnotmatter.invalid/?{input}#{input}"));
        assert_eq!(given.part(Part::Search), format!("?{expected}"));
        assert_eq!(given.part(Part::Hash), format!("#{expected}"));
    }
}

#[test]
fn a_url_gives_its_host_and_the_port_to_connect_to() {
    let of = |text: &str| (url(text).host().cloned(), url(text).port());
    assert_eq!(of("https://Example.com/"), (Some(Host::Domain("example.com".into())), Some(443)));
    assert_eq!(of("http://127.1:8080/"), (Some(Host::Ipv4(0x7f00_0001)), Some(8080)));
    assert_eq!(of("ws://[::1]/"), (Some(Host::Ipv6([0, 0, 0, 0, 0, 0, 0, 1])), Some(80)));
    assert_eq!(of("redis://cache/0"), (Some(Host::Opaque("cache".into())), None));
    assert_eq!(of("file:///etc"), (Some(Host::Empty), None));
    assert_eq!(of("mailto:a@example.com"), (None, None));
}

#[test]
fn the_query_changes_whole() {
    let mut changed = url("https://example.com/a?b=1#c");
    changed.set_query("d=2&e=%26");
    assert_eq!(changed.to_string(), "https://example.com/a?d=2&e=%26#c");
    changed.set_query("");
    assert_eq!(changed.to_string(), "https://example.com/a#c");
}

#[test]
fn a_form_is_read_and_written() {
    let pairs = |text: &str| form_pairs(text);
    let own = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
    };
    assert_eq!(pairs("a=1&b=2&a=3"), own(&[("a", "1"), ("b", "2"), ("a", "3")]));
    assert_eq!(pairs("&&a&=b&c=d=e&"), own(&[("a", ""), ("", "b"), ("c", "d=e")]));
    assert_eq!(pairs("a+b=%20c%2B&%zz=%C3%B1&x=%FF"), own(&[("a b", " c+"), ("%zz", "ñ"), ("x", "\u{fffd}")]));
    assert_eq!(pairs(""), own(&[]));
    assert_eq!(form_text([("a b", "c&d"), ("ñ", "*-._~"), ("", "")]), "a+b=c%26d&%C3%B1=*-._%7E&=");
    assert_eq!(form_text([]), "");
}

/// What `is_written` says of `text`, which is right when the parser gives the same.
fn is_checked(text: &str) -> bool {
    let is_own = is_written(text);
    assert!(!is_own || Url::parse(text, None).is_some_and(|url| url.to_string() == text), "{text}");
    is_own
}

#[test]
fn a_text_that_is_said_to_be_the_one_of_its_url_is() {
    let tests = json(include_str!("data/wpt/urltestdata.json"));
    let given = cases(&tests).into_iter().flat_map(|test| [field(test, "input"), field(test, "href")]).flatten();
    let own = given.filter(|text| is_checked(text)).count();
    assert!(own > 100, "{own}");
    for host in ["xn--", "xn--a", "a.xn--zz.example", "xn--caf-dma.example", "axn--a.example"] {
        is_checked(&format!("https://{host}/"));
    }
    // Each character in each part.
    let forms: [fn(char) -> String; 6] = [
        |c| format!("https://shop{c}.example/"),
        |c| format!("https://shop.example{c}/"),
        |c| format!("ws://shop.example:8{c}/"),
        |c| format!("http://shop.example/a{c}b/{c}"),
        |c| format!("https://shop.example/?a{c}"),
        |c| format!("wss://shop.example/#a{c}"),
    ];
    for c in (0..0x100).filter_map(char::from_u32) {
        for form in forms {
            is_checked(&form(c));
        }
    }
}

#[test]
fn the_urls_that_programs_have_most_are_those_of_their_texts() {
    let own = [
        "https://shop.example.com/products/shoes/7?color=red&size=42#top",
        "http://localhost:8080/",
        "wss://a.example/chat?room=%C3%B1",
        "https://a.example/caf%C3%A9/a.b//c",
        "https://a.example/a#b?c#d",
    ];
    assert!(own.iter().all(|text| is_checked(text)));
    let others = [
        "https://a.example",
        "https://a.example?a",
        "https://a.example:443/",
        "http://a.example:080/",
        "http://a.example:65536/",
        "http://a.example:/",
        "https://A.example/",
        "https://127.0.0.1/",
        "https://0x7f.1/",
        "https://a.example./",
        "https:///a",
        "https://user@a.example/",
        "https://a.example/a/../b",
        "https://a.example/%2e/b",
        "https://a.example/ñ",
        "https://a.example/a b",
        "https://a.example/ ",
        "ftp://a.example/",
        "a",
        "",
    ];
    assert!(!others.iter().any(|text| is_checked(text)));
}
