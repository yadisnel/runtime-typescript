//! The C libraries of a project (060 `contracts/api-ffi.md`, "c library declarations"): the modules `c:<name>` that the
//! `.d.ts` files of `native/` declare, and the Rust crate that calls their functions.

use std::fmt::Write as _;
use std::ops::Range;

use crate::types::Number;

/// A module `c:<name>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Library {
    /// The name after `c:`.
    pub name: String,
    /// The libraries of `@link`, without repeating any.
    pub links: Vec<String>,
    /// Its functions.
    pub functions: Vec<Function>,
}

/// A function of a library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// Its name, in C and in the program.
    pub name: String,
    /// The names and the types of its parameters.
    pub params: Vec<(String, Type)>,
    /// What it gives.
    pub result: Type,
    /// The header of `@header`; empty without it.
    pub header: String,
    /// Whether it runs on a thread of the pool, `@blocking`.
    pub is_blocking: bool,
}

/// A type that C and a program have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    /// `void`.
    Void,
    /// A number.
    Number(Number),
    /// `boolean`, a `bool` of C.
    Boolean,
    /// `string`, a `const char *` that ends in a zero.
    Text,
    /// `string | undefined`, which is `NULL` for the second. Only a result.
    MaybeText,
    /// `Bytes`, a `const` pointer to the first byte.
    Bytes,
    /// `Uint8Array`, a pointer that the function may write through.
    BytesMut,
}

/// Why a file cannot be read, with its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// What is wrong.
    pub message: String,
    /// The bytes of the file.
    pub at: Range<usize>,
    /// Whether it is a type that C does not have here.
    pub is_type: bool,
}

/// A word, a text between quotes or a sign.
type Token<'t> = (&'t str, Range<usize>);

/// The file as tokens, and its comments.
struct Reader<'t> {
    text: &'t str,
    tokens: Vec<Token<'t>>,
    comments: Vec<Token<'t>>,
    at: usize,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The length of the token or the comment at the start of `rest`.
fn length(rest: &str, first: char) -> usize {
    if rest.starts_with("//") {
        return rest.find('\n').unwrap_or(rest.len());
    }
    if rest.starts_with("/*") {
        return rest.find("*/").map_or(rest.len(), |end| end + 2);
    }
    if first == '"' || first == '\'' {
        return rest[1..].find([first, '\n']).map_or(rest.len(), |end| end + 2);
    }
    let word = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
    if word == 0 { first.len_utf8() } else { word }
}

impl<'t> Reader<'t> {
    fn new(text: &'t str) -> Self {
        let (mut tokens, mut comments, mut at) = (Vec::new(), Vec::new(), 0);
        while let Some(first) = text[at..].chars().next() {
            let rest = &text[at..];
            let token = (&rest[..length(rest, first)], at..at + length(rest, first));
            at = token.1.end;
            if first.is_whitespace() {
                continue;
            }
            if rest.starts_with("//") || rest.starts_with("/*") { comments.push(token) } else { tokens.push(token) }
        }
        Self { text, tokens, comments, at: 0 }
    }

