//! crates: rtc-resolve
//! The route of a path: for any patterns and any path, the tree gives the same route and the same values as
//! trying every pattern, each segment static first, then parameter, then catch-all.

use rtc_resolve::route_tree::Tree;

/// The segments of the patterns, by a byte of the input. None is empty: the compiler refuses a pattern with one.
const SEGMENTS: [&str; 8] = ["a", "b", ":x", ":y", "*z", "d", "a%20b", "c"];
const MAX_ROUTES: usize = 32;

/// The values that `pattern` takes from `path`, with the rank of each of its segments.
fn matched(pattern: &[&str], path: &[&str]) -> Option<(Vec<u8>, Vec<String>)> {
    let (mut ranks, mut values) = (Vec::new(), Vec::new());
    for (at, segment) in pattern.iter().enumerate() {
        let given = path.get(at)?;
        if segment.starts_with('*') {
            ranks.push(2);
            values.push(path[at..].join("/"));
            return Some((ranks, values));
        }
        if segment.starts_with(':') {
            if given.is_empty() {
                return None;
            }
            ranks.push(1);
            values.push((*given).to_owned());
        } else if segment == given {
            ranks.push(0);
        } else {
            return None;
        }
    }
    // `/a/` is `/a`, before any catch-all that takes the empty segment.
    match &path[pattern.len()..] {
        [] => Some((ranks, values)),
        [""] => {
            ranks.push(0);
            Some((ranks, values))
        }
        _ => None,
    }
}

/// The segments of a pattern or of a path, as the tree has them.
fn segments(text: &str) -> Vec<&str> {
    if text == "/" { Vec::new() } else { text[1..].split('/').collect() }
}

/// Lines of bytes: each one but the last is a pattern, and the last one is the path.
pub fn fuzz(data: &[u8]) {
    let mut lines: Vec<&[u8]> = data.split(|byte| *byte == b'\n').collect();
    let path = lines.pop().map(String::from_utf8_lossy).unwrap_or_default();
    let path = format!("/{path}");
    let pattern = |line: &&[u8]| {
        let parts: Vec<&str> = line.iter().map(|byte| SEGMENTS[usize::from(*byte) % SEGMENTS.len()]).collect();
        format!("/{}", parts.join("/"))
    };
    let patterns: Vec<String> = lines.iter().take(MAX_ROUTES).map(pattern).collect();
    let found = Tree::new(patterns.iter().map(String::as_str)).find(&path);
    let all = patterns.iter().enumerate().filter_map(|(route, pattern)| {
        let (ranks, values) = matched(&segments(pattern), &segments(&path))?;
        Some((ranks, route, values))
    });
    let expected = all.min();
    assert_eq!(found.map(|found| (found.route, found.values)), expected.map(|(_, route, values)| (route, values)));
}
