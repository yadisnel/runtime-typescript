//! What a mail program does with a message: it reads the headers, the words of RFC 2047 and the parts.

use rt_std_encoding::{Base64, base64};

/// A part of a message.
#[derive(Debug)]
pub struct Part {
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub parts: Vec<Part>,
}

pub fn unbase64(text: &str) -> Vec<u8> {
    base64::decode(text.as_bytes(), Base64 { url: false, strict: true }).expect("base64")
}

/// The text of a header with its encoded words read.
pub fn words(value: &str) -> String {
    let mut out = String::new();
    let mut was_encoded = false;
    for (at, word) in value.split(' ').enumerate() {
        let encoded = word.strip_prefix("=?UTF-8?B?").and_then(|rest| rest.strip_suffix("?="));
        if at > 0 && !(was_encoded && encoded.is_some()) {
            out.push(' ');
        }
        match encoded {
            Some(encoded) => {
                assert!(word.len() <= 75, "{word}");
                out.push_str(std::str::from_utf8(&unbase64(encoded)).expect("whole characters"));
            }
            None => out.push_str(word),
        }
        was_encoded = encoded.is_some();
    }
    out
}

fn unquote_printable(text: &str) -> Vec<u8> {
    let text = text.replace("=\r\n", "");
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'=' {
            let digits = [bytes.next().expect("a digit"), bytes.next().expect("a digit")];
            out.push(u8::from_str_radix(std::str::from_utf8(&digits).expect("ASCII"), 16).expect("two digits"));
        } else {
            out.push(byte);
        }
    }
    out
}

impl Part {
    /// Reads a message, and checks that its lines are right.
    pub fn read(text: &str) -> Self {
        for line in text.split("\r\n") {
            assert!(line.len() <= 998 && !line.contains(['\r', '\n']) && line.is_ascii(), "{line:?}");
        }
        let (head, body) =
            text.split_once("\r\n\r\n").or(text.strip_prefix("\r\n").map(|body| ("", body))).expect("an empty line");
        let head = head.replace("\r\n ", " ");
        let headers: Vec<(String, String)> = head
            .split("\r\n")
            .map(|line| line.split_once(':').expect("a colon"))
            .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
            .collect();
        let mut part = Self { headers, body: Vec::new(), parts: Vec::new() };
        let boundary = part
            .header("Content-Type")
            .split_once("boundary=\"")
            .map(|(_, rest)| rest.trim_end_matches('"').to_owned());
        if let Some(boundary) = boundary {
            let body = format!("\r\n{body}");
            let (parts, _) = body.split_once(&format!("\r\n--{boundary}--\r\n")).expect("the end");
            part.parts = parts.split(&format!("\r\n--{boundary}\r\n")).skip(1).map(Part::read).collect();
            return part;
        }
        part.body = match part.header("Content-Transfer-Encoding") {
            "7bit" => body.as_bytes().to_vec(),
            "base64" => {
                assert!(body.split("\r\n").all(|line| line.len() <= 76));
                unbase64(&body.replace("\r\n", ""))
            }
            "quoted-printable" => {
                assert!(body.split("\r\n").all(|line| line.len() <= 76 && !line.ends_with([' ', '\t'])), "{body}");
                unquote_printable(body)
            }
            other => panic!("{other}"),
        };
        part
    }

    /// The value of a header that is there once.
    pub fn header(&self, name: &str) -> &str {
        let found: Vec<&str> =
            self.headers.iter().filter(|(found, _)| found == name).map(|(_, value)| value.as_str()).collect();
        assert_eq!(found.len(), 1, "{name} in {:?}", self.headers);
        found[0]
    }

    pub fn has(&self, name: &str) -> bool {
        self.headers.iter().any(|(found, _)| found.eq_ignore_ascii_case(name))
    }

    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("UTF-8")
    }
}
