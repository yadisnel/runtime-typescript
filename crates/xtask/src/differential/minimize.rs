//! Makes a program that differs smaller by delta debugging (020 FR-006): first its statements, then its expressions.

/// The smallest program that this finds from `text` for which `differs` still holds. `text` is one of them.
#[must_use]
pub fn smallest(text: &str, differs: &dyn Fn(&str) -> bool) -> String {
    let mut best = text.to_owned();
    loop {
        let before = best.len();
        best = expressions(&statements(&best, differs), differs);
        if best.len() >= before {
            return best;
        }
    }
}

/// `text` without the statements it does not need.
fn statements(text: &str, differs: &dyn Fn(&str) -> bool) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    let mut size = lines.len().div_ceil(2);
    while size > 0 {
        let mut at = 0;
        while at < lines.len() {
            let without = end_of(&lines, at, size).map(|end| [&lines[..at], &lines[end..]].concat());
            let inner = unwrapped(&lines, at).filter(|_| size == 1);
            match without.into_iter().chain(inner).find(|fewer| differs(&joined(fewer))) {
                Some(fewer) => lines = fewer,
                None => at += size,
            }
        }
        size /= 2;
    }
    joined(&lines)
}

fn joined(lines: &[&str]) -> String {
    lines.iter().flat_map(|line| [line, "\n"]).collect()
}

/// The end of the shortest run of lines from `at` with `size` of them at least that closes the blocks it opens; none when
/// a block that was open before ends in it.
fn end_of(lines: &[&str], at: usize, size: usize) -> Option<usize> {
    let mut open = 0;
    for (position, line) in lines.iter().enumerate().skip(at) {
        open += depth_of(line);
        if open < 0 {
            return None;
        }
        if open == 0 && position + 1 - at >= size {
            return Some(position + 1);
        }
    }
    (open == 0).then_some(lines.len())
}

/// How many brackets `line` leaves open, those in its texts included: the programs have them in pairs there.
fn depth_of(line: &str) -> i32 {
    line.chars().fold(0, |open, letter| match letter {
        '{' | '(' | '[' => open + 1,
        '}' | ')' | ']' => open - 1,
        _ => open,
    })
}

/// The lines with those of the block that starts at `at` in its place; none when no block starts there.
fn unwrapped<'t>(lines: &[&'t str], at: usize) -> Option<Vec<&'t str>> {
    let end = end_of(lines, at, 1)?;
    let is_block = lines.get(at).is_some_and(|line| line.ends_with('{')) && end > at + 1;
    is_block.then(|| [&lines[..at], &lines[at + 1..end - 1], &lines[end..]].concat())
}

/// `text` with each expression in brackets replaced by one of its parts, where that is enough.
fn expressions(text: &str, differs: &dyn Fn(&str) -> bool) -> String {
    let mut best = text.to_owned();
    let mut at = 0;
    while let Some(start) = best[at..].find(['(', '[']).map(|found| at + found) {
        let Some(end) = closed(&best, start) else { return best };
        let smaller = parts(&best[start..end]).into_iter().find_map(|part| {
            let tried = format!("{}{part}{}", &best[..start], &best[end..]);
            (tried.len() < best.len() && differs(&tried)).then_some(tried)
        });
        match smaller {
            Some(tried) => best = tried,
            None => at = start + 1,
        }
    }
    best
}

/// The end of the bracket that opens at `start`.
fn closed(text: &str, start: usize) -> Option<usize> {
    let mut open = 0;
    for (at, letter) in text[start..].char_indices() {
        open += depth_of(letter.encode_utf8(&mut [0; 4]));
        if open == 0 {
            return Some(start + at + letter.len_utf8());
        }
    }
    None
}

/// What may take the place of `group`, an expression with its brackets: nothing in them, a value, or a group inside.
fn parts(group: &str) -> Vec<String> {
    let mut out: Vec<String> = ["()", "[]", "0", "(0)", "\"\"", "(\"\")", "[0]"].map(str::to_owned).to_vec();
    let mut at = 1;
    while let Some(start) = group[at..].find(['(', '[']).map(|found| at + found) {
        let Some(end) = closed(group, start) else { break };
        // With the name of the function that is called, if there is one.
        let name =
            group[..start].rfind(|letter: char| !letter.is_alphanumeric() && letter != '.').map_or(0, |at| at + 1);
        out.extend([group[start..end].to_owned(), format!("({})", &group[name..end])]);
        at = end;
    }
    out
}
