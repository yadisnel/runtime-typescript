//! The element that the HTML of `rt:ui` is. The renderer closes every tag, puts every value between double quotes and
//! escapes four characters, so this reads that and no other HTML.

use crate::error::Error;
use crate::{Element, Kind, Node};

/// The elements without an end tag, besides `img`: none of them is a box, a text or a picture.
const VOID: [&str; 12] =
    ["area", "base", "br", "col", "embed", "hr", "input", "link", "meta", "source", "track", "wbr"];
/// The elements whose content is no text of the page, or is drawn by a program of its own.
const FOREIGN: [&str; 11] =
    ["canvas", "iframe", "math", "object", "script", "select", "style", "svg", "template", "textarea", "video"];
/// The attributes of a picture that are the properties with the same name.
const SIDES: [&str; 2] = ["width", "height"];

/// Gives the file of a picture by the value of its `src`.
pub type Pictures<'p> = &'p dyn Fn(&str) -> Option<Vec<u8>>;

/// The element of `html`, whose pictures `pictures` gives.
///
/// # Errors
///
/// When it is not one element, an element is none of the contract or a picture is not there.
pub fn element(html: &str, pictures: Pictures<'_>) -> Result<Element, Error> {
    let mut reader = Reader { left: html, pictures };
    let mut nodes = reader.nodes(None)?;
    nodes.retain(|node| !matches!(node, Node::Text(text) if text.trim().is_empty()));
    match (nodes.pop(), nodes.is_empty()) {
        (Some(Node::Element(root)), true) => Ok(root),
        _ => Err(Error::Root),
    }
}

struct Reader<'h, 'p> {
    left: &'h str,
    pictures: Pictures<'p>,
}

impl<'h> Reader<'h, '_> {
    /// What goes until the end tag of `parent`, or until the end of the text.
    fn nodes(&mut self, parent: Option<&str>) -> Result<Vec<Node>, Error> {
        let mut nodes = Vec::new();
        loop {
            let (text, rest) = self.left.split_at(self.left.find('<').unwrap_or(self.left.len()));
            if !text.is_empty() {
                nodes.push(Node::Text(unescaped(text)));
            }
            self.left = rest;
            if rest.is_empty() {
                return if parent.is_none() { Ok(nodes) } else { Err(Error::Root) };
            }
            if rest.starts_with("<!--") {
                self.until("-->")?;
            } else if rest.starts_with("<!") {
                self.until(">")?;
            } else if let Some(end) = rest.strip_prefix("</") {
                self.left = end;
                let name = self.until(">")?;
                return if parent == Some(name) { Ok(nodes) } else { Err(Error::Root) };
            } else {
                self.left = &rest[1..];
                nodes.push(Node::Element(self.element()?));
            }
        }
    }

    /// The element whose tag starts here, after its `<`.
    fn element(&mut self) -> Result<Element, Error> {
        let end = self.left.find([' ', '>']).ok_or(Error::Root)?;
        let (name, rest) = self.left.split_at(end);
        self.left = rest;
        let attributes = self.attributes()?;
        if VOID.contains(&name) || FOREIGN.contains(&name) {
            return Err(Error::Tag(name.to_owned()));
        }
        let of = |wanted: &str| attributes.iter().find(|(name, _)| *name == wanted).map(|(_, value)| value.as_str());
        let own = declarations(of("style").unwrap_or_default());
        if name != "img" {
            let kind = if name == "span" { Kind::Span } else { Kind::Box };
            return Ok(Element { kind, style: own, children: self.nodes(Some(name))? });
        }
        let source = of("src").unwrap_or_default();
        let file = (self.pictures)(source).ok_or_else(|| Error::Source(shortened(source)))?;
        let sides = SIDES.iter().filter_map(|side| Some(((*side).to_owned(), length(of(side)?))));
        Ok(Element { kind: Kind::Image(file), style: sides.chain(own).collect(), children: Vec::new() })
    }

    /// The names and the values until the end of the tag. One without a value has an empty text.
    fn attributes(&mut self) -> Result<Vec<(&'h str, String)>, Error> {
        let mut attributes = Vec::new();
        loop {
            self.left = self.left.trim_start();
            if let Some(rest) = self.left.strip_prefix('>') {
                self.left = rest;
                return Ok(attributes);
            }
            let end = self.left.find(['=', ' ', '>']).ok_or(Error::Root)?;
            let (name, rest) = self.left.split_at(end);
            self.left = rest;
            let mut value = String::new();
            if let Some(quoted) = rest.strip_prefix("=\"") {
                self.left = quoted;
                value = unescaped(self.until("\"")?);
            } else if name.is_empty() || rest.starts_with('=') {
                return Err(Error::Root);
            }
            attributes.push((name, value));
        }
    }

    /// The text before `end`, after which it goes on.
    fn until(&mut self, end: &str) -> Result<&'h str, Error> {
        let (text, rest) = self.left.split_once(end).ok_or(Error::Root)?;
        self.left = rest;
        Ok(text)
    }
}

