//! The names that the code of a program writes, for what joins a program because of them. A comment writes none. The
//! comments of a file are looked for only when what may be one matters, as reading them costs as much as parsing the
//! file.

use std::collections::HashSet;

use crate::File;
use crate::comments::{of, possible, without};

/// Which of `wanted` are words of the code of `files`. One in a text counts.
pub(crate) fn names_in(files: &[File<'_>], wanted: &HashSet<&'static str>) -> HashSet<&'static str> {
    let whole: Vec<HashSet<&'static str>> = files.iter().map(|file| words(file.text, wanted)).collect();
    let mut found = HashSet::new();
    for comments in [|file: &File<'_>| possible(file.text), of] {
        for (file, names) in files.iter().zip(&whole) {
            if !names.is_subset(&found) {
                found.extend(words(&without(file.text, &comments(file)), wanted));
            }
        }
    }
    found
}

/// Whether the code of one of `files` is what `is_in` looks for.
pub(crate) fn is_in_any(files: &[File<'_>], is_in: impl Fn(&str) -> bool) -> bool {
    let mut unsure = Vec::new();
    for file in files {
        match (is_in(file.text), is_in(&without(file.text, &possible(file.text)))) {
            (true, true) => return true,
            (false, false) => {}
            _ => unsure.push(file),
        }
    }
    unsure.into_iter().any(|file| is_in(&without(file.text, &of(file))))
}

/// Which of `wanted` are words of `text`.
fn words(text: &str, wanted: &HashSet<&'static str>) -> HashSet<&'static str> {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    text.split(|c| !is_part(c)).filter_map(|word| wanted.get(word).copied()).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{is_in_any, names_in};
    use crate::File;

    fn files<'a>(texts: &[&'a str]) -> Vec<File<'a>> {
        texts.iter().map(|text| File { name: "main.ts", text }).collect()
    }

    fn found(texts: &[&str]) -> Vec<&'static str> {
        let mut found: Vec<&str> =
            names_in(&files(texts), &HashSet::from(["Headers", "URL", "fetch"])).into_iter().collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn a_name_is_a_whole_word_of_the_code() {
        assert_eq!(found(&["new Headers();", "myURL(URL2, $fetch, fetch_);"]), ["Headers"]);
        assert_eq!(found(&["fetch(`${new URL(a)}`);"]), ["URL", "fetch"]);
    }

    #[test]
    fn a_name_in_a_comment_counts_only_where_the_code_has_it() {
        assert_eq!(found(&["// A URL.\n/* Headers */ const a = 1;"]), [""; 0]);
        assert_eq!(found(&["// A URL.", "URL;"]), ["URL"]);
        assert_eq!(found(&["const a = \"http://a.b\"; URL; // Headers"]), ["URL"]);
    }

    #[test]
    fn what_is_looked_for_is_in_the_code_of_a_file() {
        let is_in = |texts: &[&str]| is_in_any(&files(texts), |text| text.contains(".map"));
        assert!(is_in(&["// .map", "a.map(b);"]));
        assert!(is_in(&["const a = \"http://a.b\"; a.map(b);"]));
        assert!(!is_in(&["// a.map", "/* .map */ a;"]));
    }

    #[test]
    fn what_appears_without_a_comment_is_in_the_code() {
        // The end of the comment is a `/` too, and what is looked for is one after a blank.
        let is_in = |text: &str| text.contains("= /");
        assert!(!is_in_any(&files(&["const a =/* b *// c;"]), is_in));
        assert!(is_in_any(&files(&["const a =/* b */ /c/;"]), |text| text.contains("=  /")));
    }
}
