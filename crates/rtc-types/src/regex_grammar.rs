//! The grammar of regular expression literals (007 FR-001), read as the official compiler reads it: with the syntax of
//! Annex B unless the `u` or the `v` flag asks for the strict one. Its errors are TS1005, TS1125, TS1487, TS1488 and
//! those from TS1499 to TS1538.
//!
//! The text is read in UTF-16 units, as the language defines it without those flags: half of a pair is a character.

use std::collections::BTreeSet;

use rtc_swc::common::{BytePos, Span};

use crate::regex_class::ClassState;

/// An error of a regular expression: its official number, its place and its message.
pub(crate) type Found = (u32, Span, String);

/// The flags of a regular expression.
const FLAGS: &str = "dgimsuvy";

/// How a pattern is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Between two `/`.
    Literal,
    /// In a template of `re`, where a `/` is a character.
    Template,
}

/// What the reader finds in a pattern.
pub(crate) struct Read {
    pub errors: Vec<Found>,
    /// The names of its groups, each with whether the group takes part in every match.
    pub groups: Vec<(String, bool)>,
}

/// The errors of the literal `text` (from its first `/` to its last flag), which starts at `at`.
pub(crate) fn errors(text: &str, at: BytePos) -> Vec<Found> {
    let (units, places) = units_of(text);
    let end = body_end(&units);
    let scanner = Scanner { pos: 1, ..Scanner::new(&units, &places, at) };
    scanner.read(end, end + 1).errors
}

/// The pattern `text` of a template of `re`, which starts at `at`: its flags go after its last `/`, and any other `/`
/// is a character.
pub(crate) fn template(text: &str, at: BytePos) -> Read {
    let (units, places) = units_of(text);
    let is_flag = |unit: &u16| char::from_u32(u32::from(*unit)).is_some_and(|c| FLAGS.contains(c));
    let last = units.iter().rposition(|unit| *unit == u16::from(b'/'));
    let end = last.filter(|last| units[last + 1..].iter().all(is_flag)).unwrap_or(units.len());
    Scanner { form: Form::Template, ..Scanner::new(&units, &places, at) }.read(end, end + 1)
}

/// The UTF-16 units of `text` with the byte each one starts at, and then the length of the text.
fn units_of(text: &str) -> (Vec<u16>, Vec<usize>) {
    let mut units = Vec::new();
    let mut places = Vec::new();
    for (place, c) in text.char_indices() {
        let mut buffer = [0; 2];
        for unit in c.encode_utf16(&mut buffer) {
            units.push(*unit);
            places.push(place);
        }
    }
    places.push(text.len());
    (units, places)
}

/// Where the body ends: at the first `/` that is neither escaped nor inside a class.
fn body_end(units: &[u16]) -> usize {
    let (mut escaped, mut in_class) = (false, false);
    for (i, unit) in units.iter().enumerate().skip(1) {
        match char::from_u32(u32::from(*unit)) {
            _ if escaped => escaped = false,
            Some('/') if !in_class => return i,
            Some('[') => in_class = true,
            Some(']') => in_class = false,
            Some('\\') => escaped = true,
            _ => {}
        }
    }
    units.len()
}

/// The reader of one literal.
pub(crate) struct Scanner<'a> {
    units: &'a [u16],
    places: &'a [usize],
    at: BytePos,
    pub pos: usize,
    pub end: usize,
    pub found: Vec<Found>,
    /// The `v` flag.
    pub sets: bool,
    /// The `u` or the `v` flag.
    pub unicode: bool,
    /// Whether the class read last may match more than one character.
    pub class: ClassState,
    /// Whether the body has a named group, which makes `\k` a reference.
    has_names: bool,
    groups: usize,
    /// The names of the groups, in the order of the pattern.
    names: Vec<String>,
    /// The names of the groups that take part in every match of what is read of the alternative.
    sure: BTreeSet<String>,
    form: Form,
    /// The names of the alternatives being read, outermost first: two groups of one alternative differ.
    scopes: Vec<BTreeSet<String>>,
    references: Vec<(usize, usize, String)>,
    numbers: Vec<(usize, usize, f64)>,
}

/// Whether `c` may go on a name.
fn is_name_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

