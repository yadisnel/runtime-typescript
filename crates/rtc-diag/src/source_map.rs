//! Positions of 006 FR-004: a byte offset into a file becomes a line and a column counted in UTF-16 code units from 1,
//! with LF, CRLF and CR each one line break, as LSP positions are. Offsets count from the first byte after a leading
//! byte order mark.

/// The byte order mark a file may start with.
const BOM: char = '\u{feff}';

/// A line and a column, both from 1; the column counts UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// The line, from 1.
    pub line: u32,
    /// The column in UTF-16 code units, from 1.
    pub column: u32,
}

/// The starts of the lines of a text, to turn byte offsets into positions.
#[derive(Clone, Debug)]
pub struct LineIndex<'a> {
    text: &'a str,
    /// The byte offset where each line starts; the first is 0.
    starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    /// The index of `text`, without its byte order mark if it has one.
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        let text = text.strip_prefix(BOM).unwrap_or(text);
        let bytes = text.as_bytes();
        let mut starts = vec![0];
        for (i, &byte) in bytes.iter().enumerate() {
            let breaks = byte == b'\n' || (byte == b'\r' && bytes.get(i + 1) != Some(&b'\n'));
            if breaks {
                starts.push(i + 1);
            }
        }
        Self { text, starts }
    }

    /// The text the offsets count in: the text given, without a byte order mark.
    #[must_use]
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// The text of a line, from 1, without its break; empty for a line the text has not.
    #[must_use]
    pub fn line(&self, line: u32) -> &'a str {
        let Some((start, end)) = self.bounds(line) else { return "" };
        self.text[start..end].trim_end_matches(['\r', '\n'])
    }

    /// The byte offset where a line, from 1, starts; the end of the text for a line it has not.
    #[must_use]
    pub fn line_start(&self, line: u32) -> usize {
        self.bounds(line).map_or(self.text.len(), |(start, _)| start)
    }

    /// The bytes of a line with its break.
    fn bounds(&self, line: u32) -> Option<(usize, usize)> {
        let index = usize::try_from(line).ok()?.checked_sub(1)?;
        let start = *self.starts.get(index)?;
        Some((start, self.starts.get(index + 1).copied().unwrap_or(self.text.len())))
    }

    /// The position of a byte offset. An offset past the end is the end, and one inside a character or between the
    /// CR and the LF of a CRLF is the position of what comes before it.
    #[must_use]
    pub fn position(&self, offset: u32) -> Position {
        let mut offset = usize::try_from(offset).map_or(self.text.len(), |o| o.min(self.text.len()));
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.starts.partition_point(|&start| start <= offset);
        let start = self.starts[line - 1];
        let column = self.text[start..offset].encode_utf16().count();
        Position { line: saturate(line), column: saturate(column + 1) }
    }

    /// The byte offset of a position, as LSP reads one the text has not: past the last line it is the end of the text,
    /// past the end of a line the end of that line, and between the two units of a character its start.
    #[must_use]
    pub fn offset(&self, position: Position) -> u32 {
        let start = self.line_start(position.line);
        let mut units = usize::try_from(position.column).unwrap_or(usize::MAX).saturating_sub(1);
        let before = self.line(position.line).chars().take_while(|character| {
            let left = units.checked_sub(character.len_utf16());
            units = left.unwrap_or_default();
            left.is_some()
        });
        saturate(start + before.map(char::len_utf8).sum::<usize>())
    }
}

/// A count as `u32`; source files are capped well below 4 GiB, so the cap is never reached on a real file.
fn saturate(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
