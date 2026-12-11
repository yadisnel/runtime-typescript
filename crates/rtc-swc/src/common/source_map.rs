//! The parts of `swc_common::source_map` at `da79677` that the code generator uses: the files of a compilation at
//! their positions, and the text of a span. rt keeps its own source map for diagnostics (006 FR-004).

use std::cell::RefCell;
use std::fmt;

use crate::common::sync::Lrc;
use crate::common::{BytePos, Span};

/// One source file at its place in the positions of a compilation.
#[derive(Debug)]
pub struct SourceFile {
    /// The text.
    pub src: Lrc<str>,
    /// The position of its first byte.
    pub start_pos: BytePos,
    /// The position after its last byte.
    pub end_pos: BytePos,
}

/// The files of a compilation.
#[derive(Debug, Default)]
pub struct SourceMap {
    files: RefCell<Vec<Lrc<SourceFile>>>,
}

impl SourceMap {
    /// Adds a file after the others, one position apart as in SWC, so that even empty files have distinct positions;
    /// the first starts at 1. A leading byte order mark is dropped, as SWC drops it.
    pub fn new_source_file(&self, src: impl Into<Lrc<str>>) -> Lrc<SourceFile> {
        let src: Lrc<str> = src.into();
        let src: Lrc<str> = match src.strip_prefix('\u{feff}') {
            Some(rest) => Lrc::from(rest),
            None => src,
        };
        let mut files = self.files.borrow_mut();
        let start = files.last().map_or(1, |f| f.end_pos.0 + 1);
        let len = u32::try_from(src.len()).unwrap_or(u32::MAX - start);
        let file = Lrc::new(SourceFile {
            src,
            start_pos: BytePos(start),
            end_pos: BytePos(start + len),
        });
        files.push(file.clone());
        file
    }
}

/// A span that does not lie inside one file of the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanSnippetError(pub Span);

impl fmt::Display for SpanSnippetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the span {:?} is not inside one source file", self.0)
    }
}

/// What the code generator asks of a source map.
pub trait SourceMapper {
    /// The text of `sp`.
    ///
    /// # Errors
    ///
    /// [`SpanSnippetError`] when `sp` is not inside one file.
    fn span_to_snippet(&self, sp: Span) -> Result<String, SpanSnippetError>;

    /// The position in the map of a position of the AST; they are the same here.
    fn map_raw_pos(&self, raw_pos: BytePos) -> BytePos {
        raw_pos
    }
}

impl SourceMapper for SourceMap {
    fn span_to_snippet(&self, sp: Span) -> Result<String, SpanSnippetError> {
        let files = self.files.borrow();
        let file = files
            .iter()
            .find(|f| f.start_pos <= sp.lo && sp.hi <= f.end_pos)
            .ok_or(SpanSnippetError(sp))?;
        let (lo, hi) = (
            (sp.lo - file.start_pos).0 as usize,
            (sp.hi - file.start_pos).0 as usize,
        );
        file.src
            .get(lo..hi)
            .map(str::to_owned)
            .ok_or(SpanSnippetError(sp))
    }
}

/// A [`SourceMapper`] behind a pointer.
pub type SourceMapperDyn = dyn SourceMapper;

/// A line and a column of generated code, for a `.map` file.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct LineCol {
    /// The line, from 0.
    pub line: u32,
    /// The UTF-16 column in the line, from 0.
    pub col: u32,
}
