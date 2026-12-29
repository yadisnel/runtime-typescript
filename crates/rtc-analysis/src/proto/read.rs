//! The declarations of a `.proto` file, with the types that they name still as they are written.

use super::token::{Token, next};
use super::{Error, Kind, Label};

/// How many messages may be inside each other.
const MOST_LEVELS: usize = 32;
/// The greatest number of a field.
const LAST_FIELD: u64 = 536_870_911;
/// The numbers that Protocol Buffers keeps for itself.
const KEPT: std::ops::RangeInclusive<u64> = 19_000..=19_999;
/// What a file starts with.
const FIRST_LINE: &str = "a schema starts with `syntax = \"proto3\";`";

/// A name and its place.
#[derive(Clone, Debug, Default)]
pub(super) struct Name {
    pub text: String,
    pub at: usize,
}

/// The type of a value as it is written.
#[derive(Clone, Debug)]
pub(super) enum Written {
    Known(Kind),
    /// The name of a message or of an enum.
    Named(Name),
}

#[derive(Debug)]
pub(super) struct WrittenField {
    pub name: Name,
    pub number: (u32, usize),
    pub label: Label,
    /// What the option `packed` says, and its place.
    pub packed: Option<(bool, usize)>,
    pub json_name: Option<String>,
    /// The type of the keys of a map.
    pub key: Option<Kind>,
    pub kind: Written,
}

/// The numbers and the names that no field and no value of an enum may have.
#[derive(Debug, Default)]
pub(super) struct Reserved {
    pub numbers: Vec<(i64, i64)>,
    pub names: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct WrittenMessage {
    /// The message around it, by its place in the file.
    pub outer: Option<usize>,
    pub name: Name,
    pub fields: Vec<WrittenField>,
    pub one_ofs: Vec<Name>,
    pub reserved: Reserved,
}

#[derive(Debug, Default)]
pub(super) struct WrittenEnum {
    pub outer: Option<usize>,
    pub name: Name,
    /// The names, the numbers and the places of the numbers.
    pub values: Vec<(Name, i32, usize)>,
    pub is_alias_allowed: bool,
    pub reserved: Reserved,
}

/// What a file declares.
#[derive(Debug, Default)]
pub(super) struct File {
    pub package: String,
    pub messages: Vec<WrittenMessage>,
    pub enums: Vec<WrittenEnum>,
}

/// The value of an option.
enum Setting {
    Word(String),
    Text(String),
    Other,
}

struct Reader<'t> {
    text: &'t str,
    token: Token<'t>,
    /// Where the word starts and where it ends.
    at: usize,
    end: usize,
    file: File,
}

/// Reads the text of a file.
pub(super) fn file(text: &str) -> Result<File, Error> {
    let (token, at, end) = next(text, 0)?;
    let mut reader = Reader { text, token, at, end, file: File::default() };
    reader.first_line()?;
    let mut has_package = false;
    loop {
        match reader.token {
            Token::End => return Ok(reader.file),
            Token::Mark(';') => reader.step()?,
            Token::Name("package") if has_package => return reader.fail("there is another package"),
            Token::Name("package") => {
                reader.step()?;
                reader.file.package = reader.path()?.text;
                has_package = true;
                reader.mark(';')?;
            }
            Token::Name("message") => reader.message(None, 1)?,
            Token::Name("enum") => reader.enumeration(None)?,
            Token::Name("option") => drop(reader.option()?),
            Token::Name("service") => {
                reader.step()?;
                reader.name()?;
                reader.block()?;
            }
            Token::Name("syntax") => return reader.fail("the syntax is written once, before anything else"),
            Token::Name("import") => return reader.fail("a schema is one file, without imports"),
            Token::Name("extend") => return reader.fail("proto3 has no extensions"),
            _ => return reader.fail("expected a declaration"),
        }
    }
}