    fn peek(&self) -> &'t str {
        self.tokens.get(self.at).map_or("", |(word, _)| word)
    }

    fn place(&self) -> Range<usize> {
        self.tokens.get(self.at).map_or(self.text.len()..self.text.len(), |(_, at)| at.clone())
    }

    fn next(&mut self) -> &'t str {
        let word = self.peek();
        self.at += 1;
        word
    }

    fn wrong<T>(&self, message: impl Into<String>) -> Result<T, Wrong> {
        Err(Wrong { message: message.into(), at: self.place(), is_type: false })
    }

    /// Goes over the words `all`.
    fn expect(&mut self, all: &[&str]) -> Result<(), Wrong> {
        for word in all {
            if self.peek() != *word {
                return self.wrong(format!("`{word}` goes here"));
            }
            self.at += 1;
        }
        Ok(())
    }

    fn name(&mut self, of: &str) -> Result<String, Wrong> {
        let name = self.peek();
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || !name.is_ascii() || name.contains('$') {
            return self.wrong(format!("the name of {of} goes here"));
        }
        Ok(self.next().to_owned())
    }

    fn library(&mut self) -> Result<Library, Wrong> {
        self.expect(&["declare", "module"])?;
        let name = self.peek().trim_matches(['"', '\'']).strip_prefix("c:").unwrap_or_default();
        let is_right = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if name.is_empty() || !name.chars().all(is_right) {
            return self.wrong("a C library is a module `\"c:<name>\"`, with lower case letters, digits and `-`");
        }
        let mut library = Library { name: name.to_owned(), ..Library::default() };
        self.at += 1;
        self.expect(&["{"])?;
        while self.peek() != "}" {
            let function = self.function(&mut library.links)?;
            library.functions.push(function);
        }
        self.at += 1;
        Ok(library)
    }

    fn function(&mut self, links: &mut Vec<String>) -> Result<Function, Wrong> {
        let before = self.at.checked_sub(1).map_or(0, |last| self.tokens[last].1.end);
        if self.peek() == "export" {
            self.at += 1;
        }
        self.expect(&["function"])?;
        let name = self.name("a function")?;
        self.expect(&["("])?;
        let mut params = Vec::new();
        while self.peek() != ")" {
            let name = self.name("a parameter")?;
            self.expect(&[":"])?;
            let place = self.place();
            let ty = self.ty()?;
            if matches!(ty, Type::Void | Type::MaybeText) {
                return Err(Wrong { message: "a parameter has a value".to_owned(), at: place, is_type: true });
            }
            params.push((name, ty));
            if self.peek() == "," {
                self.at += 1;
            } else if self.peek() != ")" {
                return self.wrong("`,` or `)` goes here");
            }
        }
        self.expect(&[")", ":"])?;
        let place = self.place();
        let result = self.ty()?;
        if matches!(result, Type::Bytes | Type::BytesMut) {
            let message = "C does not say how long the bytes that a function gives are; pass it a `Uint8Array` to fill";
            return Err(Wrong { message: message.to_owned(), at: place, is_type: true });
        }
        self.expect(&[";"])?;
        let mut one = Function { name, params, result, header: String::new(), is_blocking: false };
        self.notes(before, &mut one, links);
        Ok(one)
    }

    /// What the comments since `before` say of a function, those after it in its line too.
    fn notes(&self, before: usize, one: &mut Function, links: &mut Vec<String>) {
        let end = self.tokens[self.at - 1].1.end;
        let end = self.text[end..].find('\n').map_or(self.text.len(), |line| end + line);
        // Those of the line of the function before are of that one.
        let start = self.text[before..].find('\n').map_or(before, |line| before + line);
        let start = if start > end || self.text[..before].ends_with('{') { before } else { start };
        let own = self.comments.iter().filter(|(_, at)| at.start >= start && at.end <= end);
        for (comment, _) in own {
            let mut words = comment.split(|c: char| c.is_whitespace() || c == '*').filter(|word| !word.is_empty());
            while let Some(word) = words.next() {
                match word {
                    "@blocking" => one.is_blocking = true,
                    "@header" => words.next().unwrap_or_default().clone_into(&mut one.header),
                    "@link" => {
                        let link = words.next().unwrap_or_default().to_owned();
                        if !link.is_empty() && !links.contains(&link) {
                            links.push(link);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn ty(&mut self) -> Result<Type, Wrong> {
        let place = self.place();
        let word = self.next();
        let ty = match word {
            "void" => Type::Void,
            "boolean" => Type::Boolean,
            "string" if self.peek() == "|" => {
                self.expect(&["|", "undefined"])?;
                Type::MaybeText
            }
            "string" => Type::Text,
            "Bytes" => Type::Bytes,
            "Uint8Array" => Type::BytesMut,
            word => {
                let message = format!(
                    "`{word}` is no type of a C function; use a number, `boolean`, `string`, `Bytes`, `Uint8Array` or \
                     `void`"
                );
                let number = Number::named(word).ok_or(Wrong { message, at: place, is_type: true })?;
                Type::Number(number)
            }
        };
        Ok(ty)
    }
}

/// The libraries that a `.d.ts` file declares.
///
/// # Errors
///
/// The first thing that is wrong.
pub fn read(text: &str) -> Result<Vec<Library>, Wrong> {
    let mut reader = Reader::new(text);
    let mut all = Vec::new();
    while reader.at < reader.tokens.len() {
        all.push(reader.library()?);
    }
    Ok(all)
}

impl Type {
    /// The type of a parameter or of a result of C.
    fn of_c(self) -> &'static str {
        match self {
            Self::Void => "()",
            Self::Number(number) => number.name(),
            Self::Boolean => "bool",
            Self::Text | Self::MaybeText => "*const std::ffi::c_char",
            Self::Bytes => "*const u8",
            Self::BytesMut => "*mut u8",
        }
    }

    /// The type of the parameter of the function that the program calls.
    fn taken(self) -> &'static str {
        match self {
            Self::Text | Self::MaybeText => "&str",
            Self::Bytes => "&[u8]",
            Self::BytesMut => "&mut [u8]",
            other => other.of_c(),
        }
    }

    /// How the argument of C is made of the parameter `name`.
    fn passed(self, name: &str) -> String {
        match self {
            Self::Text | Self::MaybeText | Self::Bytes => format!("{name}.as_ptr()"),
            Self::BytesMut => format!("{name}.as_mut_ptr()"),
            _ => name.to_owned(),
        }
    }
}

/// The source of the crate that calls the functions of a library.
#[must_use]
pub fn source(library: &Library) -> String {
    let mut out = format!("//! `rt check` writes this file from the declaration of `c:{}`.\n\n", library.name);
    out.push_str("mod c {\n");
    // Writing to a string cannot fail.
    for link in &library.links {
        let _ = writeln!(out, "    #[link(name = \"{link}\")]\n    unsafe extern \"C\" {{}}\n");
    }
    out.push_str("    unsafe extern \"C\" {\n");
    for one in &library.functions {
        let params: Vec<String> = one.params.iter().map(|(name, ty)| format!("{}: {}", raw(name), ty.of_c())).collect();
        let result = one.result.of_c();
        let _ = writeln!(out, "        pub fn {}({}) -> {result};", raw(&one.name), params.join(", "));
    }
    out.push_str("    }\n}\n");
    library.functions.iter().for_each(|one| out.push_str(&caller(one)));
    out
}

/// A name that may be a word of Rust.
fn raw(name: &str) -> String {
    if matches!(name, "self" | "Self" | "super" | "crate" | "_") { format!("{name}_") } else { format!("r#{name}") }
}

/// The function that a program calls.
fn caller(one: &Function) -> String {
    let params: Vec<String> = one.params.iter().map(|(name, ty)| format!("{}: {}", raw(name), ty.taken())).collect();
    let texts: Vec<&String> = one.params.iter().filter(|(_, ty)| *ty == Type::Text).map(|(name, _)| name).collect();
    let args: Vec<String> = one.params.iter().map(|(name, ty)| ty.passed(&raw(name))).collect();
    // A text with a zero inside, or `NULL` in place of a text, is an error of the program.
    let fails = !texts.is_empty() || one.result == Type::Text;
    let value = match one.result {
        Type::Text => "String",
        Type::MaybeText => "Option<String>",
        other => other.of_c(),
    };
    let result = if fails { format!("Result<{value}, Box<dyn std::error::Error>>") } else { value.to_owned() };
    let blocking = if one.is_blocking { "(blocking)" } else { "" };
    let mut out = String::new();
    if !one.header.is_empty() {
        let _ = write!(out, "\n/// `{}` of `<{}>`.", one.name, one.header);
    }
    let _ = writeln!(out, "\n#[rt::export{blocking}]\npub fn {}({}) -> {result} {{", raw(&one.name), params.join(", "));
    for text in texts {
        let _ = writeln!(out, "    let {0} = std::ffi::CString::new({0})?;", raw(text));
    }
    let _ = writeln!(
        out,
        "    // SAFETY: the declaration of the project says the types, and the arguments last as long as the call.\n    \
         let given = unsafe {{ c::{}({}) }};",
        raw(&one.name),
        args.join(", ")
    );
    let copy = "unsafe { std::ffi::CStr::from_ptr(given) }.to_string_lossy().into_owned()";
    let safety = "    // SAFETY: a text of C that is not `NULL` ends in a zero.\n";
    let value = match one.result {
        Type::Text => {
            out.push_str("    if given.is_null() {\n        return Err(\"the function gave `NULL`\".into());\n    }\n");
            out.push_str(safety);
            copy.to_owned()
        }
        Type::MaybeText => {
            out.push_str(safety);
            format!("(!given.is_null()).then(|| {copy})")
        }
        _ => "given".to_owned(),
    };
    let _ = writeln!(out, "    {}\n}}", if fails { format!("Ok({value})") } else { value });
    out
}
