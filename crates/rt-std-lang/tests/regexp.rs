//! `RegExp` against what Node gives, in `regexp/node.tsv`, which `regexp/cases.mjs` writes.

use rt_std_lang::regexp::{Failure, Flags, Match, Pattern, Text, escape, source_text};

/// The rows of the table.
const NODE: &str = include_str!("regexp/node.tsv");

/// The bytes of a text of the table.
fn text_of(written: &str) -> Vec<u8> {
    wtf8(&units_of(written))
}

/// The bytes of a text of these units, with three for a lone surrogate.
fn wtf8(units: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for point in char::decode_utf16(units.iter().copied()) {
        match point {
            Ok(c) => bytes.extend(c.to_string().bytes()),
            Err(lone) => {
                let [high, low] = lone.unpaired_surrogate().to_be_bytes();
                bytes.extend([0xED, 0x80 | (high & 0xF) << 2 | low >> 6, 0x80 | low & 0x3F]);
            }
        }
    }
    bytes
}

/// The units of a text of the table, in which `\uXXXX` is one.
fn units_of(written: &str) -> Vec<u16> {
    let mut parts = written.split("\\u");
    let first = parts.next().unwrap_or_default().encode_utf16().collect::<Vec<_>>();
    parts.fold(first, |mut units, part| {
        units.push(u16::from_str_radix(&part[..4], 16).expect("four digits"));
        units.extend(part[4..].encode_utf16());
        units
    })
}

fn places(found: &Match) -> String {
    let groups = found.groups().map(|group| group.map_or("_".into(), |place| format!("{}-{}", place.start, place.end)));
    groups.collect::<Vec<_>>().join(" ")
}

/// What the row gives here, written as in its last column.
fn answer(member: &str, pattern: &Pattern, text: &str, argument: &str) -> Result<Vec<u8>, Failure> {
    let bytes = text_of(text);
    let searched = Text::new(&bytes);
    let number = || argument.parse::<usize>().expect("a number");
    match member {
        "exec" => Ok(pattern.exec(&searched, number())?.map_or("null".into(), |found| places(&found)).into()),
        "matches" => {
            let matches = pattern.matches(&searched, 0)?;
            Ok(matches.iter().map(places).collect::<Vec<_>>().join(",").into())
        }
        "replace" => pattern.replace(&searched, &pattern.matches(&searched, 0)?, &text_of(argument)),
        "split" => {
            let units = units_of(text);
            let pieces = pattern.split(&searched, number())?.into_iter().map(|piece| match piece {
                Some(place) => [u16::from(b'=')].into_iter().chain(units[place].iter().copied()).collect(),
                None => vec![u16::from(b'_')],
            });
            Ok(wtf8(&pieces.collect::<Vec<Vec<u16>>>().join(&u16::from(b'|'))))
        }
        _ => panic!("no member {member}"),
    }
}

