//! What `rt explain` prints (016 FR-006).

use crate::catalogue::Code;

/// The explanation of a code: its name and its summary, what to do, and its page.
#[must_use]
pub fn explain(code: Code) -> String {
    format!("{}: {}\n\n{}\n\nWhat to do: {}\n", code.name(), code.summary(), code.page(), code.help())
}

/// Every code with its summary, one per line, aligned.
#[must_use]
pub fn list() -> String {
    let width = Code::all().map(|code| code.name().len()).max().unwrap_or(0);
    Code::all().map(|code| format!("{:width$}  {}\n", code.name(), code.summary())).collect::<Vec<_>>().concat()
}

/// How many letters a name may differ in and still be suggested.
const NEAR: usize = 2;

/// The names of a list nearest to one that is not in it: three at most, the nearest first.
#[must_use]
pub fn similar<'n>(name: &str, known: impl IntoIterator<Item = &'n str>) -> Vec<&'n str> {
    let close = known.into_iter().map(|other| (distance(name, other), other));
    let mut close: Vec<(usize, &str)> = close.filter(|(d, _)| *d <= NEAR).collect();
    close.sort_unstable();
    close.into_iter().take(3).map(|(_, name)| name).collect()
}

/// What is said of a code that does not exist, with the names nearest to it.
#[must_use]
pub fn unknown(name: &str) -> String {
    format!("there is no code `{name}`{}", hint(name, Code::all().map(Code::name)))
}

/// The end of a message about a name that is not in a list: the names it may be.
pub(crate) fn hint<'n>(name: &str, known: impl IntoIterator<Item = &'n str>) -> String {
    let near: Vec<String> = similar(name, known).into_iter().map(|near| format!("`{near}`")).collect();
    if near.is_empty() { String::new() } else { format!("; the nearest: {}", near.join(", ")) }
}

/// The name of a list nearest to a misspelled one; none when every one differs too much, or in more than half its
/// letters.
#[must_use]
pub fn nearest<'n>(name: &str, known: impl IntoIterator<Item = &'n str>) -> Option<&'n str> {
    let close = known.into_iter().map(|other| (distance(name, other), other));
    close.filter(|(d, other)| *d <= NEAR && *d * 2 <= other.chars().count()).min().map(|(_, other)| other)
}

/// How many letters have to be added, removed or changed to turn one name into the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}
