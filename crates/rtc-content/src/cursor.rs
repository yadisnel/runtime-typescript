//! A line that is read by columns, where a tab may be taken in part.

/// The columns that a tab goes to.
const TAB: usize = 4;
/// A line with this indentation is code.
pub(crate) const CODE_INDENT: usize = 4;

/// Where the reader is in a line, and the first character that is not a space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cursor<'a> {
    line: &'a str,
    pub offset: usize,
    pub column: usize,
    /// A tab was taken in part, and the rest of it are spaces.
    is_in_tab: bool,
    /// The byte of the next character that is not a space.
    pub next: usize,
    next_column: usize,
    /// A line with enough indentation is code.
    has_code: bool,
}

impl<'a> Cursor<'a> {
    pub fn new(line: &'a str, has_code: bool) -> Self {
        let mut cursor = Self { line, offset: 0, column: 0, is_in_tab: false, next: 0, next_column: 0, has_code };
        cursor.look();
        cursor
    }

    fn byte(&self) -> Option<u8> {
        self.line.as_bytes().get(self.offset).copied()
    }

    /// Finds the next character that is not a space.
    fn look(&mut self) {
        let mut column = self.column;
        let mut at = self.offset;
        for byte in self.line.as_bytes()[self.offset..].iter().take_while(|byte| matches!(byte, b' ' | b'\t')) {
            column += if *byte == b'\t' { TAB - column % TAB } else { 1 };
            at += 1;
        }
        self.next = at;
        self.next_column = column;
    }

    /// The columns before the next character that is not a space.
    pub fn indent(&self) -> usize {
        self.next_column - self.column
    }

    pub fn is_code(&self) -> bool {
        self.has_code && self.indent() >= CODE_INDENT
    }

    /// Whether only spaces are left.
    pub fn is_blank(&self) -> bool {
        self.next == self.line.len()
    }

    /// What is left after the spaces.
    pub fn text(&self) -> &'a str {
        &self.line[self.next..]
    }

    /// What is left with its spaces, those of a tab taken in part too.
    pub fn rest(&self) -> String {
        if self.is_in_tab {
            return format!("{}{}", " ".repeat(TAB - self.column % TAB), &self.line[self.offset + 1..]);
        }
        self.line[self.offset..].to_owned()
    }

    /// Goes to the next character that is not a space.
    pub fn skip_spaces(&mut self) {
        self.offset = self.next;
        self.column = self.next_column;
        self.is_in_tab = false;
    }

    /// Goes over `count` columns of characters of one byte.
    pub fn take(&mut self, count: usize) {
        let mut left = count;
        while left > 0
            && let Some(byte) = self.byte()
        {
            let columns = if byte == b'\t' { TAB - self.column % TAB } else { 1 };
            let taken = columns.min(left);
            self.is_in_tab = columns > left;
            self.column += taken;
            self.offset += usize::from(!self.is_in_tab);
            left -= taken;
        }
        self.look();
    }

    /// Goes over a space or a tab, if there is one.
    pub fn take_space(&mut self) -> bool {
        let is_space = matches!(self.byte(), Some(b' ' | b'\t'));
        if is_space {
            self.take(1);
        }
        is_space
    }

    pub fn finish(&mut self) {
        self.offset = self.line.len();
        self.is_in_tab = false;
        self.look();
    }
}
