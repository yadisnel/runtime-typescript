//! The bodies of `multipart/form-data` (021 FR-008, 033 FR-016).

use rt_std_web::multipart::{Limits, Part, Problem, boundary, parse};

const LIMITS: Limits = Limits { parts: 3, files: 1, part_bytes: 16 };

/// A body with these parts, each one with its headers and its value.
fn body(parts: &[(&str, &str)]) -> Vec<u8> {
    let parts = parts.iter().map(|(head, value)| format!("--b\r\n{head}\r\n\r\n{value}\r\n"));
    (parts.collect::<String>() + "--b--\r\n").into_bytes()
}

fn field(name: &str) -> String {
    format!("Content-Disposition: form-data; name=\"{name}\"")
}

fn names(head: &str) -> Result<(String, Option<String>), Problem> {
    let body = body(&[(head, "")]);
    parse(&body, "b", LIMITS).map(|mut parts| {
        let part = parts.remove(0);
        (part.name, part.filename)
    })
}

#[test]
fn a_form_gives_its_fields_in_order() {
    let file =
        "content-disposition: form-data; name=\"f\"; filename=\"a.png\"\r\nContent-Type: image/png\r\nX-Other: 1";
    let body = body(&[(&field("a"), "1\r\n--c\r\n2"), (file, "\u{0}\r\r\n"), (&field("a"), "")]);
    let part = |name: &str, body| Part { name: name.to_owned(), filename: None, content_type: None, body };
    let png = Part {
        filename: Some("a.png".to_owned()),
        content_type: Some("image/png".to_owned()),
        ..part("f", &b"\0\r\r\n"[..])
    };
    assert_eq!(parse(&body, "b", LIMITS), Ok(vec![part("a", b"1\r\n--c\r\n2"), png, part("a", b"")]));
    assert_eq!(parse(b"--b--", "b", LIMITS), Ok(Vec::new()));
}

#[test]
fn a_name_has_the_escapes_of_the_browsers() {
    let named = |name: &str, file: &str| Ok((name.to_owned(), Some(file.to_owned())));
    let head = |rest: &str| names(&format!("Content-Disposition: Form-Data ;{rest}"));
    assert_eq!(head(" name=\"a%22%0D%0A%41\"; filename=\"\""), named("a\"\r\n%41", ""));
    assert_eq!(head("name = \"a\\\"b\" ; filename=\"C:\\dir\\x.txt\""), named("a\"b", "C:\\dir\\x.txt"));
    assert_eq!(head("NAME=a; filename=b;"), named("a", "b"));
    assert_eq!(head("name=\"é;=\"; other=1; filename=\"ñ\""), named("é;=", "ñ"));
}

#[test]
fn a_body_with_another_form_is_refused() {
    let heads = [
        "Content-Type: text/plain",
        "Content-Disposition: form-data",
        "Content-Disposition: form-data; filename=\"a\"",
        "Content-Disposition: attachment; name=\"a\"",
        "Content-Disposition: form-data; name=\"a",
        "Content-Disposition: form-data; name=\"a\" b",
        "Content-Disposition: form-data; name",
        "no colon",
    ];
    for head in heads {
        assert_eq!(names(head), Err(Problem::Malformed), "{head}");
    }
    let whole = String::from_utf8(body(&[(&field("a"), "1")])).expect("a text");
    let end = whole.find("--b--").expect("an end");
    for cut in 0..end + 4 {
        assert_eq!(parse(&whole.as_bytes()[..cut], "b", LIMITS), Err(Problem::Malformed), "{cut}");
    }
    for text in [format!(" {whole}"), format!("{whole}x"), whole.replace("--b\r\n", "--bc\r\n"), "--b \t".to_owned()] {
        assert_eq!(parse(text.as_bytes(), "b", LIMITS), Err(Problem::Malformed), "{text}");
    }
    assert_eq!(parse(whole.replace("--b\r\n", "--b \t\r\n").as_bytes(), "b", LIMITS).map(|parts| parts.len()), Ok(1));
    let long = format!("{}\r\nX: {}", field("a"), "x".repeat(8 << 10));
    assert_eq!(names(&long), Err(Problem::Malformed));
}

#[test]
fn a_body_over_a_limit_is_refused() {
    let count = |parts: &[(&str, &str)]| parse(&body(parts), "b", LIMITS).map(|parts| parts.len());
    let (a, file) = (field("a"), field("f") + "; filename=\"x\"");
    assert_eq!(count(&[(&a, ""), (&a, ""), (&a, "")]), Ok(3));
    assert_eq!(count(&[(&a, ""), (&a, ""), (&a, ""), (&a, "")]), Err(Problem::TooLarge));
    assert_eq!(count(&[(&file, "")]), Ok(1));
    assert_eq!(count(&[(&file, ""), (&file, "")]), Err(Problem::TooLarge));
    assert_eq!(count(&[(&a, &"x".repeat(16))]), Ok(1));
    assert_eq!(count(&[(&a, &"x".repeat(17))]), Err(Problem::TooLarge));
}

#[test]
fn a_content_type_gives_its_boundary() {
    let found = |text: &str| boundary(text);
    assert_eq!(found("multipart/form-data; boundary=----x1"), Some("----x1".to_owned()));
    assert_eq!(found("Multipart/Form-Data ; charset=utf-8; Boundary=\"a b:c\""), Some("a b:c".to_owned()));
    assert_eq!(found(&format!("multipart/form-data; boundary={}", "x".repeat(70))), Some("x".repeat(70)));
    let long = format!("multipart/form-data; boundary={}", "x".repeat(71));
    for wrong in [
        "multipart/form-data",
        "multipart/form-data;",
        "multipart/mixed; boundary=a",
        "multipart/form-data; boundary=",
        "multipart/form-data; boundary=\"a \"",
        "multipart/form-data; boundary=\"a",
        "multipart/form-data; boundary=a\u{e9}",
        &long,
    ] {
        assert_eq!(found(wrong), None, "{wrong}");
    }
}
