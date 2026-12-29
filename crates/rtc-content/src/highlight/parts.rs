//! The reader of the expressions of Oniguruma that the grammars have.

use super::classes::{Set, literal, property, shorthand};

/// A part of an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Something that ECMAScript writes the same.
    Same(String),
    /// Several parts, one after the other.
    Seq(Vec<Self>),
    /// The first of several parts that matches.
    Any(Vec<Self>),
    /// A group with its number.
    Group(usize, Box<Self>),
    /// A part that is not tried again once it matches.
    Atomic(Box<Self>),
    /// A part some times.
    Repeat { part: Box<Self>, min: u32, max: Option<u32>, is_lazy: bool },
    /// What goes before or after a place.
    Look { is_behind: bool, is_not: bool, part: Box<Self> },
    /// A part that takes small and capital letters as the same, or not.
    Fold(bool, Box<Self>),
    /// The part of a group, again.
    Call(Target),
    /// The text of a group, again.
    Back(Target),
    /// The start of the text.
    Start,
    /// The place where the last match ended.
    Anchor,
}

/// A group, by its number or its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Number(usize),
    Name(String),
}

/// An expression that is read.
#[derive(Clone, Debug)]
pub(super) struct Expression {
    pub part: Part,
    /// How many groups it has.
    pub groups: usize,
    /// The groups that have a name.
    pub names: Vec<(String, usize)>,
}

/// The options that a part has.
#[derive(Clone, Copy, Debug, Default)]
struct Flags {
    /// The spaces and the comments are not of the expression.
    is_free: bool,
    folds: bool,
    /// The dot is the end of a line too.
    is_whole: bool,
}

struct Reader<'e> {
    text: &'e str,
    at: usize,
    flags: Flags,
    is_ascii: bool,
    groups: usize,
    names: Vec<(String, usize)>,
}

type Read<T> = Result<T, String>;

/// Reads an expression; `is_ascii` when the texts where it is searched have only those characters.
pub(super) fn read(text: &str, is_ascii: bool) -> Read<Expression> {
    let mut reader = Reader { text, at: 0, flags: Flags::default(), is_ascii, groups: 0, names: Vec::new() };
    let part = reader.any()?;
    if reader.at < text.len() {
        return Err(format!("a group that nothing opens closes at {}", reader.at));
    }
    Ok(Expression { part, groups: reader.groups, names: reader.names })
}

