//! The character classes of regular expression literals (007 FR-001): the ranges of a class, the set operations the
//! `v` flag adds, and the Unicode properties `\p{…}` names (`data/unicode-properties.txt`).

use std::collections::BTreeSet;
use std::sync::OnceLock;

use crate::regex_grammar::Scanner;

/// What a class read may match.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClassState {
    /// More than one character at once, as `\q{ab}` does.
    pub strings: bool,
}

/// The operation that joins the operands of a class with the `v` flag.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Operator {
    Subtraction,
    Intersection,
}

const BOUND: &str = "A character class range must not be bounded by another character class.";
const MIXED: &str = "Operators must not be mixed within a character class. Wrap it in a nested class instead.";
const STRINGS: &str =
    "Anything that would possibly match more than a single character is invalid inside a negated character class.";

/// The character a class atom stands for, as its units; empty for a class (`\w`).
type Atom = Vec<u16>;

/// The one character of an atom, when it is one.
fn character(atom: &Atom) -> Option<u32> {
    let mut decoded = char::decode_utf16(atom.iter().copied());
    match (decoded.next()?, decoded.next()) {
        (Ok(c), None) => Some(u32::from(c)),
        (Err(half), None) => Some(u32::from(half.unpaired_surrogate())),
        _ => None,
    }
}

