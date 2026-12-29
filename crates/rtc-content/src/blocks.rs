//! The blocks of a document: each line goes on with the open blocks, starts others or is text of the last one.

use std::collections::HashMap;

use crate::characters::unescaped;
use crate::cursor::Cursor;
use crate::references::{Definitions, normal};
use crate::scan::{self, Flow};
use crate::starts::Started;
use crate::tags::HtmlBlock;
use crate::{Align, Options, Tags, tables};

/// What a list is; the items that differ in its mark are of another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    /// The sign: `-`, `+` or `*`, or what goes after the number.
    pub sign: u8,
    /// Its number.
    pub start: Option<u32>,
}

/// The kind of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Document,
    Quote,
    List {
        mark: Mark,
        /// Nothing of the list is after an empty line.
        is_tight: bool,
    },
    /// An item, with the columns that its text is after.
    Item(usize),
    /// A footnote, with its label.
    Footnote(String),
    Paragraph,
    Heading(u8),
    Fence {
        sign: u8,
        length: usize,
        indent: usize,
        info: String,
    },
    Indented,
    Html(HtmlBlock),
    Rule,
    Table(Vec<Align>),
    /// Imports and exports of a text of MDX.
    Module,
    /// Tags and expressions of a text of MDX, with the paragraph that they go on with if they turn out to be text.
    Flow(Option<usize>),
}

impl Kind {
    /// Whether it has blocks inside.
    fn holds(&self, inside: &Self) -> bool {
        match self {
            Self::List { .. } => matches!(inside, Self::Item(_)),
            Self::Document | Self::Quote | Self::Item(_) | Self::Footnote(_) => !matches!(inside, Self::Item(_)),
            _ => false,
        }
    }

    /// Whether each line is its text and starts no block.
    const fn is_verbatim(&self) -> bool {
        matches!(self, Self::Fence { .. } | Self::Indented | Self::Html(_) | Self::Module | Self::Flow(_))
    }
}

/// A block, with the numbers of its first and its last line.
#[derive(Debug)]
pub(crate) struct Block {
    pub kind: Kind,
    pub children: Vec<usize>,
    pub text: String,
    /// The line where its text starts.
    pub line: usize,
    first: usize,
    last: usize,
}

/// The blocks of a document; the first one is the document.
#[derive(Debug)]
pub(crate) struct Blocks {
    pub all: Vec<Block>,
    pub definitions: Definitions,
    /// The blocks that are open, each inside the one before.
    pub(crate) open: Vec<usize>,
    /// How many of those the line goes on with.
    pub(crate) matched: usize,
    line: usize,
    pub(crate) options: Options,
}

/// What a line does with an open block.
enum Goes {
    On,
    Out,
    /// It is the end of the block, and has nothing more.
    End,
}