impl<'e> Reader<'e> {
    fn rest(&self) -> &'e str {
        &self.text[self.at..]
    }

    fn take(&mut self, wanted: &str) -> bool {
        let is_next = self.rest().starts_with(wanted);
        self.at += if is_next { wanted.len() } else { 0 };
        is_next
    }

    fn next(&mut self) -> Read<char> {
        let c = self.rest().chars().next().ok_or("the expression ends too soon")?;
        self.at += c.len_utf8();
        Ok(c)
    }

    /// Takes what is before `end`, and `end`.
    fn until(&mut self, end: &str) -> Read<&'e str> {
        let (text, _) = self.rest().split_once(end).ok_or_else(|| format!("there is no `{end}`"))?;
        self.at += text.len() + end.len();
        Ok(text)
    }

    /// Goes over the spaces and the comments that are not of the expression.
    fn skip_free(&mut self) {
        loop {
            if self.take("(?#") {
                self.at += self.rest().find(')').map_or(self.rest().len(), |end| end + 1);
            } else if self.flags.is_free && self.rest().starts_with(|c: char| c.is_ascii_whitespace()) {
                self.at += 1;
            } else if self.flags.is_free && self.rest().starts_with('#') {
                self.at += self.rest().find('\n').unwrap_or(self.rest().len());
            } else {
                return;
            }
        }
    }

    /// The alternatives until the end of the group.
    fn any(&mut self) -> Read<Part> {
        let mut ways = vec![self.sequence()?];
        while self.take("|") {
            ways.push(self.sequence()?);
        }
        Ok(if ways.len() == 1 { ways.remove(0) } else { Part::Any(ways) })
    }

    fn sequence(&mut self) -> Read<Part> {
        let mut parts = Vec::new();
        loop {
            self.skip_free();
            if self.rest().is_empty() || self.rest().starts_with(['|', ')']) {
                return Ok(Part::Seq(parts));
            }
            let mut part = self.one()?;
            self.skip_free();
            while let Some((repeated, length)) = repeat(self.rest(), &part) {
                part = repeated;
                self.at += length;
                self.skip_free();
            }
            parts.push(part);
        }
    }

    fn one(&mut self) -> Read<Part> {
        Ok(match self.next()? {
            '(' => return self.group(),
            '[' => Part::Same(self.set()?),
            '\\' => return self.escape(),
            '.' => Part::Same(if self.flags.is_whole { r"[\s\S]" } else { r"[^\n]" }.to_owned()),
            '^' => Part::Same(r"(?<![^\n])".to_owned()),
            '$' => Part::Same(r"(?![^\n])".to_owned()),
            c => Part::Same(literal(c)),
        })
    }

    /// A group after its parenthesis.
    fn group(&mut self) -> Read<Part> {
        let looks = [("?=", false, false), ("?!", false, true), ("?<=", true, false), ("?<!", true, true)];
        for (sign, is_behind, is_not) in looks {
            if self.take(sign) {
                return Ok(Part::Look { is_behind, is_not, part: Box::new(self.inside()?) });
            }
        }
        if self.take("?:") {
            return self.inside();
        }
        if self.take("?>") {
            return Ok(Part::Atomic(Box::new(self.inside()?)));
        }
        if self.take("?~") {
            return self.absent();
        }
        if self.take("?(") {
            return self.condition();
        }
        if self.rest().starts_with("?<") || !self.rest().starts_with('?') {
            self.groups += 1;
            let number = self.groups;
            if self.take("?<") {
                let name = self.until(">")?.to_owned();
                self.names.push((name, number));
            }
            return Ok(Part::Group(number, Box::new(self.inside()?)));
        }
        self.at += 1;
        self.options()
    }

    /// What is inside a group, whose options end with it.
    fn inside(&mut self) -> Read<Part> {
        let flags = self.flags;
        let part = self.any()?;
        self.flags = flags;
        if self.take(")") { Ok(part) } else { Err("a group does not close".to_owned()) }
    }

    /// The options of what is left of the group, or those of a group of their own.
    fn options(&mut self) -> Read<Part> {
        let before = self.flags;
        let mut is_on = true;
        let is_apart = loop {
            match self.next()? {
                '-' => is_on = false,
                'x' => self.flags.is_free = is_on,
                'i' => self.flags.folds = is_on,
                'm' => self.flags.is_whole = is_on,
                ':' => break true,
                ')' => break false,
                c => return Err(format!("the option `{c}` is not known")),
            }
        };
        let folds = self.flags.folds;
        let part = if is_apart {
            let part = self.any()?;
            self.flags = before;
            if !self.take(")") {
                return Err("a group does not close".to_owned());
            }
            part
        } else {
            self.any()?
        };
        Ok(if folds == before.folds { part } else { Part::Fold(folds, Box::new(part)) })
    }

    /// The longest text that does not have the part.
    fn absent(&mut self) -> Read<Part> {
        let part = Box::new(self.inside()?);
        let any = Part::Same(r"[\s\S]".to_owned());
        let one = Part::Seq(vec![Part::Look { is_behind: false, is_not: true, part }, any]);
        Ok(Part::Repeat { part: Box::new(one), min: 0, max: None, is_lazy: false })
    }

    /// One part when a group has matched and another one when not. ECMAScript cannot ask that: the second one goes
    /// first.
    fn condition(&mut self) -> Read<Part> {
        self.until(")")?;
        let Part::Any(mut ways) = self.inside()? else { return Err("a condition has two parts".to_owned()) };
        ways.reverse();
        Ok(Part::Any(ways))
    }

    fn escape(&mut self) -> Read<Part> {
        let c = self.next()?;
        if let Some(set) = shorthand(c, self.is_ascii) {
            return Ok(Part::Same(set));
        }
        Ok(match c {
            'A' => Part::Start,
            'G' => Part::Anchor,
            'z' => Part::Same(r"(?![\s\S])".to_owned()),
            'Z' => Part::Same(r"(?=\n?(?![\s\S]))".to_owned()),
            'R' => Part::Same(r"(?:\r\n|[\n\v\f\r\x85\u2028\u2029])".to_owned()),
            'b' | 'B' => Part::Same(self.edge(c == 'B')),
            'g' | 'k' => {
                let target = if self.take("<") { self.until(">")? } else { return Ok(Part::Same(literal(c))) };
                let target = target.parse().map_or_else(|_| Target::Name(target.to_owned()), Target::Number);
                if c == 'g' { Part::Call(target) } else { Part::Back(target) }
            }
            '1'..='9' => {
                let digits = self.rest().bytes().take_while(u8::is_ascii_digit).count();
                let number = self.text[self.at - 1..self.at + digits].parse().map_err(|_| "a number is too large")?;
                self.at += digits;
                Part::Back(Target::Number(number))
            }
            'p' | 'P' => {
                self.take("{");
                Part::Same(property(self.until("}")?, c == 'P', self.is_ascii))
            }
            _ => Part::Same(self.characters(c)?.into_iter().map(literal).collect()),
        })
    }

    /// The edge of a word, or any other place.
    fn edge(&self, is_not: bool) -> String {
        if self.is_ascii {
            return if is_not { r"\B" } else { r"\b" }.to_owned();
        }
        let word = shorthand('w', false).unwrap_or_default();
        let (first, second) = if is_not { ("=", "!") } else { ("!", "=") };
        format!("(?:(?<={word})(?{first}{word})|(?<!{word})(?{second}{word}))")
    }

    /// The characters that an escape is, after its letter `c`.
    fn characters(&mut self, c: char) -> Read<Vec<char>> {
        Ok(vec![match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\u{c}',
            'v' => '\u{b}',
            'a' => '\u{7}',
            'e' => '\u{1b}',
            '0' => '\0',
            'x' if self.take("{") => {
                return Ok(self.until("}")?.split_whitespace().filter_map(code_point).collect());
            }
            'x' => return self.bytes(),
            'u' => {
                let digits = self.rest().get(..4).ok_or("an escape is not whole")?;
                self.at += digits.len();
                return Ok(code_point(digits).into_iter().collect());
            }
            c => c,
        }])
    }

    /// The character of the bytes `\xHH`, which are of UTF-8 from 128.
    fn bytes(&mut self) -> Read<Vec<char>> {
        let mut bytes = Vec::new();
        loop {
            let digits = self.rest().bytes().take(2).take_while(u8::is_ascii_hexdigit).count();
            let byte = u8::from_str_radix(&self.rest()[..digits], 16).map_err(|_| "an escape is not whole")?;
            self.at += digits;
            bytes.push(byte);
            if let Ok(text) = std::str::from_utf8(&bytes) {
                return Ok(text.chars().collect());
            }
            if !self.take("\\x") {
                return Ok(vec![char::from(byte)]);
            }
        }
    }

    /// A set after its bracket.
    fn set(&mut self) -> Read<String> {
        let is_other = self.take("^");
        let mut set = Set::default();
        // A bracket that closes nothing is a character.
        if self.take("]") {
            set.add(&literal(']'));
        }
        loop {
            if self.take("]") {
                return Ok(set.finish(is_other));
            }
            if self.take("&&") {
                set.and();
                continue;
            }
            if self.take("[:") {
                let name = self.until(":]")?;
                let (name, is_other) = name.strip_prefix('^').map_or((name, false), |name| (name, true));
                let known = super::classes::posix(name, is_other, self.is_ascii);
                set.add(&known.ok_or_else(|| format!("the set `{name}` is not known"))?);
                continue;
            }
            if self.take("[") {
                set.add(&self.set()?);
                continue;
            }
            self.set_character(&mut set)?;
        }
    }

    /// A character of a set, a range of them, or what an escape means.
    fn set_character(&mut self, set: &mut Set) -> Read<()> {
        let first = match self.set_escape()? {
            Ok(characters) => characters,
            Err(part) => {
                set.add(&part);
                return Ok(());
            }
        };
        let is_range = self.rest().starts_with('-') && !self.rest().starts_with("-]") && !self.rest().starts_with("-[");
        let [one] = first[..] else {
            for c in first {
                set.add(&literal(c));
            }
            return Ok(());
        };
        if !is_range {
            set.add(&literal(one));
            return Ok(());
        }
        let before = self.at;
        self.at += 1;
        match self.set_escape()? {
            Ok(last) if last.len() == 1 && last[0] >= one => set.add_range(one, last[0]),
            // The hyphen is a character before a set.
            _ => {
                self.at = before + 1;
                set.add(&literal(one));
                set.add(&literal('-'));
            }
        }
        Ok(())
    }

    /// The characters at the reader in a set, or the set of an escape.
    fn set_escape(&mut self) -> Read<Result<Vec<char>, String>> {
        let c = self.next()?;
        if c != '\\' {
            return Ok(Ok(vec![c]));
        }
        let c = self.next()?;
        if let Some(set) = shorthand(c, self.is_ascii) {
            return Ok(Err(set));
        }
        match c {
            'p' | 'P' => {
                self.take("{");
                Ok(Err(property(self.until("}")?, c == 'P', self.is_ascii)))
            }
            'b' => Ok(Ok(vec!['\u{8}'])),
            _ => self.characters(c).map(Ok),
        }
    }
}

