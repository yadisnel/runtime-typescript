//! The code of a text of MDX: its tags, its expressions between braces, and its imports and exports.

use rtc_swc::ast::{Expr, Module, ModuleItem, PropOrSpread, Stmt};
use rtc_syntax::parse::{FileKind, parse_whole};

/// What a tag does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsxTag {
    /// It opens an element.
    Open,
    /// It closes one.
    Close,
    /// It is a whole element.
    Alone,
}

/// A piece of code at the start of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// An expression with its braces.
    Expression,
    /// A tag, with its name.
    Tag(String, JsxTag),
}

/// Why a text does not start with a whole piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// It may be whole with more text, which has to have this.
    Open(&'static str),
    /// It has a mistake.
    Wrong(String),
}

type Scan<T> = Result<T, Stop>;

/// What a line, or some lines, that start with a piece are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    /// Pieces alone.
    Whole,
    /// The start of a piece.
    Open,
    /// The text of a paragraph.
    Text,
}

/// Whether `text` starts a piece: a sign `<` before a space is text.
pub(crate) fn is_piece(text: &str) -> bool {
    text.starts_with('{')
        || text.strip_prefix('<').is_some_and(|rest| !rest.is_empty() && !rest.starts_with(char::is_whitespace))
}

/// The piece that `text` starts with, and its bytes.
pub(crate) fn piece(text: &str) -> Scan<(Piece, usize)> {
    if text.starts_with('{') {
        return Ok((Piece::Expression, braces(text, is_expression)?));
    }
    let mut reader = Reader { text, at: 1 };
    let (name, tag) = reader.tag()?;
    let code = &text[..reader.at];
    if !is_tag(code, &name, tag) {
        let said = "a name has letters, digits, `$`, `_` and `-`, and a sign `<` that is text is `\\<`";
        return Err(Stop::Wrong(format!("`{code}` is no tag: {said}")));
    }
    Ok((Piece::Tag(name, tag), reader.at))
}

/// What the lines `text` are, the last one without its end.
pub(crate) fn flow(text: &str) -> Flow {
    let mut rest = text;
    loop {
        rest = match piece(rest) {
            Ok((_, length)) => rest[length..].trim_start_matches([' ', '\t']),
            Err(Stop::Open(_)) => return Flow::Open,
            Err(Stop::Wrong(_)) => return Flow::Text,
        };
        if rest.is_empty() {
            return Flow::Whole;
        }
        if !(rest.starts_with('<') && is_piece(rest)) {
            return Flow::Text;
        }
    }
}

/// The code of a module, when it has nothing but imports and exports.
pub(crate) fn module(text: &str) -> Option<Module> {
    let module = parse_whole(text, FileKind::Tsx)?;
    module.body.iter().all(|item| matches!(item, ModuleItem::ModuleDecl(_))).then_some(module)
}

/// Whether the parser of the code that comes out reads `code` as a tag: it knows what signs a name has.
fn is_tag(code: &str, name: &str, tag: JsxTag) -> bool {
    let element = match tag {
        JsxTag::Open => format!("({code}</{name}>);"),
        JsxTag::Close => format!("(<{name}>{code});"),
        JsxTag::Alone => format!("({code});"),
    };
    parse_whole(&element, FileKind::Tsx).is_some()
}

/// Whether `text` is an expression, or only comments.
fn is_expression(text: &str) -> bool {
    // A comment until the end of the line takes the brace, as it does in the code that comes out.
    let is_one = |text: &str| {
        let module = parse_whole(&format!("({text});"), FileKind::Tsx);
        module.is_some_and(|module| matches!(&module.body[..], [ModuleItem::Stmt(Stmt::Expr(_))]))
    };
    let is_empty = || parse_whole(text, FileKind::Tsx).is_some_and(|module| module.body.is_empty());
    is_one(text) || (is_empty() && is_one(&format!("{text}0")))
}

/// Whether `text` is the `...value` of an element, or only comments.
fn is_spread(text: &str) -> bool {
    let Some(module) = parse_whole(&format!("({{{text}}});"), FileKind::Tsx) else { return false };
    let [ModuleItem::Stmt(Stmt::Expr(whole))] = &module.body[..] else { return false };
    let Expr::Paren(paren) = &*whole.expr else { return false };
    matches!(&*paren.expr, Expr::Object(object) if matches!(object.props[..], [] | [PropOrSpread::Spread(_)]))
}

/// The bytes of the code between braces that `text` starts with: until the first brace that makes it whole.
fn braces(text: &str, is_whole: fn(&str) -> bool) -> Scan<usize> {
    let ends = text.match_indices('}').map(|(at, _)| at);
    ends.into_iter().find(|end| is_whole(&text[1..*end])).map(|end| end + 1).ok_or(Stop::Open("}"))
}

const fn starts_name(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | '$' | '_') || !c.is_ascii()
}

