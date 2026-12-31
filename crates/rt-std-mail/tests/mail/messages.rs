//! The messages, read as a mail program does.

use rt_std_mail::address::Address;
use rt_std_mail::mime::{Attachment, Built, Error, Message};

use crate::reader::{Part, words};

pub fn address(text: &str) -> Address {
    Address::parse(text).expect("an address")
}

pub fn message() -> Message {
    Message {
        from: address("Shop <ops@shop.example>"),
        to: vec![address("ana@b.example")],
        cc: vec![],
        bcc: vec![],
        recipients: None,
        reply_to: None,
        subject: "Welcome".into(),
        text: Some("Hello.\n".into()),
        html: None,
        attachments: vec![],
        headers: vec![],
    }
}

/// 11-12-2026 at 08:09:10, UTC.
pub const NOW: i64 = 1_796_976_550;

fn build(message: &Message) -> Built {
    message.build(NOW, "x1").expect("a message")
}

fn read(message: &Message) -> Part {
    Part::read(&build(message).text)
}

#[test]
fn a_small_message_is_as_a_person_writes_it() {
    let built = build(&message());
    let expected = "From: Shop <ops@shop.example>\r\nTo: ana@b.example\r\nSubject: Welcome\r\n\
        Date: Fri, 11 Dec 2026 08:09:10 +0000\r\nMessage-ID: <x1@shop.example>\r\nMIME-Version: 1.0\r\n\
        Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 7bit\r\n\r\nHello.\r\n";
    assert_eq!(built.text, expected);
    assert_eq!((built.id.as_str(), built.from.as_str()), ("<x1@shop.example>", "ops@shop.example"));
    assert_eq!(built.recipients, ["ana@b.example"]);
}

#[test]
fn each_mailbox_gets_a_message_once() {
    let to = ["ana@b.example", "Ana <ana@B.Example>", "Ana@b.example", "ana@b.example"].map(address).to_vec();
    let everybody = Message { to, cc: vec![address("eva@b.example")], ..message() };
    assert_eq!(build(&everybody).recipients, ["ana@b.example", "Ana@b.example", "eva@b.example"]);
    let some = Message { recipients: Some(vec![address("Eva <eva@b.example>")]), ..everybody.clone() };
    assert_eq!(build(&some).recipients, ["eva@b.example"]);
    assert_eq!(build(&some).text, build(&everybody).text, "the headers say everybody");
    let nobody = Message { recipients: Some(vec![]), ..everybody };
    assert_eq!(nobody.build(NOW, "x1"), Err(Error::NoRecipient));
}

#[test]
fn an_address_has_a_name_or_not() {
    for (text, name, email) in [
        ("a@b.example", None, "a@b.example"),
        (" <a@b.example> ", None, "a@b.example"),
        ("Ana López <a.b+c@b-1.example>", Some("Ana López"), "a.b+c@b-1.example"),
        ("\"López, Ana \\\"A\\\" \\\\\" <a@localhost>", Some("López, Ana \"A\" \\"), "a@localhost"),
        ("\"\" <a@b.example>", None, "a@b.example"),
    ] {
        let found = address(text);
        assert_eq!((found.name.as_deref(), found.email()), (name, email), "{text}");
    }
    assert_eq!(address("Ana <a@b.example>").domain(), "b.example");
    let long = [
        format!("{}@b.example", "a".repeat(65)),
        format!("a@{}.example", "b".repeat(64)),
        format!("a@{}example", "bcd.".repeat(62)),
    ];
    for wrong in [
        "",
        "a",
        "@b",
        "a@",
        "a@b@c d",
        "a b@c",
        ".a@b",
        "a.@b",
        "a..b@c",
        "a@b..c",
        "a@-b",
        "a@b-",
        "ñ@b",
        "a@ñ.example",
        "a@b>",
        "<a@b",
        "x <a@b> y",
        "\"x <a@b>",
        "\"x\" y <a@b>",
        "a@b.example, c@d.example",
        "x\r\nBcc: c@d <a@b>",
        "a@b_c",
        "\"\\\" <a@b>",
        &long[0],
        &long[1],
        &long[2],
    ] {
        assert_eq!(Address::parse(wrong), None, "{wrong:?}");
    }
    assert!(Address::parse(&format!("{}@b", "a".repeat(64))).is_some());
    assert!(Address::parse(&format!("a@{}", "b".repeat(63))).is_some());
}

#[test]
fn every_letter_of_a_header_arrives() {
    let long =
        "Una línea muy larga con eñes y emojis 🎉🎉🎉 que no cabe en una sola palabra codificada de setenta y cinco";
    let words_of_100 = ["word"; 100].join(" ");
    let unbroken = "x".repeat(901);
    for subject in
        ["Tu pedido ñ", long, &words_of_100, "=?UTF-8?B?eA==?=", "two  spaces", " start", "end ", &unbroken, "a: b", ""]
    {
        let part = read(&Message { subject: subject.into(), ..message() });
        assert_eq!(words(part.header("Subject")), subject);
        let text = build(&Message { subject: subject.into(), ..message() }).text;
        assert!(text.split("\r\n").all(|line| line.len() <= 78), "{text}");
    }
    let empty = build(&Message { subject: String::new(), ..message() }).text;
    assert!(empty.contains("\r\nSubject:\r\nDate"), "{empty}");
}