impl<'a> Scanner<'a> {
    fn new(units: &'a [u16], places: &'a [usize], at: BytePos) -> Self {
        Scanner {
            units,
            places,
            at,
            pos: 0,
            end: units.len(),
            found: Vec::new(),
            sets: false,
            unicode: false,
            class: ClassState::default(),
            has_names: false,
            groups: 0,
            names: Vec::new(),
            sure: BTreeSet::new(),
            form: Form::Literal,
            scopes: vec![BTreeSet::new()],
            references: Vec::new(),
            numbers: Vec::new(),
        }
    }

    /// The pattern from here to `end`, whose flags start at `flags`.
    fn read(mut self, end: usize, flags: usize) -> Read {
        self.flags(flags);
        self.end = end;
        self.body();
        let groups = self.names.iter().map(|name| (name.clone(), self.sure.contains(name))).collect();
        Read { errors: self.found, groups }
    }

    /// Reports an error over `length` units from `start`, unless the error before it starts there too.
    pub fn error(&mut self, official: u32, start: usize, length: usize, message: impl Into<String>) {
        let place = |unit: usize| {
            let byte = self.places.get(unit).or(self.places.last()).copied().unwrap_or(0);
            self.at + BytePos(u32::try_from(byte).unwrap_or(0))
        };
        let span = Span { lo: place(start), hi: place(start + length) };
        if self.found.last().is_none_or(|(_, last, _)| last.lo != span.lo) {
            self.found.push((official, span, message.into()));
        }
    }

    /// The unit at `ahead` from here, as a character; `None` past the end and for half of a pair.
    pub fn peek(&self, ahead: usize) -> Option<char> {
        let at = self.pos + ahead;
        (at < self.end).then(|| self.units.get(at)).flatten().and_then(|unit| char::from_u32(u32::from(*unit)))
    }

    /// Whether everything is read.
    pub fn done(&self) -> bool {
        self.pos >= self.end
    }

    /// Steps over `c` when it is next.
    pub fn eat(&mut self, c: char) -> bool {
        let is_next = self.peek(0) == Some(c);
        self.pos += usize::from(is_next);
        is_next
    }

    /// Steps over `c`, or reports that it is missing.
    pub fn expect(&mut self, c: char) {
        if !self.eat(c) {
            self.error(1005, self.pos, 0, format!("'{c}' expected."));
        }
    }

    pub fn unexpected(&mut self, at: usize, c: char) {
        self.error(1508, at, 1, format!("Unexpected '{c}'. Did you mean to escape it with backslash?"));
    }

    /// The character at a unit and its length: a whole pair, or one unit.
    fn code_point(&self, at: usize) -> Option<(char, usize)> {
        let first = *self.units.get(at)?;
        let units = self.units[at..].iter().copied().take(2);
        match char::decode_utf16(units).next()? {
            Ok(c) => Some((c, c.len_utf16())),
            Err(_) => char::from_u32(u32::from(first)).map(|c| (c, 1)),
        }
    }

    /// The flags from `start` on, which also say how the body is read.
    fn flags(&mut self, start: usize) {
        let mut seen: Vec<char> = Vec::new();
        let mut at = start;
        while let Some((flag, size)) = self.code_point(at).filter(|(c, _)| is_name_part(*c)) {
            if !FLAGS.contains(flag) {
                self.error(1499, at, size, "Unknown regular expression flag.");
            } else if seen.contains(&flag) {
                self.error(1500, at, size, "Duplicate regular expression flag.");
            } else if (flag == 'u' && seen.contains(&'v')) || (flag == 'v' && seen.contains(&'u')) {
                let message = "The Unicode (u) flag and the Unicode Sets (v) flag cannot be set simultaneously.";
                self.error(1502, at, size, message);
            } else {
                seen.push(flag);
            }
            at += size;
        }
        self.sets = seen.contains(&'v');
        self.unicode = self.sets || seen.contains(&'u');
    }

    fn body(&mut self) {
        self.has_names = self.names_a_group();
        self.disjunction(false);
        for (start, end, name) in std::mem::take(&mut self.references) {
            if !self.names.contains(&name) {
                let message = format!("There is no capturing group named '{name}' in this regular expression.");
                self.error(1532, start, end - start, message);
            }
        }
        for (start, end, number) in std::mem::take(&mut self.numbers) {
            let groups = self.groups;
            if u32::try_from(groups).is_ok_and(|groups| number <= f64::from(groups)) {
                continue;
            }
            if groups == 0 {
                let message = "This backreference refers to a group that does not exist. There are no capturing groups in this regular expression.";
                self.error(1534, start, end - start, message);
            } else {
                let message = format!(
                    "This backreference refers to a group that does not exist. There are only {groups} capturing groups in this regular expression."
                );
                self.error(1533, start, end - start, message);
            }
        }
    }

