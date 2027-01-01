//! What starts a block at a line.

use crate::Tags;
use crate::blocks::{Blocks, Kind, Mark};
use crate::cursor::Cursor;
use crate::scan::{self, Flow};
use crate::tags::HtmlBlock;

/// The fewest signs of a fence and of a rule.
const MIN_SIGNS: usize = 3;
const MAX_LEVEL: usize = 6;
/// The most digits of the number of an item.
const MAX_DIGITS: usize = 9;
/// The text of an item is at most these columns after its mark; with more, it starts with code.
const MAX_GAP: usize = 4;

/// What a line starts.
pub(crate) enum Started {
    Nothing,
    /// A block that may have another one in the same line.
    Container,
    /// A block whose text is what is left of the line.
    Leaf,
}

impl Blocks {
    /// Starts the block that is at the cursor, if there is one.
    pub(crate) fn start(&mut self, cursor: &mut Cursor<'_>) -> Started {
        if cursor.is_code() {
            return self.start_indented(cursor);
        }
        let starts = [Self::start_quote, Self::start_note, Self::start_heading, Self::start_fence, Self::start_html];
        let more = [Self::start_underline, Self::start_rule, Self::start_item, Self::start_table];
        for start in starts.into_iter().chain(more) {
            let started = start(self, cursor);
            if !matches!(started, Started::Nothing) {
                return started;
            }
        }
        Started::Nothing
    }

    /// Whether the line may go on with a paragraph that is open.
    fn is_in_paragraph(&mut self, cursor: &Cursor<'_>) -> bool {
        self.container().kind == Kind::Paragraph || (!cursor.is_blank() && self.tip().kind == Kind::Paragraph)
    }

    fn start_indented(&mut self, cursor: &mut Cursor<'_>) -> Started {
        if cursor.is_blank() || self.tip().kind == Kind::Paragraph {
            return Started::Nothing;
        }
        cursor.take(crate::cursor::CODE_INDENT);
        self.add(Kind::Indented);
        Started::Leaf
    }

    fn start_quote(&mut self, cursor: &mut Cursor<'_>) -> Started {
        if !Self::quote_goes_on(cursor) {
            return Started::Nothing;
        }
        self.add(Kind::Quote);
        Started::Container
    }

    fn start_note(&mut self, cursor: &mut Cursor<'_>) -> Started {
        let label = cursor.text().strip_prefix("[^").and_then(|rest| rest.split_once("]:")).map(|(label, _)| label);
        let is_label =
            |label: &&str| !label.is_empty() && !label.contains(|c: char| c.is_whitespace() || "[]".contains(c));
        let Some(label) = label.filter(is_label).filter(|_| self.options.github) else { return Started::Nothing };
        cursor.skip_spaces();
        cursor.take(label.len() + "[^]:".len());
        cursor.skip_spaces();
        self.add(Kind::Footnote(label.to_owned()));
        Started::Container
    }

    fn start_heading(&mut self, cursor: &mut Cursor<'_>) -> Started {
        let line = cursor.text();
        let level = line.bytes().take_while(|byte| *byte == b'#').count();
        let is_heading =
            (1..=MAX_LEVEL).contains(&level) && matches!(line.as_bytes().get(level), None | Some(b' ' | b'\t'));
        if !is_heading {
            return Started::Nothing;
        }
        let blank = [' ', '\t'];
        let text = line[level..].trim_matches(blank);
        let open = text.trim_end_matches('#');
        let text = if open.is_empty() || open.ends_with(blank) { open.trim_end_matches(blank) } else { text };
        self.add(Kind::Heading(u8::try_from(level).unwrap_or(1)));
        text.clone_into(&mut self.tip().text);
        cursor.finish();
        Started::Leaf
    }

    fn start_fence(&mut self, cursor: &mut Cursor<'_>) -> Started {
        let line = cursor.text();
        let Some(sign) = line.bytes().next().filter(|byte| matches!(byte, b'`' | b'~')) else {
            return Started::Nothing;
        };
        let length = line.bytes().take_while(|byte| *byte == sign).count();
        if length < MIN_SIGNS || (sign == b'`' && line[length..].contains('`')) {
            return Started::Nothing;
        }
        let indent = cursor.indent();
        cursor.skip_spaces();
        cursor.take(length);
        self.add(Kind::Fence { sign, length, indent, info: String::new() });
        Started::Leaf
    }

    fn start_html(&mut self, cursor: &mut Cursor<'_>) -> Started {
        if self.options.tags == Tags::Mdx {
            return self.start_code(cursor);
        }
        let Some(html) = HtmlBlock::of(cursor.text()) else { return Started::Nothing };
        if html == HtmlBlock::Any && self.is_in_paragraph(cursor) {
            return Started::Nothing;
        }
        self.add(Kind::Html(html));
        Started::Leaf
    }