#[test]
fn a_line_breaks_when_the_next_word_does_not_fit() {
    for (length, breaks) in [(33, false), (34, true)] {
        let subject = format!("{} {}", "a".repeat(35), "b".repeat(length));
        let text = build(&Message { subject: subject.clone(), ..message() }).text;
        assert_eq!(text.contains("aaa\r\n bbb"), breaks, "{length}");
        assert_eq!(text.contains(&format!("Subject: {subject}\r\n")), !breaks);
    }
}

#[test]
fn the_names_of_the_addresses_arrive() {
    let to =
        vec![address("Ana López <a@b.example>"), address("c@d.example"), address("\"Smith, \\\"J\\\"\" <e@f.example>")];
    let cc = vec![address("O'Neil & co <g@h.example>"), address("\"a\\\\b.\" <a@b.example>")];
    let bcc = vec![address("i@j.example")];
    let message = Message { to, cc, bcc, reply_to: Some(address("k@l.example")), ..message() };
    let part = read(&message);
    assert_eq!(words(part.header("To")), "Ana López <a@b.example>, c@d.example, \"Smith, \\\"J\\\"\" <e@f.example>");
    assert_eq!(part.header("Cc"), "O'Neil & co <g@h.example>, \"a\\\\b.\" <a@b.example>");
    assert_eq!(part.header("Reply-To"), "k@l.example");
    let built = build(&message);
    assert!(!part.has("Bcc") && !built.text.contains("i@j"), "nobody sees the blind copies");
    assert_eq!(built.recipients, ["a@b.example", "c@d.example", "e@f.example", "g@h.example", "i@j.example"]);
}

#[test]
fn a_header_never_starts_another_one() {
    let refused = |message: Message| message.build(NOW, "x1").unwrap_err();
    assert_eq!(refused(Message { subject: "a\r\nBcc: x@y".into(), ..message() }), Error::Header("Subject".into()));
    let mut from = address("a@b.example");
    from.name = Some("a\nb".into());
    assert_eq!(refused(Message { from, ..message() }), Error::Header("From".into()));
    for (name, value) in [
        ("X-A", "b\nc"),
        ("X A", "b"),
        ("X:A", "b"),
        ("", "b"),
        ("Bcc", "b"),
        ("content-type", "b"),
        ("DKIM-Signature", "b"),
        ("Ñ", "b"),
    ] {
        let error = refused(Message { headers: vec![(name.into(), value.into())], ..message() });
        assert_eq!(error, Error::Header(name.into()));
    }
    let headers = vec![
        ("List-Unsubscribe".into(), format!("<https://shop.example/{}>", "u".repeat(100))),
        ("X-Ref".into(), "ñ".into()),
    ];
    let part = read(&Message { headers: headers.clone(), ..message() });
    assert_eq!(part.header("List-Unsubscribe"), headers[0].1);
    assert_eq!(words(part.header("X-Ref")), "ñ");
    assert_eq!(refused(Message { to: vec![], ..message() }), Error::NoRecipient);
}

#[test]
fn every_text_arrives_with_its_letters() {
    let long = "a".repeat(200);
    let edge = format!("{}é", "b".repeat(74));
    for (text, encoding) in [
        ("plain", "7bit"),
        ("a\n\nb\tc", "7bit"),
        ("Tu pedido está en camino. Total = 5 €\nGracias", "quoted-printable"),
        ("space at the end \nand tab\t", "quoted-printable"),
        (long.as_str(), "quoted-printable"),
        (edge.as_str(), "quoted-printable"),
        ("--=_alternative_x1", "quoted-printable"),
        ("\u{0}", "quoted-printable"),
        ("Привет, мир! Ваш заказ отправлен", "base64"),
        ("", "7bit"),
    ] {
        let part = read(&Message { text: Some(text.into()), ..message() });
        let expected = text.replace('\n', "\r\n") + if text.is_empty() { "" } else { "\r\n" };
        assert_eq!((part.text(), part.header("Content-Transfer-Encoding")), (expected.as_str(), encoding));
    }
    for text in ["a\r\nb\rc\nd\n", "a\nb\nc\nd"] {
        assert_eq!(read(&Message { text: Some(text.into()), ..message() }).text(), "a\r\nb\r\nc\r\nd\r\n");
    }
    for length in 70..80 {
        let text = format!("{} ñ {}", "c".repeat(length), "d".repeat(length));
        assert_eq!(read(&Message { text: Some(text.clone()), ..message() }).text(), text + "\r\n");
    }
}

fn file(name: &str, content: &[u8], cid: Option<&str>) -> Attachment {
    Attachment { filename: name.into(), content: content.into(), content_type: None, cid: cid.map(str::to_owned) }
}