/// The value of a side of a picture: a number without a unit is in pixels.
fn length(value: &str) -> String {
    if value.parse::<f32>().is_ok() { format!("{value}px") } else { value.to_owned() }
}

/// The start of an address that an error names, which may have a whole file in it.
fn shortened(source: &str) -> String {
    const MOST: usize = 80;
    source.char_indices().nth(MOST).map_or_else(|| source.to_owned(), |(end, _)| format!("{}…", &source[..end]))
}

/// The properties of a `style` with their values.
fn declarations(style: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for declaration in parts(style) {
        if let Some((name, value)) = declaration.split_once(':') {
            out.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    out
}

/// The parts between the semicolons that are in no string and in no brackets.
fn parts(style: &str) -> Vec<&str> {
    let (mut parts, mut start, mut depth, mut quote) = (Vec::new(), 0, 0_usize, None);
    for (at, c) in style.char_indices() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ';') if depth == 0 => {
                parts.push(&style[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&style[start..]);
    parts
}

/// The text that the renderer escaped. `&amp;` goes last, for what it gives is no escape.
fn unescaped(text: &str) -> String {
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
    text.replace("&#13;", "\r").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(html: &str) -> Result<Element, Error> {
        element(html, &|source| (source == "/_a/logo.png").then(|| vec![1]))
    }

    #[test]
    fn a_page_of_boxes_spans_and_pictures_is_read() {
        let html = "<div style=\"color:red;font-family:&quot;A;B&quot;, serif;\" class=\"a\">1 &lt;&#13; 2 &amp;amp; \
                    <span>b</span><!--x--><img src=\"/_a/logo.png\" alt width=\"40\" style=\"height:2em\"></div>";
        let picture = Element::new(Kind::Image(vec![1]), &[("width", "40px"), ("height", "2em")], Vec::new());
        let span = Element::new(Kind::Span, &[], vec![Node::Text("b".to_owned())]);
        let children = vec![Node::Text("1 <\r 2 &amp; ".to_owned()), Node::Element(span), Node::Element(picture)];
        let style = [("color", "red"), ("font-family", "\"A;B\", serif")];
        assert_eq!(read(html), Ok(Element::new(Kind::Box, &style, children)));
    }

    #[test]
    fn there_is_one_element_around_everything() {
        for html in ["", "text", "<p></p><p></p>", "<p>", "<p></b>", "<p a='b'></p>", "<p a", "<p>\n<!-- </p>"] {
            assert_eq!(read(html), Err(Error::Root), "{html}");
        }
        assert_eq!(read("\n<h1></h1>\n"), Ok(Element::new(Kind::Box, &[], Vec::new())));
    }

    #[test]
    fn what_an_image_does_not_draw_is_told() {
        assert_eq!(read("<div><br></div>"), Err(Error::Tag("br".to_owned())));
        assert_eq!(read("<svg></svg>"), Err(Error::Tag("svg".to_owned())));
        assert_eq!(read("<img src=\"/other.png\">"), Err(Error::Source("/other.png".to_owned())));
        let long = format!("<img src=\"{}\">", "é".repeat(200));
        assert_eq!(read(&long), Err(Error::Source("é".repeat(80) + "…")));
    }
}
