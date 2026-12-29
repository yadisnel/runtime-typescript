//! Patterns of paths: `*` takes any text inside a part of the path, and a part that is `**` takes any parts, none too.
//! The members of a workspace and the layers of a package are written with them (059 `contracts/api-workspaces.md`).

/// Whether a pattern takes a path. Both have `/`.
#[must_use]
pub fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').filter(|part| !matches!(*part, "" | ".")).collect();
    let path: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    wild(&pattern, &path, |part| *part == "**", |pattern, part| matches_part(pattern, part))
}

/// Whether a part of a pattern takes a part of a path.
#[must_use]
pub fn matches_part(pattern: &str, text: &str) -> bool {
    let (pattern, text): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    wild(&pattern, &text, |c| *c == '*', |a, b| a == b)
}

/// Whether a pattern takes a list, where `is_any` says which pieces of the pattern take any number of pieces. When a
/// piece does not fit, only the last of those takes one more, so the time is that of the two lengths multiplied.
fn wild<P, T>(pattern: &[P], list: &[T], is_any: impl Fn(&P) -> bool, fits: impl Fn(&P, &T) -> bool) -> bool {
    let (mut at, mut done) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while done < list.len() {
        match pattern.get(at) {
            Some(piece) if is_any(piece) => {
                star = Some((at, done));
                at += 1;
            }
            Some(piece) if fits(piece, &list[done]) => {
                at += 1;
                done += 1;
            }
            _ => {
                let Some((any, taken)) = star else { return false };
                star = Some((any, taken + 1));
                at = any + 1;
                done = taken + 1;
            }
        }
    }
    pattern[at..].iter().all(is_any)
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn each_star_takes_what_it_says() {
        for (pattern, path, is_taken) in [
            ("modules/*", "modules/catalog", true),
            ("modules/*", "modules/catalog/src", false),
            ("modules/*", "modules", false),
            ("./modules/cat*/", "modules/catalog", true),
            ("src/domain/**", "src/domain/a/b.ts", true),
            ("src/domain/**", "src/domain", true),
            ("src/domain/**", "src/domains/a.ts", false),
            ("**/*.test.ts", "a.test.ts", true),
            ("**/*.test.ts", "x/y/a.test.ts", true),
            ("**/*.test.ts", "x/y/a.ts", false),
            ("a/**/b/**/c", "a/b/x/b/c", true),
            ("a/**/b/**/c", "a/x/c", false),
            ("a*b*c", "aXbYbZc", true),
            ("a*b*c", "aXbYbZ", false),
            ("", "", true),
            ("", "a", false),
        ] {
            assert_eq!(matches(pattern, path), is_taken, "{pattern} {path}");
        }
    }

    #[test]
    fn a_pattern_with_many_stars_ends_soon() {
        assert!(!matches(&"*a".repeat(200), &"a".repeat(5000).replace("aa", "ab")));
    }
}
