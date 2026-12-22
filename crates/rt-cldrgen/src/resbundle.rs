//! ICU resource bundles in `genrb`'s text format, the subset the files of ICU's data use: `name{…}` tables, strings
//! (adjacent `"…"` pieces concatenated, escapes `\uXXXX`, `\UXXXXXXXX` and of punctuation), arrays, `:int`,
//! `:intvector` and `:alias`, quoted keys such as `"%%ALIAS"`, `//` and `/* */` comments and a leading byte order mark.
//! Any other `:type` after a key is left out.

/// A resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Res {
    /// A string.
    Str(String),
    /// A table of named resources, in file order.
    Table(Vec<(String, Res)>),
    /// Resources without a name.
    Array(Vec<Res>),
    /// An integer or a vector of them.
    Ints(Vec<i32>),
    /// The path of the resource that this one is.
    Alias(String),
}

impl Res {
    /// The resource under `key` of a table.
    pub fn get(&self, key: &str) -> Option<&Res> {
        match self {
            Res::Table(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, r)| r),
            _ => None,
        }
    }

    /// The string, if this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Res::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// Text that is not a resource bundle, with the offset of the character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResError(pub String);

/// The name and table of a bundle.
pub fn parse(text: &str) -> Result<(String, Res), ResError> {
    let mut p = Reader { c: text.trim_start_matches('\u{FEFF}').chars().collect(), pos: 0 };
    p.skip();
    let (name, _) = p.key()?;
    let res = p.value()?;
    p.skip();
    if p.pos != p.c.len() {
        return Err(p.err("text after the bundle"));
    }
    Ok((name, res))
}

struct Reader {
    c: Vec<char>,
    pos: usize,
}

impl Reader {
    fn err(&self, what: &str) -> ResError {
        ResError(format!("at {}: {what}", self.pos))
    }

    fn at(&self, s: &str) -> bool {
        let n = s.chars().count();
        self.c.get(self.pos..self.pos + n).is_some_and(|w| w.iter().copied().eq(s.chars()))
    }

    /// Skips spaces and comments.
    fn skip(&mut self) {
        loop {
            while self.c.get(self.pos).is_some_and(|c| c.is_whitespace()) {
                self.pos += 1;
            }
            if self.at("//") {
                while self.c.get(self.pos).is_some_and(|c| *c != '\n') {
                    self.pos += 1;
                }
            } else if self.at("/*") {
                let end = (self.pos + 2..self.c.len().saturating_sub(1))
                    .find(|&i| self.c[i] == '*' && self.c[i + 1] == '/');
                self.pos = end.map_or(self.c.len(), |i| i + 2);
            } else {
                return;
            }
        }
    }

    /// A key, quoted or up to `{` or a space, and the type after it.
    fn key(&mut self) -> Result<(String, String), ResError> {
        let key = if self.at("\"") {
            self.string()?
        } else {
            let start = self.pos;
            while self
                .c
                .get(self.pos)
                .is_some_and(|c| !c.is_whitespace() && !matches!(c, '{' | '}' | ':' | '"'))
            {
                self.pos += 1;
            }
            self.c[start..self.pos].iter().collect()
        };
        if key.is_empty() {
            return Err(self.err("a missing key"));
        }
        let ty = self.ty();
        self.skip();
        Ok((key, ty))
    }

    /// A `:type`, without the colon; empty if there is none.
    fn ty(&mut self) -> String {
        let start = self.pos;
        if self.at(":") {
            while self.c.get(self.pos).is_some_and(|c| *c != '{') {
                self.pos += 1;
            }
        }
        self.c[start..self.pos].iter().skip(1).collect()
    }

    /// The value of a key of the type `ty`.
    fn typed(&mut self, ty: &str) -> Result<Res, ResError> {
        match ty {
            "int" | "intvector" => self.ints(),
            "alias" => match self.value()? {
                Res::Str(path) => Ok(Res::Alias(path)),
                _ => Err(self.err("an alias that is not a string")),
            },
            _ => self.value(),
        }
    }

    /// `{` then integers with commas, then `}`.
    fn ints(&mut self) -> Result<Res, ResError> {
        let start = self.pos + 1;
        while self.c.get(self.pos).is_some_and(|c| *c != '}') {
            self.pos += 1;
        }
        let text: String = self.c.get(start..self.pos).unwrap_or_default().iter().collect();
        self.close()?;
        let numbers = text.split(',').map(str::trim).filter(|n| !n.is_empty());
        let numbers: Result<Vec<i32>, _> = numbers.map(str::parse).collect();
        numbers.map(Res::Ints).map_err(|_| self.err("a number expected"))
    }

    /// `{` then a string, entries or elements, then `}`. A quoted text followed by `{` is a key, and one followed by
    /// a comma an element.
    fn value(&mut self) -> Result<Res, ResError> {
        if !self.at("{") {
            return Err(self.err("a '{' expected"));
        }
        self.pos += 1;
        self.skip();
        let mut entries = Vec::new();
        if self.at("{") {
            return self.elements(Vec::new());
        }
        if self.at("\"") {
            let start = self.pos;
            let s = self.strings()?;
            if self.at("}") {
                self.pos += 1;
                return Ok(Res::Str(s));
            }
            if self.at(",") {
                self.pos += 1;
                return self.elements(vec![Res::Str(s)]);
            }
            self.pos = start;
        }
        while !self.at("}") {
            if self.pos == self.c.len() {
                return Err(self.err("a table without its '}'"));
            }
            let (key, ty) = self.key()?;
            entries.push((key, self.typed(&ty)?));
            self.skip();
        }
        self.close()?;
        Ok(Res::Table(entries))
    }

    /// The elements of an array after `out`, and its `}`.
    fn elements(&mut self, mut out: Vec<Res>) -> Result<Res, ResError> {
        loop {
            self.skip();
            if self.at("}") {
                self.pos += 1;
                return Ok(Res::Array(out));
            }
            out.push(if self.at("\"") {
                Res::Str(self.strings()?)
            } else {
                let ty = self.ty();
                self.typed(&ty)?
            });
            self.skip();
            if self.at(",") {
                self.pos += 1;
            }
        }
    }

    /// The pieces of a string, joined.
    fn strings(&mut self) -> Result<String, ResError> {
        let mut out = String::new();
        while self.at("\"") {
            out.push_str(&self.string()?);
            self.skip();
        }
        Ok(out)
    }

    fn close(&mut self) -> Result<(), ResError> {
        if !self.at("}") {
            return Err(self.err("a '}' expected"));
        }
        self.pos += 1;
        Ok(())
    }

    /// A quoted string piece, unescaped.
    fn string(&mut self) -> Result<String, ResError> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            match self.c.get(self.pos).copied() {
                None => return Err(self.err("a string without its end")),
                Some('"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some('\\') => {
                    let digits = match self.c.get(self.pos + 1) {
                        Some('u') => 4,
                        Some('U') => 8,
                        Some(&c) if c.is_ascii_punctuation() || !c.is_ascii() => {
                            out.push(c);
                            self.pos += 2;
                            continue;
                        }
                        _ => return Err(self.err("an escape genrb data does not use")),
                    };
                    let hex: String = self
                        .c
                        .get(self.pos + 2..self.pos + 2 + digits)
                        .ok_or_else(|| self.err("a short escape"))?
                        .iter()
                        .collect();
                    let c = u32::from_str_radix(&hex, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .ok_or_else(|| self.err("an escape that is not a character"))?;
                    out.push(c);
                    self.pos += 2 + digits;
                }
                Some(c) => {
                    out.push(c);
                    self.pos += 1;
                }
            }
        }
    }
}
