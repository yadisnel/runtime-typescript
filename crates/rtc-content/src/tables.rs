//! The rows of a table.

use crate::Align;

/// The cells of a row, without the bars at its ends. A bar after a `\` is of the text.
pub(crate) fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let mut cells = vec![String::new()];
    let mut is_escaped = false;
    for c in row.chars() {
        let cell = cells.len() - 1;
        if c == '|' && !is_escaped {
            cells.push(String::new());
        } else if c == '|' {
            cells[cell].pop();
            cells[cell].push(c);
        } else {
            cells[cell].push(c);
        }
        is_escaped = c == '\\' && !is_escaped;
    }
    if cells.len() > 1 && cells.last().is_some_and(|last| last.trim().is_empty()) {
        cells.pop();
    }
    cells.into_iter().map(|cell| cell.trim().to_owned()).collect()
}

/// The columns that the line under the head of a table says.
pub(crate) fn columns(line: &str) -> Option<Vec<Align>> {
    let one = |cell: &String| {
        let start = cell.strip_prefix(':');
        let rest = start.unwrap_or(cell);
        let end = rest.strip_suffix(':');
        let line = end.unwrap_or(rest);
        let is_line = !line.is_empty() && line.bytes().all(|byte| byte == b'-');
        is_line.then_some(match (start, end) {
            (Some(_), Some(_)) => Align::Center,
            (Some(_), None) => Align::Left,
            (None, Some(_)) => Align::Right,
            (None, None) => Align::Usual,
        })
    };
    cells(line).iter().map(one).collect()
}