fn kinds(part: &Part) -> String {
    let kind = part.header("Content-Type").split(';').next().unwrap_or_default().to_owned();
    let inside: Vec<String> = part.parts.iter().map(kinds).collect();
    if inside.is_empty() { kind } else { format!("{kind}({})", inside.join(" ")) }
}

#[test]
fn the_files_go_around_the_texts() {
    let html = Some("<p>Hi <img src=\"cid:logo\"></p>".to_owned());
    let picture =
        Attachment { content_type: Some("image/png".into()), ..file("logo.png", &[0x89, b'P'], Some("logo")) };
    let bill = Attachment { content_type: Some("application/pdf; name=x".into()), ..file("a.pdf", &[7; 1000], None) };
    let both = Message { html: html.clone(), ..message() };
    assert_eq!(kinds(&read(&both)), "multipart/alternative(text/plain text/html)");
    assert_eq!(kinds(&read(&Message { text: None, ..both.clone() })), "text/html");
    assert_eq!(kinds(&read(&Message { text: None, html: None, ..both.clone() })), "text/plain");
    let all = Message { attachments: vec![picture.clone(), bill.clone()], ..both.clone() };
    let part = read(&all);
    let texts = "multipart/alternative(text/plain text/html)";
    assert_eq!(kinds(&part), format!("multipart/mixed(multipart/related({texts} image/png) application/pdf)"));
    let (logo, pdf) = (&part.parts[0].parts[1], &part.parts[1]);
    assert_eq!(
        (logo.header("Content-ID"), logo.header("Content-Disposition")),
        ("<logo>", "inline; filename=\"logo.png\"")
    );
    assert_eq!((logo.body.as_slice(), pdf.body.as_slice()), (&[0x89, b'P'][..], &[7; 1000][..]));
    assert_eq!(pdf.header("Content-Disposition"), "attachment; filename=\"a.pdf\"");
    assert!(!pdf.has("Content-ID"));
    // Without HTML nobody shows the picture inside the text, so it is one more file.
    let part = read(&Message { html: None, ..all });
    assert_eq!(kinds(&part), "multipart/mixed(text/plain image/png application/pdf)");
}

#[test]
fn the_name_of_a_file_arrives() {
    let name = |name: &str| {
        read(&Message { attachments: vec![file(name, b"", None)], ..message() }).parts[1]
            .header("Content-Disposition")
            .to_owned()
    };
    assert_eq!(name("two words.txt"), "attachment; filename=\"two words.txt\"");
    assert_eq!(name("año \"1\".pdf"), "attachment; filename=\"a_o _1_.pdf\"; filename*=UTF-8''a%C3%B1o%20%221%22.pdf");
    assert_eq!(name("100%.txt"), "attachment; filename=\"100_.txt\"; filename*=UTF-8''100%25.txt");
    let part = &read(&Message { attachments: vec![file("a", b"", None)], ..message() }).parts[1];
    assert_eq!(part.header("Content-Type"), "application/octet-stream");
    let typed = |content_type: &str| Attachment { content_type: Some(content_type.into()), ..file("a", b"", None) };
    let long = "a".repeat(256);
    for wrong in [
        file("", b"", None),
        file("a\r\nb", b"", None),
        file(&long, b"", None),
        file("a", b"", Some("")),
        file("a", b"", Some("a>b")),
        file("a", b"", Some("a b")),
        file("a", b"", Some(&long)),
        typed(""),
        typed("text"),
        typed("text/"),
        typed("text/a\r\nX: y"),
        typed("te xt/a"),
        typed("text/a; b=\r\n"),
        typed("text/a; b=ñ"),
    ] {
        let error = Message { attachments: vec![wrong.clone()], ..message() }.build(NOW, "x1").unwrap_err();
        assert_eq!(error, Error::Attachment(wrong.filename));
    }
}

#[test]
fn a_date_is_that_of_the_calendar() {
    for (now, expected) in [
        (0, "Thu, 1 Jan 1970 00:00:00 +0000"),
        (951_782_400, "Tue, 29 Feb 2000 00:00:00 +0000"),
        (951_868_799, "Tue, 29 Feb 2000 23:59:59 +0000"),
        (951_868_800, "Wed, 1 Mar 2000 00:00:00 +0000"),
        (1_798_761_599, "Thu, 31 Dec 2026 23:59:59 +0000"),
        (4_107_542_400, "Mon, 1 Mar 2100 00:00:00 +0000"),
        (-1, "Wed, 31 Dec 1969 23:59:59 +0000"),
    ] {
        let text = message().build(now, "x").expect("a message").text;
        assert!(text.contains(&format!("\r\nDate: {expected}\r\n")), "{expected}: {text}");
    }
}

#[test]
fn every_error_has_its_text() {
    assert_eq!(Error::NoRecipient.to_string(), "the message has no recipient");
    assert_eq!(Error::Header("X".into()).to_string(), "the header \"X\" has a wrong name or value");
    assert_eq!(Error::Attachment("x".into()).to_string(), "the file \"x\" has a wrong name, type or identifier");
}