#[test]
fn each_member_gives_what_node_gives() {
    let mut wrong = Vec::new();
    for row in NODE.lines() {
        let columns: Vec<&str> = row.split('\t').collect();
        let [member, source, flags, text, argument, result] = columns[..] else { panic!("the columns of {row}") };
        let pattern = Pattern::new(&text_of(source), flags.as_bytes());
        let here = match &pattern {
            Err(_) if member == "invalid" => continue,
            Err(wrong) => format!("{wrong:?}"),
            Ok(pattern) => match answer(member, pattern, text, argument) {
                Ok(made) if member != "invalid" && made == text_of(result) => continue,
                Ok(made) => String::from_utf8_lossy(&made).into_owned(),
                Err(failure) => format!("{failure:?}"),
            },
        };
        wrong.push(format!("{row}\n    here: {here}"));
    }
    assert!(wrong.is_empty(), "{} rows differ:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_flags_are_letters_without_repetition() {
    let flags = Flags::parse(b"yvsmigd").expect("seven flags");
    assert_eq!(flags.to_string(), "dgimsvy");
    assert!(flags.has(Flags::STICKY) && flags.has(Flags::HAS_INDICES) && !flags.has(Flags::UNICODE));
    assert_eq!(Flags::parse(b""), Some(Flags::default()));
    for wrong in [&b"gg"[..], b"uv", b"x", b"G", b" "] {
        assert_eq!(Flags::parse(wrong), None);
    }
}

#[test]
fn an_invalid_expression_says_why() {
    let error = Pattern::new(b"a", b"gg").expect_err("a flag twice");
    assert_eq!(error.to_string(), "Invalid flags supplied to RegExp constructor 'gg'");
    let error = Pattern::new(b"(", b"ug").expect_err("a group without its end");
    assert!(error.to_string().starts_with("Invalid regular expression: /(/gu: "), "{error}");
}

#[test]
fn the_names_have_the_numbers_of_their_groups() {
    let pattern = Pattern::new(b"(?:(?<x>a)|(?<x>b))(c)(?<y>d)", b"d").expect("valid");
    let names: Vec<_> = pattern.names().iter().map(|(name, groups)| (&**name, groups.as_slice())).collect();
    assert_eq!(names, [("x", &[1, 2][..]), ("y", &[4])]);
    assert_eq!((pattern.group_count(), pattern.flags()), (4, Flags::HAS_INDICES));
}

#[test]
fn a_search_has_a_limit_of_steps() {
    let text = "a".repeat(40);
    for flags in [&b""[..], b"y"] {
        let pattern = Pattern::new(b"(a+)+!", flags).expect("valid");
        for text in [text.clone(), format!("{text}\u{E9}")] {
            let text = Text::new(text.as_bytes());
            assert_eq!(pattern.exec(&text, 0).map(|_| ()), Err(Failure::Steps));
            assert_eq!(pattern.matches(&text, 0).map(|_| ()), Err(Failure::Steps));
            assert_eq!(pattern.split(&text, usize::MAX), Err(Failure::Steps));
        }
    }
    assert_eq!(Failure::Steps.to_string(), "The regular expression exceeded its step limit");
}

#[test]
fn a_replacement_has_the_length_of_a_string_at_most() {
    let text = vec![b'a'; 100_000];
    let (pattern, text) = (Pattern::new(b"a", b"g").expect("valid"), Text::new(&text));
    let matches = pattern.matches(&text, 0).expect("few steps");
    assert_eq!(pattern.replace(&text, &matches, b"$`"), Err(Failure::TooLong));
    assert_eq!(Failure::TooLong.to_string(), "The string is too long");
}

#[test]
fn the_source_can_be_between_slashes() {
    let sources = [
        ("", "(?:)"),
        ("/", "\\/"),
        ("[/]/", "[/]\\/"),
        ("\\/", "\\/"),
        ("[\\]/]/", "[\\]/]\\/"),
        ("\\[/]", "\\[\\/]"),
        ("\\\\/", "\\\\\\/"),
        ("\n[\r]", "\\n[\\r]"),
        ("\\\n", "\\n"),
        ("\u{2028}\\\u{2029}\u{2027}", "\\u2028\\u2029\u{2027}"),
    ];
    for (source, value) in sources {
        assert_eq!(String::from_utf8(source_text(source.as_bytes())).as_deref(), Ok(value), "{source:?}");
    }
}

#[test]
fn an_escaped_text_is_itself_in_a_pattern() {
    let escaped = |text: &str| String::from_utf8(escape(&text_of(text))).expect("UTF-8");
    assert_eq!(
        escaped("a1 \t\n\u{B}\u{C}\r^$.*+?()[]{}|/,-=<>#&!%:;@~'`\"_"),
        "\\x611\\x20\\t\\n\\v\\f\\r\\^\\$\\.\\*\\+\\?\\(\\)\\[\\]\\{\\}\\|\\/\\x2c\\x2d\\x3d\\x3c\\x3e\\x23\\x26\\x21\\x25\
         \\x3a\\x3b\\x40\\x7e\\x27\\x60\\x22_"
    );
    let others = "\\u00a0\\ufeff\\u2028\\u2029\\u1680\\u2003\\ud800x\\udc00";
    assert_eq!(escaped(others), others.replace("\\u00a0", "\\xa0"));
    assert_eq!(
        ["", "1a", "_a", "\u{E9}a", "\u{85}\u{1F600}"].map(escaped),
        ["", "\\x31a", "_a", "\u{E9}a", "\u{85}\u{1F600}"]
    );
    let text = "\\u005c \\ud83d\\u000aZ-9";
    assert!(Pattern::new(&escape(&text_of(text)), b"u").is_ok_and(|pattern| {
        let bytes = text_of(text);
        pattern.exec(&Text::new(&bytes), 0).is_ok_and(|found| found.is_some_and(|found| found.range == (0..7)))
    }));
}

/// What ECMAScript says where Node 24 gives another thing: it reads what is outside a modifier with its flags, it finds
/// `\B` inside a surrogate pair, and it takes a name twice in groups that are one in the other.
#[test]
fn the_places_where_node_departs_from_ecmascript() {
    let found = |source: &str, flags: &str, text: &str| {
        let pattern = Pattern::new(source.as_bytes(), flags.as_bytes()).expect("valid");
        let matches = pattern.matches(&Text::new(text.as_bytes()), 0).expect("few steps");
        matches.iter().map(places).collect::<Vec<_>>().join(",")
    };
    assert_eq!(found("(?i:x)?[a-c]", "v", "A"), "");
    assert_eq!(found("(?-i:x)?\\W", "iu", "\u{212A}"), "");
    assert_eq!(found("(?i:(\\W)+)*\\w*[ab]", "v", "c\u{17F}a"), "2-3 _");
    assert_eq!(found("\\B", "gu", "bb\u{1F601}bA\u{212A}"), "1-1,5-5,7-7");
    assert!(Pattern::new(b"(?<n>(?<n>a)|b)", b"").is_err());
}
