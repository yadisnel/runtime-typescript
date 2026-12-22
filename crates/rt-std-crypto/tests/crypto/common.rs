//! The reader of the Wycheproof files of `rt-crypto`, and random bytes that a test chooses.

use rt_json_core::{Object, Value};

/// A case of a file, with its group.
pub struct Case<'a> {
    group: &'a Object,
    test: &'a Object,
}

impl Case<'_> {
    pub fn text(&self, name: &str) -> &str {
        self.test.get(name).or_else(|| self.group.get(name)).and_then(Value::as_str).expect(name)
    }

    pub fn hex(&self, name: &str) -> Vec<u8> {
        hex(self.text(name))
    }

    pub fn number(&self, name: &str) -> usize {
        let value = self.test.get(name).or_else(|| self.group.get(name)).and_then(Value::as_i64);
        usize::try_from(value.expect(name)).expect(name)
    }

    /// Fails when `accepted` is not the verdict of the file. An "acceptable" case takes both.
    pub fn check(&self, accepted: bool) {
        let result = self.text("result");
        assert!(result == "acceptable" || accepted == (result == "valid"), "case {}", self.number("tcId"));
    }
}

pub fn hex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hexadecimal")).collect()
}

/// Calls `run` for every case of a file, and says how many there are.
pub fn wycheproof(file: &str, mut run: impl FnMut(&Case<'_>)) -> usize {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../rt-crypto/tests/data/wycheproof/");
    let root = rt_json_core::parse(&std::fs::read(format!("{folder}{file}")).expect(file)).expect(file);
    let mut count = 0;
    for group in root.get("testGroups").and_then(Value::as_array).expect("groups") {
        let group = group.as_object().expect("a group");
        for test in group.get("tests").and_then(Value::as_array).expect("tests") {
            run(&Case { group, test: test.as_object().expect("a test") });
            count += 1;
        }
    }
    count
}
