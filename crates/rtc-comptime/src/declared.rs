//! What the patterns of `[comptime] read` declare (015 FR-004, `contracts/comptime-config.md`). A path has `/` between its
//! names and starts at the folder of the `rt.toml` of the patterns.

/// The name of a pattern that stands for any number of folders.
const ANY_FOLDERS: &str = "**";

/// The names of `path`, without the `.` ones; none when it leaves its folder or starts at the root of the system.
#[must_use]
pub fn names(path: &str) -> Option<Vec<&str>> {
    if path.starts_with('/') || path.contains('\0') {
        return None;
    }
    let names: Vec<&str> = path.split('/').filter(|name| !matches!(*name, "" | ".")).collect();
    (!names.contains(&"..")).then_some(names)
}

/// Whether one of `patterns` declares the file at `path`.
#[must_use]
pub fn is_declared(patterns: &[String], path: &str) -> bool {
    let Some(path) = names(path) else { return false };
    patterns.iter().filter_map(|pattern| names(pattern)).any(|pattern| !path.is_empty() && matches(&pattern, &path))
}

/// Whether the names in the folder at `path` can be known: one of `patterns` declares it or something in it.
#[must_use]
pub fn is_listed(patterns: &[String], path: &str) -> bool {
    let Some(path) = names(path) else { return false };
    patterns.iter().filter_map(|pattern| names(pattern)).any(|pattern| leads(&pattern, &path))
}

/// Whether `path` has a name for each one of `pattern`.
fn matches(pattern: &[&str], path: &[&str]) -> bool {
    match (pattern.split_first(), path.split_first()) {
        (None, first) => first.is_none(),
        (Some((&ANY_FOLDERS, rest)), first) => {
            matches(rest, path) || first.is_some_and(|(name, below)| !is_hidden(name) && matches(pattern, below))
        }
        (Some((of_name, rest)), Some((name, below))) => is_name(of_name, name) && matches(rest, below),
        (Some(_), None) => false,
    }
}

/// Whether `pattern` matches the folder `path` or a path in it.
fn leads(pattern: &[&str], path: &[&str]) -> bool {
    match (pattern.split_first(), path.split_first()) {
        (_, None) => !pattern.is_empty(),
        (None, Some(_)) => false,
        (Some((&ANY_FOLDERS, rest)), Some((name, below))) => {
            leads(rest, path) || !is_hidden(name) && leads(pattern, below)
        }
        (Some((of_name, rest)), Some((name, below))) => {
            is_name(of_name, name) && (leads(rest, below) || rest.is_empty() && below.is_empty())
        }
    }
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Whether the name `name` is one of those of `pattern`.
fn is_name(pattern: &str, name: &str) -> bool {
    if is_hidden(name) && !is_hidden(pattern) {
        return false;
    }
    let (pattern, name): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    let (mut at, mut place) = (0, 0);
    // The last `*`, with the place of the name where what follows it is tried.
    let mut star: Option<(usize, usize)> = None;
    while place < name.len() {
        match pattern.get(at) {
            Some('*') => {
                star = Some((at, place));
                at += 1;
            }
            Some(one) if *one == '?' || *one == name[place] => (at, place) = (at + 1, place + 1),
            _ => {
                let Some((star_at, tried)) = star else { return false };
                star = Some((star_at, tried + 1));
                (at, place) = (star_at + 1, tried + 1);
            }
        }
    }
    pattern[at..].iter().all(|one| *one == '*')
}
