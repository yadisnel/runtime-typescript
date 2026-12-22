//! Generated texts, whole and damaged: the reader agrees with the parser of `rt-json-core`, and it never panics.

use crate::tree::{Tree, read, skip, write};
use rt_json_core::{ErrorKind, Value};
use rt_std_json::Writer;

/// Xorshift: the same texts in every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).expect("31 bits") % n
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    fn space(&mut self, out: &mut String) {
        for _ in 0..self.below(4) / 2 * self.below(9) {
            out.push(self.pick(&[' ', '\n', '\t', '\r']));
        }
    }

    fn string(&mut self, out: &mut String) {
        out.push('"');
        for _ in 0..self.below(30) {
            out.push_str(self.pick(&[
                "a",
                "bc",
                " ",
                "{",
                "]",
                ":",
                ",",
                "\\\\",
                "\\\"",
                "\\n",
                "\\u00e9",
                "\\ud83d\\ude00",
                "\u{e9}",
                "\u{d55c}",
                "\u{1f600}",
                "0123456789abcdef",
            ]));
        }
        out.push('"');
    }

    fn value(&mut self, depth: usize, out: &mut String) {
        self.space(out);
        match self.below(if depth == 0 { 5 } else { 9 }) {
            0 => out.push_str(self.pick(&["null", "true", "false"])),
            1 | 2 => out.push_str(self.pick(&["0", "-1", "1.5", "2e3", "-0.25E-2", "9007199254740993", "1e-7"])),
            3 | 4 => self.string(out),
            5 | 6 => self.entries(depth, out, ['[', ']']),
            _ => self.entries(depth, out, ['{', '}']),
        }
        self.space(out);
    }

    fn entries(&mut self, depth: usize, out: &mut String, [open, close]: [char; 2]) {
        out.push(open);
        for i in 0..self.below(6) {
            if i > 0 {
                out.push(',');
            }
            self.space(out);
            if open == '{' {
                self.string(out);
                // `rt-json-core` refuses a key twice.
                out.insert_str(out.len() - 1, &format!("_{i}"));
                out.push(':');
            }
            self.value(depth - 1, out);
        }
        out.push(close);
    }
}

fn same(tree: &Tree, value: &Value) -> bool {
    match (tree, value) {
        (Tree::Null, Value::Null) => true,
        (Tree::Boolean(a), Value::Bool(b)) => a == b,
        (Tree::Number(a), other) => other.as_f64().is_some_and(|b| a.to_bits() == b.to_bits()),
        (Tree::String(a), Value::String(b)) => a == b.as_bytes(),
        (Tree::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Tree::Object(a), Value::Object(_)) => a.iter().all(|(key, item)| {
            let found = std::str::from_utf8(key).ok().and_then(|key| value.get(key));
            found.is_some_and(|found| same(item, found))
        }),
        _ => false,
    }
}

#[test]
fn generated_texts_read_the_same_and_come_back() {
    let mut random = Random(0x026);
    for _ in 0..4_000 {
        let mut text = String::new();
        random.value(5, &mut text);
        let tree = read(text.as_bytes()).expect(&text);
        assert_eq!(skip(text.as_bytes()), Ok(()), "{text}");
        assert!(same(&tree, &rt_json_core::parse(text.as_bytes()).expect(&text)), "{text}");
        for mut w in [Writer::new(Vec::new()), Writer::indented(Vec::new(), b"\t")] {
            write(&tree, &mut w);
            assert_eq!(read(&w.finish()).as_ref(), Ok(&tree), "{text}");
        }
    }
}

#[test]
fn damaged_texts_are_refused_by_both() {
    let mut random = Random(0xbad);
    let mut refused = 0;
    for _ in 0..60_000 {
        let mut text = String::new();
        random.value(3, &mut text);
        let mut bytes = text.into_bytes();
        for _ in 0..=random.below(3) {
            let at = random.below(bytes.len() + 1);
            let end = (at + random.below(3)).min(bytes.len());
            let new = random.pick(&[
                &b""[..],
                b"\"",
                b"\\",
                b"{",
                b"]",
                b",",
                b":",
                b"0",
                b"e",
                b"-",
                b"\n",
                b"\0",
                b"n",
                b"\xe2",
            ]);
            bytes.splice(at..end, new.iter().copied());
        }
        let ours = read(&bytes);
        assert_eq!(ours.as_ref().map(|_| ()).map_err(|e| *e), skip(&bytes), "{bytes:x?}");
        let theirs = rt_json_core::parse(&bytes);
        // JavaScript takes half of a surrogate pair, a key twice and a number over the largest one, and `rt-json-core`
        // does not.
        let text = String::from_utf8_lossy(&bytes).to_lowercase();
        let twice = theirs.as_ref().is_err_and(|e| e.kind == ErrorKind::DuplicateKey);
        if text.contains("\\ud") || twice || format!("{ours:?}").contains("inf") {
            continue;
        }
        assert_eq!(ours.is_ok(), theirs.is_ok(), "{}: {ours:?}", String::from_utf8_lossy(&bytes));
        refused += u32::from(ours.is_err());
    }
    assert!(refused > 20_000, "{refused}");
}