impl Scanner<'_> {
    /// Whether a class ends here.
    fn class_ends(&self) -> bool {
        self.done() || self.peek(0) == Some(']')
    }

    /// Whether `c` is written twice here.
    fn doubled(&self, c: char) -> bool {
        self.peek(0) == Some(c) && self.peek(1) == Some(c)
    }

    /// TS1517 for a range from `start` whose last character comes before its first.
    fn check_order(&mut self, first: &Atom, last: &Atom, start: usize) {
        if let (Some(first), Some(last)) = (character(first), character(last))
            && first > last
        {
            self.error(1517, start, self.pos - start, "Range out of order in character class.");
        }
    }

    /// The members of a class without the `v` flag, after its `[`.
    pub fn class_ranges(&mut self) {
        self.eat('^');
        while !self.class_ends() {
            let start = self.pos;
            let first = self.class_atom();
            if !self.eat('-') {
                continue;
            }
            if self.class_ends() {
                return;
            }
            if first.is_empty() && self.unicode {
                self.error(1516, start, self.pos - 1 - start, BOUND);
            }
            let second = self.pos;
            let last = self.class_atom();
            if last.is_empty() {
                if self.unicode {
                    self.error(1516, second, self.pos - second, BOUND);
                }
            } else if !first.is_empty() {
                self.check_order(&first, &last, start);
            }
        }
    }

    fn class_atom(&mut self) -> Atom {
        if !self.eat('\\') {
            return self.source_character();
        }
        match self.peek(0) {
            Some('b') => {
                self.pos += 1;
                vec![8]
            }
            Some('-') => {
                self.pos += 1;
                vec![0x2d]
            }
            _ if self.class_escape() => Vec::new(),
            _ => self.character_escape(false),
        }
    }

    /// The members of a class with the `v` flag, after its `[`: a union, a subtraction or an intersection.
    pub fn class_set(&mut self) {
        let negated = self.eat('^');
        if self.class_ends() {
            return;
        }
        let start = self.pos;
        let mut operand = Vec::new();
        if self.doubled('-') || self.doubled('&') {
            self.error(1520, self.pos, 0, "Expected a class set operand.");
            self.class.strings = false;
        } else {
            operand = self.class_operand();
        }
        for (sign, operator) in [('-', Operator::Subtraction), ('&', Operator::Intersection)] {
            if self.doubled(sign) {
                if operator == Operator::Subtraction {
                    self.check_negated(negated, start);
                }
                let first = self.class.strings;
                self.class_operation(operator);
                if operator == Operator::Intersection {
                    self.check_negated(negated, start);
                }
                let strings = if operator == Operator::Subtraction { first } else { self.class.strings };
                self.class.strings = !negated && strings;
                return;
            }
        }
        if self.peek(0) == Some('&') {
            self.unexpected(self.pos, '&');
        } else {
            self.check_negated(negated, start);
        }
        let strings = self.class_union((operand, start), negated);
        self.class.strings = !negated && strings;
    }

    fn check_negated(&mut self, negated: bool, start: usize) {
        if negated && self.class.strings {
            self.error(1518, start, self.pos - start, STRINGS);
        }
    }

    /// The operands of a class that no operator joins, after the first one; whether one of them matches strings.
    fn class_union(&mut self, (mut operand, mut start): (Atom, usize), negated: bool) -> bool {
        let mut strings = self.class.strings;
        while !self.done() {
            match self.peek(0) {
                Some('-') => {
                    self.pos += 1;
                    if self.class_ends() {
                        return strings;
                    }
                    if self.eat('-') {
                        self.error(1519, self.pos - 2, 2, MIXED);
                        start = self.pos - 2;
                        operand = vec![0x2d, 0x2d];
                        continue;
                    }
                    strings |= self.set_range(&operand, start, negated);
                }
                Some('&') => {
                    start = self.pos;
                    self.pos += 1;
                    operand = vec![0x26];
                    if self.eat('&') {
                        operand.push(0x26);
                        self.error(1519, self.pos - 2, 2, MIXED);
                        self.third_ampersand();
                    } else {
                        self.unexpected(self.pos - 1, '&');
                    }
                    continue;
                }
                _ => {}
            }
            if self.class_ends() {
                break;
            }
            start = self.pos;
            if self.doubled('-') || self.doubled('&') {
                self.error(1519, self.pos, 2, MIXED);
                self.pos += 2;
                operand = vec![0x2d, 0x2d];
            } else {
                operand = self.class_operand();
                strings |= self.class.strings;
            }
        }
        strings
    }

    /// The end of a range from `first`, written at `start`, after its `-`; whether it matches strings.
    fn set_range(&mut self, first: &Atom, start: usize, negated: bool) -> bool {
        if first.is_empty() {
            self.error(1516, start, self.pos - 1 - start, BOUND);
        }
        let second = self.pos;
        let last = self.class_operand();
        self.check_negated(negated, second);
        if last.is_empty() {
            self.error(1516, second, self.pos - second, BOUND);
        } else if !first.is_empty() {
            self.check_order(first, &last, start);
        }
        self.class.strings
    }

    fn third_ampersand(&mut self) {
        if self.peek(0) == Some('&') {
            self.unexpected(self.pos, '&');
            self.pos += 1;
        }
    }

    /// The operands `operator` joins after the first one.
    fn class_operation(&mut self, operator: Operator) {
        let mut strings = self.class.strings;
        while !self.class_ends() {
            match self.peek(0) {
                Some('-') => {
                    self.pos += 1;
                    if self.eat('-') {
                        if operator != Operator::Subtraction {
                            self.error(1519, self.pos - 2, 2, MIXED);
                        }
                    } else {
                        self.error(1519, self.pos - 1, 1, MIXED);
                    }
                }
                Some('&') => {
                    self.pos += 1;
                    if self.eat('&') {
                        if operator != Operator::Intersection {
                            self.error(1519, self.pos - 2, 2, MIXED);
                        }
                        self.third_ampersand();
                    } else {
                        self.unexpected(self.pos - 1, '&');
                    }
                }
                _ => {
                    let sign = if operator == Operator::Subtraction { "--" } else { "&&" };
                    self.error(1005, self.pos, 0, format!("'{sign}' expected."));
                }
            }
            if self.class_ends() {
                self.error(1520, self.pos, 0, "Expected a class set operand.");
                break;
            }
            self.class_operand();
            strings &= self.class.strings;
        }
        self.class.strings = strings;
    }

    fn class_operand(&mut self) -> Atom {
        self.class.strings = false;
        if self.eat('[') {
            self.class_set();
            self.expect(']');
            return Vec::new();
        }
        if self.peek(0) == Some('\\') {
            self.pos += 1;
            if self.class_escape() {
                return Vec::new();
            }
            if self.eat('q') {
                if self.eat('{') {
                    self.class_strings();
                    self.expect('}');
                    return Vec::new();
                }
                let message = "'\\q' must be followed by string alternatives enclosed in braces.";
                self.error(1521, self.pos - 2, 2, message);
                return vec![0x71];
            }
            self.pos -= 1;
        }
        if self.done() { Vec::new() } else { self.set_character() }
    }

    /// The strings of `\q{ab|c}`.
    fn class_strings(&mut self) {
        let mut length = 0;
        while !self.done() {
            if let Some(end @ ('}' | '|')) = self.peek(0) {
                self.class.strings |= length != 1;
                if end == '}' {
                    return;
                }
                self.pos += 1;
                length = 0;
            } else {
                self.set_character();
                length += 1;
            }
        }
    }

    /// A character of a class with the `v` flag, where signs written twice and some alone are reserved.
    fn set_character(&mut self) -> Atom {
        if self.eat('\\') {
            return match self.peek(0) {
                Some('b') => {
                    self.pos += 1;
                    vec![8]
                }
                Some(c) if "&-!#%,:;<=>@`~".contains(c) => self.source_character(),
                _ => self.character_escape(false),
            };
        }
        if let Some(c) = self.peek(0) {
            if self.doubled(c) && "&!#%*+,.:;<=>?@`~".contains(c) {
                let message = "A character class must not contain a reserved double punctuator. Did you mean to escape it with backslash?";
                self.error(1522, self.pos, 2, message);
                self.pos += 2;
                return [c, c].iter().flat_map(|c| u16::try_from(u32::from(*c))).collect();
            }
            if "/()[]{}-|".contains(c) {
                self.unexpected(self.pos, c);
            }
        }
        self.source_character()
    }

    /// `\d`, `\w`, `\s`, their complements and `\p{…}`, from after the `\`; `false`, with nothing read, for another
    /// escape.
    pub fn class_escape(&mut self) -> bool {
        let start = self.pos - 1;
        match self.peek(0) {
            Some('d' | 'D' | 's' | 'S' | 'w' | 'W') => {
                self.pos += 1;
                true
            }
            Some(letter @ ('p' | 'P')) => {
                self.pos += 1;
                if self.eat('{') {
                    self.property(letter == 'P');
                    self.expect('}');
                    if !self.unicode {
                        let message = "Unicode property value expressions are only available when the Unicode (u) flag or the Unicode Sets (v) flag is set.";
                        self.error(1530, start, self.pos - start, message);
                    }
                } else if self.unicode {
                    let message = format!(
                        "'\\{letter}' must be followed by a Unicode property value expression enclosed in braces."
                    );
                    self.error(1531, start, 2, message);
                } else {
                    self.pos -= 1;
                    return false;
                }
                true
            }
            _ => false,
        }
    }

    /// The property a `\p{…}` names, alone or with its value.
    fn property(&mut self, negated: bool) {
        let start = self.pos;
        let name = self.word();
        let names = properties();
        let length = self.pos - start;
        if self.eat('=') {
            let values = match name.as_str() {
                "General_Category" | "gc" => Some(&names.categories),
                "Script" | "sc" | "Script_Extensions" | "scx" => Some(&names.scripts),
                _ => None,
            };
            if name.is_empty() {
                self.error(1523, start, 0, "Expected a Unicode property name.");
            } else if values.is_none() {
                self.error(1524, start, length, "Unknown Unicode property name.");
            }
            let at = self.pos;
            let value = self.word();
            if value.is_empty() {
                self.error(1525, at, 0, "Expected a Unicode property value.");
            } else if values.is_some_and(|values| !values.contains(value.as_str())) {
                self.error(1526, at, self.pos - at, "Unknown Unicode property value.");
            }
        } else if name.is_empty() {
            self.error(1527, start, 0, "Expected a Unicode property name or value.");
        } else if names.strings.contains(name.as_str()) {
            if !self.sets {
                let message = "Any Unicode property that would possibly match more than a single character is only available when the Unicode Sets (v) flag is set.";
                self.error(1528, start, length, message);
            } else if negated {
                self.error(1518, start, length, STRINGS);
            } else {
                self.class.strings = true;
            }
        } else if !names.categories.contains(name.as_str()) && !names.binary.contains(name.as_str()) {
            self.error(1529, start, length, "Unknown Unicode property name or value.");
        }
    }

    fn word(&mut self) -> String {
        let mut word = String::new();
        while let Some(c) = self.peek(0).filter(|c| c.is_ascii_alphanumeric() || *c == '_') {
            word.push(c);
            self.pos += 1;
        }
        word
    }
}

/// The names of `data/unicode-properties.txt`.
#[derive(Default)]
struct Properties {
    categories: BTreeSet<&'static str>,
    scripts: BTreeSet<&'static str>,
    binary: BTreeSet<&'static str>,
    strings: BTreeSet<&'static str>,
}

fn properties() -> &'static Properties {
    static PROPERTIES: OnceLock<Properties> = OnceLock::new();
    PROPERTIES.get_or_init(|| {
        let section = |name: &str| {
            let text = include_str!("../data/unicode-properties.txt");
            let lines = text.lines().skip_while(|line| line.strip_prefix("# ") != Some(name)).skip(1);
            lines.take_while(|line| !line.starts_with('#')).flat_map(str::split_whitespace).collect()
        };
        Properties {
            categories: section("general-category"),
            scripts: section("script"),
            binary: section("binary"),
            strings: section("strings"),
        }
    })
}
