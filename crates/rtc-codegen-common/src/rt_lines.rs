//! The part of `.rt_lines` that a module has before the link (012 FR-004): offsets from the start of each function. 017
//! joins the fragments when each function has its address.

/// The places of the source of the code of a module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineFragment {
    /// The files the rows name.
    pub files: Vec<String>,
    /// The functions, in the order of the module.
    pub functions: Vec<FunctionLines>,
}

/// The places of a function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionLines {
    /// Its symbol.
    pub symbol: String,
    /// The bytes of its code.
    pub size: u32,
    /// Its rows, by offset; each one holds up to the next.
    pub rows: Vec<Row>,
}

/// The place of the source of the code from an offset on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The offset from the start of the function.
    pub offset: u32,
    /// The index of the file in [`LineFragment::files`].
    pub file: u32,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1.
    pub column: u32,
}

impl FunctionLines {
    /// The places of a function of `size` bytes: `rows` in the order of their offsets, without those that repeat the
    /// place of the row before.
    #[must_use]
    pub fn new(symbol: String, size: u32, rows: impl IntoIterator<Item = Row>) -> Self {
        let mut kept: Vec<Row> = Vec::new();
        for row in rows {
            let place = |r: &Row| (r.file, r.line, r.column);
            match kept.last_mut() {
                Some(last) if place(last) == place(&row) => {}
                Some(last) if last.offset == row.offset => *last = row,
                _ => kept.push(row),
            }
        }
        Self { symbol, size, rows: kept }
    }
}

#[cfg(test)]
mod tests {
    use super::{FunctionLines, Row};

    fn row(offset: u32, line: u32) -> Row {
        Row { offset, file: 0, line, column: 1 }
    }

    #[test]
    fn a_row_says_something_new() {
        let rows = [row(0, 3), row(4, 3), row(8, 4), row(8, 5), row(12, 3)];
        let lines = FunctionLines::new("f".to_owned(), 16, rows);
        assert_eq!(lines.rows, [row(0, 3), row(8, 5), row(12, 3)]);
    }
}