impl Reader<'_> {
    fn fail<T>(&self, message: impl Into<String>) -> Result<T, Error> {
        Err(Error::new(self.at, message))
    }

    /// Goes to the next word.
    fn step(&mut self) -> Result<(), Error> {
        (self.token, self.at, self.end) = next(self.text, self.end)?;
        Ok(())
    }

    fn mark(&mut self, mark: char) -> Result<(), Error> {
        if self.token == Token::Mark(mark) { self.step() } else { self.fail(format!("expected `{mark}`")) }
    }

    /// Goes past `mark` when it is the word here.
    fn takes(&mut self, mark: char) -> Result<bool, Error> {
        let is_it = self.token == Token::Mark(mark);
        if is_it {
            self.step()?;
        }
        Ok(is_it)
    }

    fn name(&mut self) -> Result<Name, Error> {
        let Token::Name(text) = self.token else { return self.fail("expected a name") };
        let name = Name { text: text.to_owned(), at: self.at };
        self.step()?;
        Ok(name)
    }

    /// Names joined by points, which may start with one.
    fn path(&mut self) -> Result<Name, Error> {
        let at = self.at;
        let mut text = String::new();
        if self.takes('.')? {
            text.push('.');
        }
        text.push_str(&self.name()?.text);
        while self.takes('.')? {
            text.push('.');
            text.push_str(&self.name()?.text);
        }
        Ok(Name { text, at })
    }

    /// An integer with its sign.
    fn integer(&mut self) -> Result<i64, Error> {
        let at = self.at;
        let is_negative = self.takes('-')?;
        let Token::Integer(value) = self.token else { return self.fail("expected a number") };
        self.step()?;
        let value = i64::try_from(value).ok().map(|value| if is_negative { -value } else { value });
        value
            .filter(|value| i32::try_from(*value).is_ok())
            .ok_or_else(|| Error::new(at, "this number does not fit in 32 bits"))
    }

    /// `syntax = "proto3";`
    fn first_line(&mut self) -> Result<(), Error> {
        if self.token != Token::Name("syntax") {
            return self.fail(FIRST_LINE);
        }
        self.step()?;
        self.mark('=')?;
        if self.token != Token::Text("proto3") {
            return self.fail(FIRST_LINE);
        }
        self.step()?;
        self.mark(';')
    }

    /// Goes past what is between two marks, whatever it is.
    fn block(&mut self) -> Result<(), Error> {
        self.mark('{')?;
        let mut open = 1;
        while open > 0 {
            match self.token {
                Token::Mark('{') => open += 1,
                Token::Mark('}') => open -= 1,
                Token::End => return self.fail("expected `}`"),
                _ => {}
            }
            self.step()?;
        }
        Ok(())
    }

    /// `option name = value;`
    fn option(&mut self) -> Result<(String, Setting), Error> {
        self.step()?;
        let (name, setting) = self.setting()?;
        self.mark(';')?;
        Ok((name.text, setting))
    }

    /// `name = value`, where a part of the name may be in brackets.
    fn setting(&mut self) -> Result<(Name, Setting), Error> {
        let mut name = Name { text: String::new(), at: self.at };
        loop {
            if self.takes('(')? {
                name.text.push('(');
                name.text.push_str(&self.path()?.text);
                self.mark(')')?;
                name.text.push(')');
            } else {
                name.text.push_str(&self.name()?.text);
            }
            if !self.takes('.')? {
                break;
            }
            name.text.push('.');
        }
        self.mark('=')?;
        let setting = match self.token {
            Token::Mark('{') => {
                self.block()?;
                return Ok((name, Setting::Other));
            }
            Token::Name(word) => Setting::Word(word.to_owned()),
            Token::Text(text) => Setting::Text(text.to_owned()),
            Token::Mark('-' | '+') => {
                self.step()?;
                Setting::Other
            }
            Token::Integer(_) | Token::Decimal => Setting::Other,
            _ => return self.fail("expected a value"),
        };
        self.step()?;
        // Texts one after the other are one.
        while matches!(self.token, Token::Text(_)) {
            self.step()?;
        }
        Ok((name, setting))
    }

    /// `message Name { … }`, inside `outer`.
    fn message(&mut self, outer: Option<usize>, level: usize) -> Result<(), Error> {
        if level > MOST_LEVELS {
            return self.fail(format!("there are more than {MOST_LEVELS} messages inside each other"));
        }
        self.step()?;
        let name = self.name()?;
        self.mark('{')?;
        let here = self.file.messages.len();
        self.file.messages.push(WrittenMessage { outer, name, ..WrittenMessage::default() });
        while !self.takes('}')? {
            match self.token {
                Token::Mark(';') => self.step()?,
                Token::Name("message") => self.message(Some(here), level + 1)?,
                Token::Name("enum") => self.enumeration(Some(here))?,
                Token::Name("option") => drop(self.option()?),
                Token::Name("oneof") => self.one_of(here)?,
                Token::Name("reserved") => {
                    let reserved = self.reserved()?;
                    let own = &mut self.file.messages[here].reserved;
                    own.numbers.extend(reserved.numbers);
                    own.names.extend(reserved.names);
                }
                Token::Name("extensions" | "extend") => return self.fail("proto3 has no extensions"),
                Token::Name("required") => return self.fail("proto3 has no `required` fields"),
                Token::Name("group") => return self.fail("proto3 has no groups"),
                Token::Name("optional") => {
                    self.step()?;
                    self.field(here, Label::Optional)?;
                }
                Token::Name("repeated") => {
                    self.step()?;
                    self.field(here, Label::Repeated { packed: false })?;
                }
                Token::Name(_) | Token::Mark('.') => self.field(here, Label::One)?,
                _ => return self.fail("expected `}`"),
            }
        }
        Ok(())
    }

    /// `oneof name { … }` of the message `here`.
    fn one_of(&mut self, here: usize) -> Result<(), Error> {
        self.step()?;
        let name = self.name()?;
        let at = name.at;
        self.mark('{')?;
        let place = self.file.messages[here].one_ofs.len();
        self.file.messages[here].one_ofs.push(name);
        let before = self.file.messages[here].fields.len();
        while !self.takes('}')? {
            match self.token {
                Token::Mark(';') => self.step()?,
                Token::Name("option") => drop(self.option()?),
                Token::Name("optional" | "repeated" | "required") => {
                    return self.fail("a field of a `oneof` has no label");
                }
                Token::Name(_) | Token::Mark('.') => self.field(here, Label::OneOf(place))?,
                _ => return self.fail("expected `}`"),
            }
        }
        if self.file.messages[here].fields.len() == before {
            return Err(Error::new(at, "a `oneof` has at least one field"));
        }
        Ok(())
    }

    /// `type name = 1 [options];` of the message `here`.
    fn field(&mut self, here: usize, label: Label) -> Result<(), Error> {
        let at = self.at;
        let kind = self.path()?;
        let (key, kind) = if kind.text == "map" && self.takes('<')? {
            if label != Label::One {
                return Err(Error::new(at, "a map has no label"));
            }
            let (key, kind) = self.map()?;
            (Some(key), kind)
        } else {
            (None, written(kind))
        };
        let name = self.name()?;
        self.mark('=')?;
        let number = self.number()?;
        let mut field = WrittenField { name, number, label, packed: None, json_name: None, key, kind };
        if self.takes('[')? {
            self.field_options(&mut field)?;
        }
        self.mark(';')?;
        self.file.messages[here].fields.push(field);
        Ok(())
    }

    /// The types of a map after its `<`.
    fn map(&mut self) -> Result<(Kind, Written), Error> {
        let key = self.path()?;
        let Some(kind) = Kind::of_word(&key.text).filter(Kind::is_key) else {
            return Err(Error::new(key.at, "a key is an integer, a boolean or a string"));
        };
        self.mark(',')?;
        let value = self.path()?;
        if value.text == "map" && self.token == Token::Mark('<') {
            return Err(Error::new(value.at, "the values of a map are no maps"));
        }
        self.mark('>')?;
        Ok((kind, written(value)))
    }

    /// The number of a field.
    fn number(&mut self) -> Result<(u32, usize), Error> {
        let at = self.at;
        let Token::Integer(number) = self.token else { return self.fail("expected a number") };
        if KEPT.contains(&number) {
            return self.fail("the numbers from 19000 to 19999 are reserved by Protocol Buffers");
        }
        let fits = u32::try_from(number).ok().filter(|_| (1..=LAST_FIELD).contains(&number));
        let Some(number) = fits else {
            return self.fail(format!("a field has a number from 1 to {LAST_FIELD}"));
        };
        self.step()?;
        Ok((number, at))
    }

    /// The options of a field after its `[`.
    fn field_options(&mut self, field: &mut WrittenField) -> Result<(), Error> {
        loop {
            let (name, setting) = self.setting()?;
            match (name.text.as_str(), setting) {
                ("default", _) => return Err(Error::new(name.at, "proto3 has no default values")),
                ("packed", Setting::Word(word)) => field.packed = Some((word == "true", name.at)),
                ("json_name", Setting::Text(text)) if !text.contains('\\') => field.json_name = Some(text),
                ("packed" | "json_name", _) => {
                    return Err(Error::new(name.at, "this option has another type of value"));
                }
                _ => {}
            }
            if !self.takes(',')? {
                return self.mark(']');
            }
        }
    }

    /// `reserved 2, 4 to 6;` or `reserved "name";`
    fn reserved(&mut self) -> Result<Reserved, Error> {
        self.step()?;
        let mut reserved = Reserved::default();
        loop {
            if let Token::Text(name) = self.token {
                reserved.names.push(name.to_owned());
                self.step()?;
            } else {
                let first = self.integer()?;
                let mut last = first;
                if self.token == Token::Name("to") {
                    self.step()?;
                    if self.token == Token::Name("max") {
                        self.step()?;
                        last = i64::MAX;
                    } else {
                        last = self.integer()?;
                    }
                }
                reserved.numbers.push((first, last));
            }
            if !self.takes(',')? {
                self.mark(';')?;
                return Ok(reserved);
            }
        }
    }

    /// `enum Name { … }`, inside `outer`.
    fn enumeration(&mut self, outer: Option<usize>) -> Result<(), Error> {
        self.step()?;
        let name = self.name()?;
        let mut found = WrittenEnum { outer, name, ..WrittenEnum::default() };
        self.mark('{')?;
        while !self.takes('}')? {
            match self.token {
                Token::Mark(';') => self.step()?,
                Token::Name("option") => {
                    let option = self.option()?;
                    if let (name, Setting::Word(word)) = &option {
                        found.is_alias_allowed |= name == "allow_alias" && word == "true";
                    }
                }
                Token::Name("reserved") => {
                    let reserved = self.reserved()?;
                    found.reserved.numbers.extend(reserved.numbers);
                    found.reserved.names.extend(reserved.names);
                }
                Token::Name(_) => found.values.push(self.value()?),
                _ => return self.fail("expected `}`"),
            }
        }
        self.file.enums.push(found);
        Ok(())
    }

    /// `NAME = 1 [options];` of an enum.
    fn value(&mut self) -> Result<(Name, i32, usize), Error> {
        let name = self.name()?;
        self.mark('=')?;
        let at = self.at;
        let number = self.integer()?;
        let Ok(number) = i32::try_from(number) else { return self.fail("expected a number") };
        if self.takes('[')? {
            self.setting()?;
            while self.takes(',')? {
                self.setting()?;
            }
            self.mark(']')?;
        }
        self.mark(';')?;
        Ok((name, number, at))
    }
}

/// The type that `name` is.
fn written(name: Name) -> Written {
    Kind::of_word(&name.text).map_or(Written::Named(name), Written::Known)
}