    /// Starts the imports and exports, or the tags and expressions, of a text of MDX.
    fn start_code(&mut self, cursor: &mut Cursor<'_>) -> Started {
        let line = cursor.text();
        let is_module = ["import ", "export "].iter().any(|word| line.starts_with(word));
        let is_apart = self.container().kind == Kind::Document && self.tip().kind != Kind::Paragraph;
        if is_module && cursor.indent() == 0 && is_apart {
            self.add(Kind::Module);
            return Started::Leaf;
        }
        if !scan::is_piece(line) || scan::flow(line) == Flow::Text {
            return Started::Nothing;
        }
        let before = (self.container().kind == Kind::Paragraph).then(|| self.open[self.matched - 1]);
        cursor.skip_spaces();
        self.add(Kind::Flow(before));
        Started::Leaf
    }

    fn start_underline(&mut self, cursor: &mut Cursor<'_>) -> Started {
        let line = cursor.text().trim_end_matches([' ', '\t']);
        let level = match line.bytes().next() {
            Some(sign @ (b'=' | b'-')) if line.bytes().all(|byte| byte == sign) => 1 + u8::from(sign == b'-'),
            _ => return Started::Nothing,
        };
        if self.container().kind != Kind::Paragraph || !self.make_heading(level) {
            return Started::Nothing;
        }
        cursor.finish();
        Started::Leaf
    }

    fn start_rule(&mut self, cursor: &mut Cursor<'_>) -> Started {
        if !is_rule(cursor.text()) {
            return Started::Nothing;
        }
        self.add(Kind::Rule);
        cursor.finish();
        Started::Leaf
    }

    fn start_item(&mut self, cursor: &mut Cursor<'_>) -> Started {
        let is_in_paragraph = self.container().kind == Kind::Paragraph;
        mark(cursor, is_in_paragraph).map_or(Started::Nothing, |(mark, columns)| self.add_item(mark, columns))
    }

    fn add_item(&mut self, mark: Mark, columns: usize) -> Started {
        self.close_to(self.matched);
        let is_same = |other: &Mark| other.sign == mark.sign && other.start.is_some() == mark.start.is_some();
        if !matches!(&self.tip().kind, Kind::List { mark, .. } if is_same(mark)) {
            self.add(Kind::List { mark, is_tight: true });
        }
        self.add(Kind::Item(columns));
        Started::Container
    }

    fn start_table(&mut self, cursor: &mut Cursor<'_>) -> Started {
        if !self.options.github || self.container().kind != Kind::Paragraph || !self.make_table(cursor.text()) {
            return Started::Nothing;
        }
        cursor.finish();
        Started::Leaf
    }
}

/// Whether a line is a rule: three signs or more, with any spaces between them.
fn is_rule(line: &str) -> bool {
    let Some(sign) = line.bytes().next().filter(|byte| b"*-_".contains(byte)) else { return false };
    let is_of_rule = |byte: u8| byte == sign || matches!(byte, b' ' | b'\t');
    line.bytes().all(is_of_rule) && line.bytes().filter(|byte| *byte == sign).count() >= MIN_SIGNS
}

/// The mark of the item that `text` starts with, and its bytes.
fn sign(text: &str) -> Option<(Mark, usize)> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let sign = text.as_bytes().get(digits).copied()?;
    let start = match (digits, sign) {
        (0, b'-' | b'+' | b'*') => None,
        (1..=MAX_DIGITS, b'.' | b')') => Some(text[..digits].parse().ok()?),
        _ => return None,
    };
    Some((Mark { sign, start }, digits + 1))
}

/// Takes the mark of an item, and gives it with the columns that the text of the item is after.
fn mark(cursor: &mut Cursor<'_>, is_in_paragraph: bool) -> Option<(Mark, usize)> {
    let text = cursor.text();
    let (mark, length) = sign(text)?;
    let after = &text[length..];
    let is_apart = after.is_empty() || after.starts_with([' ', '\t']);
    let is_blank = after.trim_matches([' ', '\t']).is_empty();
    if !is_apart || (is_in_paragraph && (is_blank || mark.start.is_some_and(|start| start != 1))) {
        return None;
    }
    let indent = cursor.indent();
    cursor.skip_spaces();
    cursor.take(length);
    let gap = cursor.indent();
    if is_blank || gap > MAX_GAP {
        cursor.take_space();
        return Some((mark, indent + length + 1));
    }
    cursor.take(gap);
    Some((mark, indent + length + gap))
}
