//! Markdown (069 FR-002): `CommonMark` 0.31 with the tables, the task lists, the footnotes, the strikethrough and the
//! bare links of GitHub, as events and as HTML; MDX as code with
//! JSX, the colours of the code (FR-004), and the head of a file of content (FR-003).

#![forbid(unsafe_code)]

mod autolinks;
mod blocks;
mod brackets;
mod characters;
mod cursor;
mod document;
mod emphasis;
pub mod frontmatter;
mod headings;
pub mod highlight;
mod html;
mod inlines;
pub mod mdx;
mod references;
mod scan;
mod starts;
mod tables;
mod tags;

pub use document::parse;
pub use headings::{Heading, headings, words};
pub use html::{escaped, slug, to_html};
pub use scan::JsxTag;

/// What the tags of a text are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tags {
    /// Text: they are shown as they are written, and a link cannot run a script.
    Shown,
    /// Tags of the page.
    Html,
    /// Those of MDX: the text has imports, exports, elements and expressions, and neither tags of HTML nor code by its
    /// indentation.
    Mdx,
}

/// What a Markdown text may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// What the tags of the text are.
    pub tags: Tags,
    /// The tables, the task lists, the footnotes, the strikethrough and the bare links of GitHub.
    pub github: bool,
    /// Each heading has an `id` made from its text.
    pub heading_ids: bool,
    /// The parts of the code whose language has a grammar have a class each one.
    pub colours: bool,
}

impl Options {
    /// Those of a text of MDX.
    #[must_use]
    pub fn mdx() -> Self {
        Self { tags: Tags::Mdx, ..Self::default() }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self { tags: Tags::Shown, github: true, heading_ids: true, colours: false }
    }
}

/// Where the text of a column is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Where the page has it.
    Usual,
    /// At the left.
    Left,
    /// In the middle.
    Center,
    /// At the right.
    Right,
}

/// Something with other things inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tag {
    /// A paragraph.
    Paragraph,
    /// A heading of a level from 1 to 6.
    Heading(u8),
    /// A quote.
    Quote,
    /// A list, with its first number when it has numbers.
    List(Option<u32>),
    /// An item of a list.
    Item,
    /// Code, with what its fence says of it.
    Code(String),
    /// A table.
    Table,
    /// The head of a table.
    TableHead,
    /// The rows after the head.
    TableBody,
    /// A row of a table.
    Row,
    /// A cell, which is of the head when the first is true.
    Cell(bool, Align),
    /// Text with emphasis.
    Emphasis,
    /// Text with strong emphasis.
    Strong,
    /// Text that is struck through.
    Strikethrough,
    /// A link.
    Link {
        /// Where it goes.
        href: String,
        /// What it says of itself.
        title: Option<String>,
    },
    /// An image, whose content is its text.
    Image {
        /// Its address.
        src: String,
        /// What it says of itself.
        title: Option<String>,
    },
    /// The notes at the end of the document.
    Footnotes,
    /// A note, with its label and how many times the text has it.
    Footnote(String, usize),
}

/// A part of a document, in the order of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Something begins.
    Start(Tag),
    /// It ends.
    End(Tag),
    /// Text, without its escapes.
    Text(String),
    /// Code inside a line.
    Code(String),
    /// A tag, or a block of them.
    Html(String),
    /// The end of a line inside a paragraph.
    SoftBreak,
    /// A line that the text ends.
    HardBreak,
    /// A line between two parts.
    Rule,
    /// The box of a task, which may be done.
    Task(bool),
    /// The number of a footnote, its label, and which one of its references this is, from 1.
    Reference {
        /// The number of the note.
        number: usize,
        /// Its label.
        label: String,
        /// Which one of its references this is.
        nth: usize,
    },
    /// Imports and exports of a text of MDX.
    Module {
        /// Their code.
        text: String,
        /// The line of the text where they start, from 1.
        line: usize,
    },
    /// An expression of a text of MDX.
    Expression {
        /// Its code, with its braces.
        text: String,
        /// The line where it starts, from 1.
        line: usize,
    },
    /// A tag of a text of MDX.
    Jsx {
        /// Its code.
        text: String,
        /// The name of its element, which a fragment has not.
        name: String,
        /// What it does.
        tag: JsxTag,
        /// The line where it starts, from 1.
        line: usize,
    },
    /// Something of a text of MDX that is wrong.
    Wrong {
        /// What is wrong.
        message: String,
        /// Its line, from 1.
        line: usize,
    },
}
