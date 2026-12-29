//! The tags of HTML that a text may have.

/// The elements that start a block wherever they are.
const BLOCKS: [&str; 62] = [
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];
/// The elements whose text is not HTML.
const VERBATIM: [&str; 4] = ["script", "pre", "style", "textarea"];

/// A block of HTML, by what ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HtmlBlock {
    /// The end of any of the elements whose text is not HTML.
    Verbatim,
    /// A text.
    Until(&'static str),
    /// An empty line, after an element of [`BLOCKS`].
    Element,
    /// An empty line, after a tag that is alone in its line.
    Any,
}

impl HtmlBlock {
    /// The block that starts at a line.
    pub fn of(line: &str) -> Option<Self> {
        let rest = line.strip_prefix('<')?;
        let until = [("!--", "-->"), ("?", "?>"), ("![CDATA[", "]]>")];
        if let Some((_, end)) = until.into_iter().find(|(start, _)| rest.starts_with(start)) {
            return Some(Self::Until(end));
        }
        if rest.strip_prefix('!').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic())) {
            return Some(Self::Until(">"));
        }
        let is_closing = rest.starts_with('/');
        let name = rest.strip_prefix('/').unwrap_or(rest);
        let length = name.bytes().take_while(u8::is_ascii_alphanumeric).count();
        let (name, after) = name.split_at(length);
        let is_one_of = |names: &[&str]| names.iter().any(|one| one.eq_ignore_ascii_case(name));
        let is_apart = after.is_empty() || after.starts_with([' ', '\t', '>']);
        if is_apart && !is_closing && is_one_of(&VERBATIM) {
            return Some(Self::Verbatim);
        }
        if (is_apart || after.starts_with("/>")) && is_one_of(&BLOCKS) {
            return Some(Self::Element);
        }
        let tag = open_tag(line).or_else(|| closing_tag(line))?;
        line[tag..].trim_matches([' ', '\t']).is_empty().then_some(Self::Any)
    }

    pub const fn ends_with_blank(self) -> bool {
        matches!(self, Self::Element | Self::Any)
    }

    /// Whether a line is its last one.
    pub fn is_end(self, line: &str) -> bool {
        match self {
            Self::Until(end) => line.contains(end),
            Self::Verbatim => {
                let line = line.to_ascii_lowercase();
                VERBATIM.iter().any(|name| line.contains(&format!("</{name}>")))
            }
            Self::Element | Self::Any => false,
        }
    }
}

/// The bytes of the spaces that `text` starts with.
fn blank(text: &str) -> usize {
    text.bytes().take_while(|byte| matches!(byte, b' ' | b'\t' | b'\n')).count()
}

fn name(text: &str) -> Option<usize> {
    let is_name = text.starts_with(|c: char| c.is_ascii_alphabetic());
    is_name.then(|| text.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-').count())
}

/// The bytes of the attribute that `text` starts with, with the spaces before.
fn attribute(text: &str) -> Option<usize> {
    let start = blank(text);
    let first = text[start..].bytes().next().filter(|byte| byte.is_ascii_alphabetic() || b"_:".contains(byte));
    if start == 0 || first.is_none() {
        return None;
    }
    let is_of_name = |byte: &u8| byte.is_ascii_alphanumeric() || b"_:.-".contains(byte);
    let end = start + text[start..].bytes().take_while(is_of_name).count();
    let equals = end + blank(&text[end..]);
    if !text[equals..].starts_with('=') {
        return Some(end);
    }
    let value = equals + 1 + blank(&text[equals + 1..]);
    let rest = &text[value..];
    let length = match rest.bytes().next() {
        Some(quote @ (b'"' | b'\'')) => rest[1..].bytes().position(|byte| byte == quote)? + 2,
        _ => rest.bytes().take_while(|byte| !b" \t\n\"'=<>`".contains(byte)).count(),
    };
    (length > 0).then_some(value + length)
}

/// The bytes of the opening tag that `text` starts with.
fn open_tag(text: &str) -> Option<usize> {
    let mut at = 1 + name(text.strip_prefix('<')?)?;
    while let Some(length) = attribute(&text[at..]) {
        at += length;
    }
    at += blank(&text[at..]);
    at += usize::from(text[at..].starts_with('/'));
    text[at..].starts_with('>').then_some(at + 1)
}

fn closing_tag(text: &str) -> Option<usize> {
    let at = 2 + name(text.strip_prefix("</")?)?;
    let at = at + blank(&text[at..]);
    text[at..].starts_with('>').then_some(at + 1)
}

/// The kinds of tag that end with a text, whose end may not be in what is left of a paragraph.
#[derive(Debug, Default)]
pub(crate) struct Missing([bool; 4]);

impl Missing {
    /// The bytes of the tag that `text` starts with.
    pub fn tag(&mut self, text: &str) -> Option<usize> {
        if let Some(length) = open_tag(text).or_else(|| closing_tag(text)) {
            return Some(length);
        }
        if text.starts_with("<!-->") || text.starts_with("<!--->") {
            return text.find('>').map(|at| at + 1);
        }
        let is_declaration =
            text.strip_prefix("<!").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()));
        let ends = [("<!--", "-->"), ("<?", "?>"), ("<![CDATA[", "]]>"), ("<!", ">")];
        let is_one = |(at, (start, _)): &(usize, (&str, &str))| {
            if *at + 1 == ends.len() { is_declaration } else { text.starts_with(start) }
        };
        let (kind, (start, end)) = ends.into_iter().enumerate().find(is_one)?;
        if self.0[kind] {
            return None;
        }
        let found = text[start.len()..].find(end).map(|at| start.len() + at + end.len());
        self.0[kind] = found.is_none();
        found
    }
}