struct Reader<'t> {
    text: &'t str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn skip_spaces(&mut self) {
        self.at += self.rest().len() - self.rest().trim_start().len();
    }

    /// Goes over `sign`, if it is next.
    fn take(&mut self, sign: char) -> bool {
        let is_next = self.rest().starts_with(sign);
        self.at += if is_next { sign.len_utf8() } else { 0 };
        is_next
    }

    /// What stops a reader that finds something else than `wanted`.
    fn stop(&self, wanted: &str) -> Stop {
        self.rest().chars().next().map_or(Stop::Open(">"), |c| Stop::Wrong(format!("found `{c}` instead of {wanted}")))
    }

    fn name(&mut self) -> Scan<String> {
        let rest = self.rest();
        if !rest.starts_with(starts_name) {
            return Err(self.stop(match rest.as_bytes().first() {
                Some(b'!') => "the name of a tag; a comment is `{/* text */}`",
                Some(b'/') => "a name; a link is `[text](address)`",
                _ => "a name; a sign `<` that is text is `\\<`",
            }));
        }
        let is_of_name = |c: char| starts_name(c) || c.is_ascii_digit() || c == '-';
        let length = rest.find(|c| !is_of_name(c)).unwrap_or(rest.len());
        let name = rest[..length].to_owned();
        self.at += length;
        Ok(name)
    }

    /// The name of a tag, and what it does.
    fn tag(&mut self) -> Scan<(String, JsxTag)> {
        self.skip_spaces();
        let closes = self.take('/');
        self.skip_spaces();
        let name = if self.rest().starts_with('>') { String::new() } else { self.tag_name()? };
        loop {
            self.skip_spaces();
            if self.take('>') {
                return Ok((name, if closes { JsxTag::Close } else { JsxTag::Open }));
            }
            if closes {
                return Err(self.stop("the `>` of a closing tag"));
            }
            if self.take('/') {
                self.skip_spaces();
                let is_end = self.take('>');
                return if is_end { Ok((name, JsxTag::Alone)) } else { Err(self.stop("`>`")) };
            }
            self.attribute()?;
        }
    }

    /// A name, those of the members of a value, or one of a space of names.
    fn tag_name(&mut self) -> Scan<String> {
        let mut name = self.name()?;
        while let Some(sign) = ['.', ':'].into_iter().find(|sign| self.rest().starts_with(*sign)) {
            self.at += 1;
            name.push(sign);
            name.push_str(&self.name()?);
        }
        Ok(name)
    }

    fn attribute(&mut self) -> Scan<()> {
        if self.rest().starts_with('{') {
            self.at += braces(self.rest(), is_spread)?;
            return Ok(());
        }
        self.name()?;
        if self.take(':') {
            self.name()?;
        }
        self.skip_spaces();
        if !self.take('=') {
            return Ok(());
        }
        self.skip_spaces();
        let rest = self.rest();
        self.at += match rest.chars().next() {
            Some('{') => braces(rest, is_expression)?,
            Some(quote @ ('"' | '\'')) => rest[1..].find(quote).ok_or(Stop::Open("the end of the text"))? + 2,
            _ => return Err(self.stop("the value of an attribute, between quotes or braces")),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Flow, JsxTag, Piece, Stop, flow, module, piece};

    #[test]
    fn a_tag_has_its_attributes() {
        let text = "<a.b-c d:e='x>' {...f} g={<h>}</h>} i\n/> rest";
        // The text of the element `h` may not have a brace.
        assert_eq!(piece(text), Err(Stop::Open("}")));
        let text = "<a.b-c d:e='x>' {...f} g={<h>{\"}\"}</h>} i\n/> rest";
        assert_eq!(piece(text), Ok((Piece::Tag("a.b-c".to_owned(), JsxTag::Alone), text.len() - " rest".len())));
        assert_eq!(piece("</ a >"), Ok((Piece::Tag("a".to_owned(), JsxTag::Close), 6)));
        assert_eq!(piece("<>"), Ok((Piece::Tag(String::new(), JsxTag::Open), 2)));
    }

    #[test]
    fn an_expression_ends_at_the_brace_that_makes_it_whole() {
        for text in ["{{ a: 1 }.a}", "{'}'}", "{`${a}}`}", "{/* } */ b}", "{/* c */}", "{}", "{a // }\n}"] {
            assert_eq!(piece(&format!("{text} }}")), Ok((Piece::Expression, text.len())), "{text}");
        }
        assert_eq!(piece("{a); (b}"), Err(Stop::Open("}")));
        assert_eq!(piece("<a b={c"), Err(Stop::Open("}")));
    }

    #[test]
    fn a_mistake_says_what_is_right() {
        for (text, said) in
            [("<!-- a -->", "{/* text */}"), ("<https://a.b>", "[text](address)"), ("<a b=c>", "quotes")]
        {
            let Err(Stop::Wrong(message)) = piece(text) else { unreachable!("{text} is wrong") };
            assert!(message.contains(said), "{message}");
        }
        // Signs that are of no name, a space that is none in the code, and the member of a name with a space of names.
        for text in ["<a \u{fffd}/>", "<a\u{85}b>", "</\u{2014}>", "<a:b.c/>"] {
            let Err(Stop::Wrong(message)) = piece(text) else { unreachable!("{text} is wrong") };
            assert!(message.contains(text) && message.contains("`\\<`"), "{message}");
        }
        assert!(piece("<ñ.é ü='—'>").is_ok());
    }

    #[test]
    fn a_line_of_pieces_alone_is_no_paragraph() {
        assert_eq!(flow("<a/> <b>"), Flow::Whole);
        assert_eq!(flow("{1} <b>\t"), Flow::Whole);
        assert_eq!(flow("{1}{2}"), Flow::Text);
        assert_eq!(flow("<b>c</b>"), Flow::Text);
        assert_eq!(flow("<b\nc"), Flow::Open);
    }

    #[test]
    fn a_module_has_nothing_but_imports_and_exports() {
        assert!(module("import a from \"a\";\nexport const b = <a />;").is_some());
        assert!(module("export const a = 1;\na();").is_none() && module("import is good").is_none());
    }
}