    /// Whether a `(?<name>` group appears outside the classes.
    fn names_a_group(&self) -> bool {
        let text: Vec<Option<char>> =
            self.units[self.pos..self.end].iter().map(|u| char::from_u32(u32::from(*u))).collect();
        let (mut escaped, mut in_class) = (false, false);
        for (i, c) in text.iter().enumerate() {
            match c {
                _ if escaped => escaped = false,
                Some('\\') => escaped = true,
                Some('[') => in_class = true,
                Some(']') => in_class = false,
                Some('(')
                    if !in_class
                        && text[i + 1..].starts_with(&[Some('?'), Some('<')])
                        && !matches!(text.get(i + 3), Some(Some('=' | '!'))) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// The alternatives of the body or of a group.
    fn disjunction(&mut self, in_group: bool) {
        let before = std::mem::take(&mut self.sure);
        let mut in_all: Option<BTreeSet<String>> = None;
        loop {
            self.scopes.push(BTreeSet::new());
            self.alternative(in_group);
            self.scopes.pop();
            let sure = std::mem::take(&mut self.sure);
            in_all = Some(in_all.map_or_else(|| sure.clone(), |others| &others & &sure));
            if !self.eat('|') {
                break;
            }
        }
        self.sure = &before | &in_all.unwrap_or_default();
    }

    fn alternative(&mut self, in_group: bool) {
        let mut repeatable = false;
        // What was sure before the part read last.
        let mut before = self.sure.clone();
        while let Some(unit) = self.units.get(self.pos).filter(|_| !self.done()) {
            let start = self.pos;
            let sure = self.sure.clone();
            // Half of a pair is a character like any other.
            let c = char::from_u32(u32::from(*unit)).unwrap_or('\u{fffd}');
            match c {
                '^' | '$' => {
                    self.pos += 1;
                    repeatable = false;
                }
                '\\' => {
                    self.pos += 1;
                    repeatable = !(self.eat('b') || self.eat('B'));
                    if repeatable {
                        self.atom_escape();
                    }
                }
                '(' => repeatable = self.group(),
                '{' if !self.braces(start) => repeatable = true,
                '{' | '*' | '+' | '?' => {
                    self.quantifier(start, repeatable);
                    if self.may_be_none(start) {
                        self.sure.clone_from(&before);
                    }
                    repeatable = false;
                }
                '[' => {
                    self.character_class();
                    repeatable = true;
                }
                ')' if in_group => return,
                ')' | ']' | '}' => {
                    if self.unicode || c == ')' {
                        self.unexpected(start, c);
                    }
                    self.pos += 1;
                    repeatable = true;
                }
                '|' => return,
                '/' if self.form == Form::Literal => return,
                _ => {
                    self.source_character();
                    repeatable = true;
                }
            }
            before = sure;
        }
    }

    /// The end of the quantifier that starts at `start`, of a part that is `repeatable` or not.
    fn quantifier(&mut self, start: usize, repeatable: bool) {
        self.pos += 1;
        self.eat('?');
        if !repeatable {
            let message = "There is nothing available for repetition.";
            self.error(1507, start, self.pos - start, message);
        }
    }

    /// Whether the quantifier at `start` takes no turn of its part: `*`, `?`, `{0}` and `{0,3}`.
    fn may_be_none(&self, start: usize) -> bool {
        let is = |at: usize, c: char| self.units.get(at).is_some_and(|unit| u32::from(*unit) == u32::from(c));
        let zeros = self.units[start + 1..].iter().take_while(|unit| **unit == u16::from(b'0')).count();
        let after = start + 1 + zeros;
        is(start, '*') || is(start, '?') || zeros > 0 && (is(after, ',') || is(after, '}'))
    }

    /// `[…]`, from its bracket.
    fn character_class(&mut self) {
        self.pos += 1;
        if self.sets {
            self.class_set();
        } else {
            self.class_ranges();
        }
        self.expect(']');
    }

    /// The bounds of a quantifier from its `{` at `start` to its last bound; `false` when the brace is an ordinary
    /// character.
    fn braces(&mut self, start: usize) -> bool {
        self.pos += 1;
        let digits = self.pos;
        let least = self.digits();
        if !self.unicode && least.is_none() {
            return false;
        }
        if self.eat(',') {
            let most = self.digits();
            match (least, most) {
                (None, most) if most.is_some() || self.peek(0) == Some('}') => {
                    self.error(1505, digits, 0, "Incomplete quantifier. Digit expected.");
                }
                (None, _) => {
                    self.unexpected(start, '{');
                    return false;
                }
                (Some(least), Some(most)) if least > most && (self.unicode || self.peek(0) == Some('}')) => {
                    self.error(1506, digits, self.pos - digits, "Numbers out of order in quantifier.");
                }
                _ => {}
            }
        } else if least.is_none() {
            self.unexpected(start, '{');
            return false;
        }
        if self.peek(0) != Some('}') {
            if !self.unicode {
                return false;
            }
            self.error(1005, self.pos, 0, "'}' expected.");
            self.pos -= 1;
        }
        true
    }

    /// The number written here, if there is one.
    fn digits(&mut self) -> Option<f64> {
        let mut text = String::new();
        while let Some(digit) = self.peek(0).filter(char::is_ascii_digit) {
            text.push(digit);
            self.pos += 1;
        }
        text.parse().ok()
    }

    /// A group from its `(`; whether a quantifier may follow it.
    fn group(&mut self) -> bool {
        self.pos += 1;
        let mut repeatable = true;
        // The groups of a negative lookaround take no part in a match.
        let mut kept = None;
        if !self.eat('?') {
            self.groups += 1;
        } else if matches!(self.peek(0), Some('=' | '!')) {
            kept = (self.peek(0) == Some('!')).then(|| self.sure.clone());
            self.pos += 1;
            repeatable = !self.unicode;
        } else if self.eat('<') {
            if matches!(self.peek(0), Some('=' | '!')) {
                kept = (self.peek(0) == Some('!')).then(|| self.sure.clone());
                self.pos += 1;
                repeatable = false;
            } else {
                self.group_name(false);
                self.expect('>');
                self.groups += 1;
            }
        } else {
            self.group_flags();
            self.expect(':');
        }
        self.disjunction(true);
        self.sure = kept.unwrap_or_else(|| std::mem::take(&mut self.sure));
        self.expect(')');
        repeatable
    }

    /// The flags of a group, before its `:`.
    fn group_flags(&mut self) {
        let start = self.pos;
        let on = self.modifiers(&[]);
        if self.eat('-') {
            self.modifiers(&on);
            if self.pos == start + 1 {
                let message = "Subpattern flags must be present when there is a minus sign.";
                self.error(1504, start, 1, message);
            }
        }
    }

    /// The flags a group turns on or off; `on` are the ones already named.
    fn modifiers(&mut self, on: &[char]) -> Vec<char> {
        let mut seen = on.to_vec();
        while let Some((flag, size)) =
            (!self.done()).then(|| self.code_point(self.pos)).flatten().filter(|(c, _)| is_name_part(*c))
        {
            if !FLAGS.contains(flag) {
                self.error(1499, self.pos, size, "Unknown regular expression flag.");
            } else if seen.contains(&flag) {
                self.error(1500, self.pos, size, "Duplicate regular expression flag.");
            } else if !"ims".contains(flag) {
                let message = "This regular expression flag cannot be toggled within a subpattern.";
                self.error(1509, self.pos, size, message);
            } else {
                seen.push(flag);
            }
            self.pos += size;
        }
        seen
    }

    /// The character of a name written here and its length: itself, or an escape of it (`\u0041`, `\u{41}`).
    fn name_character(&self) -> Option<(char, usize)> {
        if self.done() {
            return None;
        }
        if self.peek(0) != Some('\\') || self.peek(1) != Some('u') {
            return self.code_point(self.pos).filter(|(c, _)| is_name_part(*c));
        }
        let braced = self.peek(2) == Some('{');
        let first = if braced { 3 } else { 2 };
        let digits: Vec<u32> = (first..)
            .map_while(|i| self.peek(i).and_then(|c| c.to_digit(16)))
            .take(if braced { 6 } else { 4 })
            .collect();
        let whole =
            if braced { !digits.is_empty() && self.peek(first + digits.len()) == Some('}') } else { digits.len() == 4 };
        let value = digits.iter().fold(0, |value, digit| value * 16 + digit);
        let size = first + digits.len() + usize::from(braced);
        char::from_u32(value).filter(|c| whole && is_name_part(*c)).map(|c| (c, size))
    }

    /// The name of a group, or of the group a `\k` refers to.
    fn group_name(&mut self, reference: bool) {
        let start = self.pos;
        let mut name = String::new();
        while let Some((c, size)) = self.name_character() {
            // A name starts with a letter written as itself.
            if name.is_empty() && (c.is_numeric() || self.peek(0) == Some('\\')) {
                break;
            }
            name.push(c);
            self.pos += size;
        }
        if name.is_empty() {
            self.error(1514, start, 0, "Expected a capturing group name.");
        } else if reference {
            self.references.push((start, self.pos, name));
        } else if self.scopes.iter().any(|scope| scope.contains(&name)) {
            let message = "Named capturing groups with the same name must be mutually exclusive to each other.";
            self.error(1515, start, self.pos - start, message);
        } else {
            if !self.names.contains(&name) {
                self.names.push(name.clone());
            }
            self.sure.insert(name.clone());
            self.scopes.last_mut().expect("a scope").insert(name);
        }
    }

    /// What follows a `\` outside a class.
    fn atom_escape(&mut self) {
        match self.peek(0) {
            Some('k') => {
                self.pos += 1;
                if self.eat('<') {
                    self.group_name(true);
                    self.expect('>');
                } else if self.unicode || self.has_names {
                    let message = "'\\k' must be followed by a capturing group name enclosed in angle brackets.";
                    self.error(1510, self.pos - 2, 2, message);
                }
            }
            Some('q') if self.sets => {
                self.pos += 1;
                self.error(1511, self.pos - 2, 2, "'\\q' is only available inside character class.");
            }
            Some('1'..='9') => {
                let start = self.pos;
                if let Some(number) = self.digits() {
                    self.numbers.push((start, self.pos, number));
                }
            }
            _ => {
                if !self.class_escape() {
                    self.character_escape(true);
                }
            }
        }
    }

    /// One character as written: a whole pair with `u` or `v`, a unit otherwise. Its units.
    pub fn source_character(&mut self) -> Vec<u16> {
        let size = if self.unicode { self.code_point(self.pos).map_or(1, |(_, size)| size) } else { 1 };
        let start = self.pos;
        self.pos = (self.pos + size).min(self.end);
        self.units[start..self.pos].to_vec()
    }

    /// The character an escape stands for, from after its `\`: its units, none for a `\` before nothing.
    pub fn character_escape(&mut self, atom: bool) -> Vec<u16> {
        let one = |c: char| c.encode_utf16(&mut [0; 2]).to_vec();
        match self.peek(0) {
            None if self.done() => {
                self.error(1513, self.pos - 1, 1, "Undetermined character escape.");
                one('\\')
            }
            Some('c') => {
                self.pos += 1;
                if let Some(letter) = self.peek(0).filter(char::is_ascii_alphabetic) {
                    self.pos += 1;
                    return vec![u16::try_from(u32::from(letter) & 0x1f).unwrap_or(0)];
                }
                if self.unicode {
                    self.error(1512, self.pos - 2, 2, "'\\c' must be followed by an ASCII letter.");
                } else if atom {
                    self.pos -= 1;
                    return one('\\');
                }
                self.units.get(self.pos).filter(|_| !self.done()).map_or_else(Vec::new, |unit| vec![*unit])
            }
            Some(c) if "^$/\\.*+?()[]{}|".contains(c) => {
                self.pos += 1;
                one(c)
            }
            _ => self.escape_sequence(atom),
        }
    }

    /// The escapes the language's strings have too, from after the `\`.
    fn escape_sequence(&mut self, atom: bool) -> Vec<u16> {
        let start = self.pos - 1;
        let unit = self.units[self.pos];
        let c = self.peek(0);
        self.pos += 1;
        match c {
            Some('0') if !self.peek(0).is_some_and(|c| c.is_ascii_digit()) => vec![0],
            Some(digit @ '0'..='7') => self.octal_escape(start, digit, atom),
            Some(digit @ ('8' | '9')) => {
                if atom {
                    self.error(1488, start, 2, format!("Escape sequence '\\{digit}' is not allowed."));
                } else {
                    let message = "Decimal escape sequences and backreferences are not allowed in a character class.";
                    self.error(1537, start, 2, message);
                }
                vec![unit]
            }
            Some('b') => vec![8],
            Some('t') => vec![9],
            Some('n') => vec![10],
            Some('v') => vec![11],
            Some('f') => vec![12],
            Some('r') => vec![13],
            Some('u') if self.peek(0) == Some('{') => self.extended_escape(start),
            Some('u') => self.unicode_escape(start),
            // Without its digits, the text read so far.
            Some('x') => self.hexadecimal(2).map_or_else(|| self.units[start..self.pos].to_vec(), |unit| vec![unit]),
            _ => {
                if self.unicode {
                    let message = "This character cannot be escaped in a regular expression.";
                    self.error(1535, start, 2, message);
                }
                vec![unit]
            }
        }
    }

    /// `\1` to `\377` in a class, or `\0` before a digit.
    fn octal_escape(&mut self, start: usize, first: char, atom: bool) -> Vec<u16> {
        let is_octal = |c: Option<char>| c.is_some_and(|c| ('0'..='7').contains(&c));
        if first <= '3' && is_octal(self.peek(0)) {
            self.pos += 1;
        }
        if is_octal(self.peek(0)) {
            self.pos += 1;
        }
        let value = self.units[start + 1..self.pos].iter().fold(0, |value, unit| value * 8 + (unit - 0x30));
        let written = format!("\\x{value:02x}");
        if !atom && first != '0' {
            let message = format!(
                "Octal escape sequences and backreferences are not allowed in a character class. If this was intended as an escape sequence, use the syntax '{written}' instead."
            );
            self.error(1536, start, self.pos - start, message);
        } else {
            let message = format!("Octal escape sequences are not allowed. Use the syntax '{written}'.");
            self.error(1487, start, self.pos - start, message);
        }
        vec![value]
    }

    /// `count` hexadecimal digits; TS1125 where one is missing.
    fn hexadecimal(&mut self, count: usize) -> Option<u16> {
        let mut value = 0;
        for _ in 0..count {
            let Some(digit) = self.peek(0).and_then(|c| c.to_digit(16)) else {
                self.error(1125, self.pos, 0, "Hexadecimal digit expected.");
                return None;
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        u16::try_from(value).ok()
    }

    /// `\uD835`, and with `u` or `v` the whole pair `\uD835\uDE08`; without its digits, the text read so far.
    fn unicode_escape(&mut self, start: usize) -> Vec<u16> {
        let Some(high) = self.hexadecimal(4) else { return self.units[start..self.pos].to_vec() };
        if self.unicode && (0xD800..0xDC00).contains(&high) && self.peek(0) == Some('\\') && self.peek(1) == Some('u') {
            let digits: Option<Vec<u32>> = (2..6).map(|i| self.peek(i).and_then(|c| c.to_digit(16))).collect();
            let low = digits.map(|d| d.into_iter().fold(0, |value, digit| value * 16 + digit));
            if let Some(low) = low.and_then(|low| u16::try_from(low).ok()).filter(|l| (0xDC00..0xE000).contains(l)) {
                self.pos += 6;
                return vec![high, low];
            }
        }
        vec![high]
    }

    /// `\u{1D608}`: TS1538 without `u` or `v`.
    fn extended_escape(&mut self, start: usize) -> Vec<u16> {
        self.pos += 1;
        let mut value: Option<u32> = None;
        while let Some(digit) = self.peek(0).and_then(|c| c.to_digit(16)) {
            value = Some(value.unwrap_or(0).saturating_mul(16).saturating_add(digit));
            self.pos += 1;
        }
        match value {
            None => self.error(1125, self.pos, 0, "Hexadecimal digit expected."),
            Some(value) if value > 0x0010_FFFF => {
                let message = "An extended Unicode escape value must be between 0x0 and 0x10FFFF inclusive.";
                self.error(1198, start + 3, self.pos - start - 3, message);
                self.eat('}');
            }
            Some(_) if self.done() => self.error(1126, self.pos, 0, "Unexpected end of text."),
            Some(_) if self.eat('}') => {}
            Some(_) => {
                self.error(1199, self.pos, 0, "Unterminated Unicode escape sequence.");
                value = None;
            }
        }
        if !self.unicode {
            let message = "Unicode escape sequences are only available when the Unicode (u) flag or the Unicode Sets (v) flag is set.";
            self.error(1538, start, self.pos - start, message);
        }
        // A value out of range is no character, and no class either: no order is asked of it.
        value.and_then(char::from_u32).map_or_else(|| vec![0, 0], |c| c.encode_utf16(&mut [0; 2]).to_vec())
    }
}
