//! The formats of `rt:validate`: what each one takes and what it refuses.

use rt_std_validate::{is_date_time, is_email, is_format, is_url, is_uuid};

fn all(check: fn(&[u8]) -> bool, right: &[&str], wrong: &[&str]) {
    for text in right {
        assert!(check(text.as_bytes()), "{text:?} is one");
    }
    for text in wrong {
        assert!(!check(text.as_bytes()), "{text:?} is none");
    }
}

#[test]
fn an_email_is_what_a_browser_takes() {
    let label = "a".repeat(63);
    let (long, too_long) = (format!("a@{label}.org"), format!("a@{label}a.org"));
    all(
        is_email,
        &["a@b", "ana.lopez+x@example.org", "!#$%&'*+/=?^_`{|}~-@b.c", ".a.@b-c.d", "a@1.2", &long],
        &[
            "", "a", "@b", "a@", "a@b.", "a@.b", "a@-b", "a@b-", "a@b_c", "a b@c", "a@b@c", "\"a\"@b", "ñ@b.org",
            &too_long,
        ],
    );
}

#[test]
fn a_uuid_has_its_five_parts() {
    all(
        is_uuid,
        &["00000000-0000-0000-0000-000000000000", "019B1C2D-3e4f-7abc-8def-0123456789ab"],
        &[
            "",
            "00000000000000000000000000000000",
            "0000000-0000-0000-0000-000000000000",
            "g0000000-0000-0000-0000-000000000000",
            "00000000-0000-0000-0000-000000000000-",
            "{00000000-0000-0000-0000-000000000000}",
        ],
    );
}

#[test]
fn a_date_with_time_is_one_of_rfc_3339() {
    all(
        is_date_time,
        &[
            "2026-12-23T10:00:00Z",
            "2026-12-23t10:00:00z",
            "2024-02-29T00:00:00.123456789+05:30",
            "2000-02-29T23:59:59-00:00",
            "1990-12-31T23:59:60Z",
            "1990-12-31T15:59:60-08:00",
            "1991-01-01T00:59:60+01:00",
            "2026-04-30T00:00:00Z",
        ],
        &[
            "",
            "2026-12-23",
            "2026-12-23T10:00:00",
            "2026-12-23 10:00:00Z",
            "2026-12-23T10:00Z",
            "2026-12-23T10:00:00.Z",
            "2026-12-23T10:00:00.",
            "2026-12-23T24:00:00Z",
            "2026-12-23T10:60:00Z",
            "2026-12-23T10:00:61Z",
            "2026-12-23T10:00:60Z",
            "2026-13-01T10:00:00Z",
            "2026-00-01T10:00:00Z",
            "2026-02-29T10:00:00Z",
            "1900-02-29T10:00:00Z",
            "2026-04-31T10:00:00Z",
            "2026-01-32T10:00:00Z",
            "2026-1-01T10:00:00Z",
            "+026-01-01T10:00:00Z",
            "2026-01-01T10:00:00+24:00",
            "2026-01-01T10:00:00+01:60",
            "2026-01-01T10:00:00+0100",
            "2026-01-01T10:00:00+01:00x",
            "2026-01-01T10:00:00Zx",
        ],
    );
}

#[test]
fn a_url_is_absolute_and_of_the_web() {
    all(
        is_url,
        &[
            "http://example.org",
            "HTTPS://Example.org:443/a/b?c=d#e",
            "http://user:pa@ss@example.org/",
            "http://a.b.c.:80",
            "http://localhost:/x",
            "http://example.org:00080/",
            "http://example.org:0/",
            "http://example.org/%zz?\\#\\",
        ],
        &[
            "",
            "example.org",
            "/a/b",
            "http:example.org",
            "http:/example.org",
            "ftp://example.org",
            "javascript://a",
            "http://",
            "http://?a",
            "http://user@",
            "http://:80",
        ],
    );
}

#[test]
fn a_url_has_a_host_that_can_exist() {
    all(
        is_url,
        &[
            "http://ex%61mple.org/",
            "http://a_b.org",
            "http://españa.es/ñ",
            "http://%C3%B1.org/",
            "http://例え。jp/",
            "http://[::1]:8080/",
            "http://[2001:db8::1.2.3.4]",
        ],
        &[
            "http://a b.org",
            " http://a.org",
            "http://a.org/\n",
            "http://a.org\\b",
            "http://a.org/\\b",
            "http://a<b.org",
            "http://a%2Fb.org",
            "http://a%.org",
            "http://%FF.org",
            "http://%E2%82.org",
            "http://%C3",
            "http://\u{E000}.org",
            "http://\u{FFFD}.org",
            "http://\u{FDD0}.org",
            "http://\u{1FFFF}.org",
            "http://a.org:65536",
            "http://a.org:8a",
            "http://a.org:80:80",
            "http://[::1",
            "http://[::g]",
            "http://[::1]80",
            "http://[::1]:x",
        ],
    );
}

#[test]
fn a_host_that_ends_in_a_number_is_an_address() {
    all(
        is_url,
        &[
            "http://127.0.0.1",
            "http://127.1",
            "http://1.2.3.4./",
            "http://0x7f.0.0.0x1",
            "http://0x",
            "http://017.0.0.1",
            "http://4294967295",
            "http://1.2.65535",
            "http://1.a",
            "http://1..a",
            "http://0xg",
            "http://1.0xg",
        ],
        &[
            "http://256.0.0.1",
            "http://1.2.3.256",
            "http://4294967296",
            "http://99999999999999999999999",
            "http://1.2.3.4.5",
            "http://1.2.3.4.5.6.7",
            "http://a.1",
            "http://a.0x1",
            "http://0a.1",
            "http://08.0.0.1",
            "http://1..2",
            "http://.1",
        ],
    );
}

#[test]
fn text_that_is_not_utf8_is_no_url() {
    assert!(!is_url(b"http://a.org/\xED\xA0\x80"));
}

#[test]
fn a_format_is_asked_by_its_name() {
    let texts = ["a@b", "http://a", "00000000-0000-0000-0000-000000000000", "2026-12-23T10:00:00Z"];
    for (text, name) in texts.iter().zip(["email", "url", "uuid", "date-time"]) {
        let found = texts.map(|other| is_format(other.as_bytes(), name.as_bytes()));
        assert_eq!(found, texts.map(|other| other == *text), "{name}");
        assert!(!is_format(text.as_bytes(), b"other"));
    }
}