fn code_point(digits: &str) -> Option<char> {
    u32::from_str_radix(digits, 16).ok().and_then(char::from_u32)
}

/// The part with the repetition that `text` starts with, and the bytes of that.
fn repeat(text: &str, part: &Part) -> Option<(Part, usize)> {
    let (min, max, length) = match text.chars().next()? {
        '?' => (0, Some(1), 1),
        '*' => (0, None, 1),
        '+' => (1, None, 1),
        '{' => bounds(text)?,
        _ => return None,
    };
    let after = &text[length..];
    // `a{2}+` repeats a repetition, and `a{3,1}` is one that is not tried again.
    let is_swapped = max.is_some_and(|max| max < min);
    let is_atomic = is_swapped || (after.starts_with('+') && length == 1);
    let is_lazy = after.starts_with('?');
    let (min, max) = if is_swapped { (max.unwrap_or(0), Some(min)) } else { (min, max) };
    let repeated = Part::Repeat { part: Box::new(part.clone()), min, max, is_lazy };
    let length = length + usize::from(is_lazy || (is_atomic && !is_swapped));
    Some((if is_atomic { Part::Atomic(Box::new(repeated)) } else { repeated }, length))
}

/// The bounds between braces, and their bytes; a brace that has none is a character.
fn bounds(text: &str) -> Option<(u32, Option<u32>, usize)> {
    let (inside, _) = text.strip_prefix('{')?.split_once('}')?;
    let length = inside.len() + 2;
    let Some((min, max)) = inside.split_once(',') else {
        let count = inside.parse().ok()?;
        return Some((count, Some(count), length));
    };
    if min.is_empty() && max.is_empty() {
        return None;
    }
    let number = |text: &str| if text.is_empty() { Some(None) } else { text.parse().ok().map(Some) };
    Some((number(min)?.unwrap_or(0), number(max)?, length))
}