impl Blocks {
    pub fn of(text: &str, options: Options) -> Self {
        let kind = Kind::Document;
        let document = Block { kind, children: Vec::new(), text: String::new(), line: 1, first: 1, last: 1 };
        let definitions = Definitions::default();
        let mut blocks = Self { all: vec![document], definitions, open: vec![0], matched: 1, line: 0, options };
        let text = text.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "\u{fffd}");
        let whole = text.strip_suffix('\n').unwrap_or(&text);
        for line in whole.split('\n') {
            blocks.read(line);
        }
        blocks.line += 1;
        blocks.close_to(0);
        blocks
    }

    /// The block that the line is inside of.
    pub(crate) fn container(&self) -> &Block {
        &self.all[self.open[self.matched - 1]]
    }

    /// The last block that is open.
    pub(crate) fn tip(&mut self) -> &mut Block {
        let tip = self.open.last().copied().unwrap_or_default();
        &mut self.all[tip]
    }

    fn read(&mut self, line: &str) {
        self.line += 1;
        let mut cursor = Cursor::new(line, self.options.tags != Tags::Mdx);
        self.matched = 1;
        while self.matched < self.open.len() {
            match self.goes_on(self.open[self.matched], &mut cursor) {
                Goes::On => self.matched += 1,
                Goes::Out => break,
                Goes::End => {
                    self.line += 1;
                    self.close_to(self.matched);
                    self.line -= 1;
                    return;
                }
            }
        }
        while !self.container().kind.is_verbatim() {
            match self.start(&mut cursor) {
                Started::Nothing => {
                    cursor.skip_spaces();
                    break;
                }
                Started::Container => {}
                Started::Leaf => break,
            }
        }
        self.write(&mut cursor);
    }

    /// Gives what is left of a line to the block that it is of.
    fn write(&mut self, cursor: &mut Cursor<'_>) {
        let is_late = self.matched < self.open.len() && !cursor.is_blank();
        if is_late && self.tip().kind == Kind::Paragraph {
            self.add_line(&cursor.rest());
            return;
        }
        self.close_to(self.matched);
        match &self.container().kind {
            Kind::Html(html) => {
                let is_end = html.is_end(&cursor.rest());
                self.add_line(&cursor.rest());
                if is_end {
                    self.line += 1;
                    self.close_to(self.matched - 1);
                    self.line -= 1;
                }
            }
            Kind::Heading(_) | Kind::Rule => {}
            Kind::Flow(_) => {
                self.add_line(&cursor.rest());
                self.end_flow();
            }
            // The line under the head of a table is not one of its rows.
            Kind::Table(_) if cursor.is_blank() => {}
            Kind::Paragraph | Kind::Fence { .. } | Kind::Indented | Kind::Table(_) | Kind::Module => {
                self.add_line(&cursor.rest());
            }
            _ if cursor.is_blank() => {}
            _ => {
                cursor.skip_spaces();
                self.add(Kind::Paragraph);
                self.add_line(&cursor.rest());
            }
        }
    }

    fn add_line(&mut self, line: &str) {
        let tip = self.tip();
        tip.text.push_str(line);
        tip.text.push('\n');
    }

    /// Opens a block inside the last one that can have it.
    pub(crate) fn add(&mut self, kind: Kind) {
        self.close_to(self.matched);
        while !self.tip().kind.holds(&kind) {
            self.close_to(self.open.len() - 1);
        }
        let id = self.all.len();
        self.tip().children.push(id);
        let line = self.line;
        self.all.push(Block { kind, children: Vec::new(), text: String::new(), line, first: line, last: line });
        self.open.push(id);
        self.matched = self.open.len();
    }

    fn goes_on(&self, id: usize, cursor: &mut Cursor<'_>) -> Goes {
        let block = &self.all[id];
        let is_on = match &block.kind {
            Kind::Document | Kind::List { .. } | Kind::Flow(_) => true,
            Kind::Quote => Self::quote_goes_on(cursor),
            Kind::Item(_) | Kind::Footnote(_) if cursor.is_blank() => {
                cursor.skip_spaces();
                !block.children.is_empty()
            }
            Kind::Item(_) | Kind::Footnote(_) => take_indent(cursor, columns_of(&block.kind)),
            Kind::Paragraph | Kind::Table(_) => !cursor.is_blank(),
            Kind::Heading(_) | Kind::Rule => false,
            Kind::Module => !(cursor.is_blank() && scan::module(&block.text).is_some()),
            Kind::Indented if cursor.is_blank() && !cursor.is_code() => {
                cursor.skip_spaces();
                true
            }
            Kind::Indented => take_indent(cursor, crate::cursor::CODE_INDENT),
            Kind::Html(html) => !(cursor.is_blank() && html.ends_with_blank()),
            Kind::Fence { sign, length, indent, .. } => {
                if !cursor.is_code() && closes(cursor.text(), *sign, *length) {
                    return Goes::End;
                }
                let _ = (0..*indent).take_while(|_| cursor.take_space()).count();
                true
            }
        };
        if is_on { Goes::On } else { Goes::Out }
    }

    /// Goes over the `>` of a quote.
    pub(crate) fn quote_goes_on(cursor: &mut Cursor<'_>) -> bool {
        let is_quote = !cursor.is_code() && cursor.text().starts_with('>');
        if is_quote {
            cursor.skip_spaces();
            cursor.take(1);
            cursor.take_space();
        }
        is_quote
    }

    /// Closes the open blocks after the first `count`, at the line before.
    pub(crate) fn close_to(&mut self, count: usize) {
        while self.open.len() > count
            && let Some(id) = self.open.pop()
        {
            self.all[id].last = self.line - 1;
            self.finish(id);
        }
    }

    fn finish(&mut self, id: usize) {
        match &self.all[id].kind {
            Kind::Paragraph => self.finish_paragraph(id),
            Kind::Fence { .. } => self.finish_fence(id),
            // What is not whole is text, which says what it has wrong.
            Kind::Flow(_) if scan::flow(self.all[id].text.trim_end()) != Flow::Whole => {
                self.all[id].kind = Kind::Paragraph;
            }
            Kind::Indented => {
                let text = without_blank_end(&self.all[id].text);
                self.all[id].last = self.all[id].first + text.lines().count() - 1;
                self.all[id].text = text;
            }
            Kind::Html(_) => {
                let text = without_blank_end(&self.all[id].text);
                text.trim_end_matches('\n').clone_into(&mut self.all[id].text);
            }
            Kind::Item(_) => {
                let last = self.all[id].children.last().map(|child| self.all[*child].last);
                self.all[id].last = last.unwrap_or(self.all[id].first);
            }
            Kind::List { mark, .. } => {
                let kind = Kind::List { mark: *mark, is_tight: self.is_tight(id) };
                self.all[id].kind = kind;
                let last = self.all[id].children.last().map(|child| self.all[*child].last);
                self.all[id].last = last.unwrap_or(self.all[id].last);
            }
            _ => {}
        }
    }

    /// Takes the definitions out of a paragraph, which goes away when it has nothing more.
    fn finish_paragraph(&mut self, id: usize) {
        let text = std::mem::take(&mut self.all[id].text);
        let rest = self.definitions.take(&text);
        if rest.trim().is_empty() {
            let parent = self.open.last().copied().unwrap_or_default();
            self.all[parent].children.retain(|child| *child != id);
        }
        self.all[id].line += text[..text.len() - rest.len()].matches('\n').count();
        rest.clone_into(&mut self.all[id].text);
    }

    /// Closes the open tags and expressions at the line that makes them whole, or makes them the text that they are.
    fn end_flow(&mut self) {
        let &Kind::Flow(before) = &self.tip().kind else { return };
        match scan::flow(self.tip().text.trim_end_matches('\n')) {
            Flow::Open => {}
            Flow::Whole => {
                self.line += 1;
                self.close_to(self.matched - 1);
                self.line -= 1;
            }
            Flow::Text => match before {
                Some(paragraph) => self.join_paragraph(paragraph),
                None => self.tip().kind = Kind::Paragraph,
            },
        }
    }

    /// Gives the text of the last block to the paragraph before it, which is open again.
    fn join_paragraph(&mut self, paragraph: usize) {
        let Some(id) = self.open.pop() else { return };
        self.tip().children.pop();
        // One that had only definitions is not there.
        if self.tip().children.last() != Some(&paragraph) {
            self.tip().children.push(paragraph);
            self.all[paragraph].line = self.all[id].line;
        }
        let text = std::mem::take(&mut self.all[id].text);
        self.all[paragraph].text.push_str(&text);
        self.open.push(paragraph);
    }

    fn finish_fence(&mut self, id: usize) {
        let block = &mut self.all[id];
        let (said, code) = block.text.split_once('\n').unwrap_or((&block.text, ""));
        let said = unescaped(said.trim());
        let code = code.to_owned();
        block.text = code;
        if let Kind::Fence { info, .. } = &mut block.kind {
            *info = said;
        }
    }

    /// Whether no block of a list, or directly inside its items, has an empty line before the next one.
    fn is_tight(&self, list: usize) -> bool {
        let is_joined = |ids: &[usize]| ids.windows(2).all(|two| self.all[two[0]].last + 1 == self.all[two[1]].first);
        let items = &self.all[list].children;
        is_joined(items) && items.iter().all(|item| is_joined(&self.all[*item].children))
    }

    /// Makes the open paragraph a heading, if it has more than definitions.
    pub(crate) fn make_heading(&mut self, level: u8) -> bool {
        let text = std::mem::take(&mut self.tip().text);
        let rest = self.definitions.take(&text).to_owned();
        let has_text = !rest.trim().is_empty();
        let tip = self.tip();
        tip.line += text[..text.len() - rest.len()].matches('\n').count();
        tip.text = rest;
        if has_text {
            tip.kind = Kind::Heading(level);
        }
        has_text
    }

    /// Makes the last line of the open paragraph the head of a table, whose columns the line `marks` says.
    pub(crate) fn make_table(&mut self, marks: &str) -> bool {
        let Some(columns) = tables::columns(marks) else { return false };
        let text = self.tip().text.clone();
        let lines = text.trim_end_matches('\n');
        let (before, head) = lines.rsplit_once('\n').map_or(("", lines), |(before, head)| (before, head));
        if tables::cells(head).len() != columns.len() {
            return false;
        }
        if before.is_empty() {
            self.tip().kind = Kind::Table(columns);
        } else {
            let kept = format!("{before}\n");
            self.tip().text = kept;
            self.line -= 1;
            self.close_to(self.matched - 1);
            self.matched -= 1;
            self.add(Kind::Table(columns));
            self.line += 1;
        }
        self.tip().text = format!("{head}\n");
        true
    }

    /// The footnotes that the document has, by their label.
    pub fn notes(&self) -> HashMap<String, usize> {
        let mut notes = HashMap::new();
        for (id, block) in self.all.iter().enumerate() {
            if let Kind::Footnote(label) = &block.kind {
                notes.entry(normal(label)).or_insert(id);
            }
        }
        notes
    }
}

/// The columns that the text of an item or of a footnote is after.
const fn columns_of(kind: &Kind) -> usize {
    match kind {
        Kind::Item(columns) => *columns,
        _ => crate::cursor::CODE_INDENT,
    }
}

fn take_indent(cursor: &mut Cursor<'_>, columns: usize) -> bool {
    let is_inside = cursor.indent() >= columns;
    if is_inside {
        cursor.take(columns);
    }
    is_inside
}

/// Whether a line closes a fence of `length` signs.
fn closes(line: &str, sign: u8, length: usize) -> bool {
    let count = line.bytes().take_while(|byte| *byte == sign).count();
    count >= length && line[count..].trim_matches([' ', '\t']).is_empty()
}

fn without_blank_end(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let count = lines.iter().rposition(|line| !line.trim_matches([' ', '\t']).is_empty()).map_or(0, |last| last + 1);
    lines[..count].iter().flat_map(|line| [line, "\n"]).collect()
}
