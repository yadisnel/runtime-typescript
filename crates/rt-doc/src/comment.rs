//! A comment of the documentation (062, `doc comments`): its text in Markdown and what each tag of `TSDoc` says.

/// What a comment says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comment {
    /// The text before the tags, in Markdown.
    pub text: String,
    /// What each parameter is, by its name.
    pub params: Vec<(String, String)>,
    /// What it gives.
    pub returns: Option<String>,
    /// The errors that it throws, each with its class when the comment gives it.
    pub throws: Vec<(Option<String>, String)>,
    /// The code of each example.
    pub examples: Vec<String>,
    /// Why it is no longer used.
    pub deprecated: Option<String>,
    /// The tags that `TSDoc` does not have, with what they say.
    pub others: Vec<(String, String)>,
}

/// The tags whose text goes on with that of the comment.
const OF_TEXT: [&str; 2] = ["remarks", "see"];
/// The tags without anything to say in the documentation.
const SILENT: [&str; 6] = ["public", "packageDocumentation", "module", "readonly", "override", "sealed"];
const FENCE: &str = "```";

impl Comment {
    /// What a comment says, without its asterisks.
    ///
    /// ```
    /// use rt_doc::comment::Comment;
    ///
    /// let comment = Comment::of("Half of a number.\n@param n the number\n@example\n```ts\nhalf(4);\n```");
    /// assert_eq!(comment.text, "Half of a number.");
    /// assert_eq!(comment.params, [("n".to_owned(), "the number".to_owned())]);
    /// assert_eq!(comment.examples, ["half(4);"]);
    /// ```
    #[must_use]
    pub fn of(said: &str) -> Self {
        let mut comment = Self::default();
        for (tag, text) in parts(said) {
            comment.add(tag, text.trim());
        }
        comment
    }

    fn add(&mut self, tag: Option<&str>, text: &str) {
        let Some(tag) = tag else {
            text.clone_into(&mut self.text);
            return;
        };
        match tag {
            "param" | "typeParam" => {
                let (name, said) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
                self.params.push((name.to_owned(), without_dash(said)));
            }
            "returns" | "return" => self.returns = Some(text.to_owned()),
            "throws" => {
                let typed = text.strip_prefix('{').and_then(|rest| rest.split_once('}'));
                let (class, said) = typed.map_or((None, text), |(class, said)| (Some(class.trim().to_owned()), said));
                self.throws.push((class, without_dash(said)));
            }
            "example" => self.examples.push(code(text)),
            "deprecated" => self.deprecated = Some(text.to_owned()),
            _ if OF_TEXT.contains(&tag) => self.add_text(text),
            _ if SILENT.contains(&tag) => {}
            _ => self.others.push((tag.to_owned(), text.to_owned())),
        }
    }

    fn add_text(&mut self, text: &str) {
        let gap = if self.text.is_empty() || text.is_empty() { "" } else { "\n\n" };
        self.text.push_str(gap);
        self.text.push_str(text);
    }

    /// The first sentence of the text, in one line.
    #[must_use]
    pub fn summary(&self) -> String {
        let paragraph = self.text.split("\n\n").next().unwrap_or_default();
        let line = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
        let end = line.match_indices(". ").map(|(at, _)| at + 1).find(|end| !line[..*end].ends_with("e.g."));
        line[..end.unwrap_or(line.len())].to_owned()
    }
}

fn without_dash(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix("- ").unwrap_or(text).trim().to_owned()
}

/// The parts of a comment, each with its tag; the first one has none. A line of code starts no part.
fn parts(said: &str) -> Vec<(Option<&str>, String)> {
    let mut parts = vec![(None, String::new())];
    let mut is_code = false;
    for line in said.lines() {
        is_code ^= line.trim_start().starts_with(FENCE);
        let tagged = line.strip_prefix('@').filter(|_| !is_code);
        let length = tagged.map_or(0, |rest| rest.find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len()));
        let text = match tagged {
            Some(rest) if length > 0 => {
                parts.push((Some(&rest[..length]), String::new()));
                &rest[length..]
            }
            _ => line,
        };
        if let Some((_, part)) = parts.last_mut() {
            part.push_str(text);
            part.push('\n');
        }
    }
    parts
}

/// The code of an example: what its fences have, or all of it when it has none.
fn code(text: &str) -> String {
    if !text.contains(FENCE) {
        return text.trim().to_owned();
    }
    let mut is_code = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with(FENCE) {
            is_code = !is_code;
        } else if is_code {
            lines.push(line);
        }
    }
    lines.join("\n").trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::Comment;

    #[test]
    fn each_tag_says_its_part_and_one_that_is_not_known_is_kept() {
        let said = "Reads a user. It asks the cache first.\n\nMore\ntext.\n@param id - its number\n\
                    @returns the user\n@throws {NotFound} when there is none\n@throws at night\n@remarks Slow.\n\
                    @wrong thing\n@deprecated use `load`";
        let comment = Comment::of(said);
        assert_eq!(comment.summary(), "Reads a user.");
        assert_eq!(comment.text, "Reads a user. It asks the cache first.\n\nMore\ntext.\n\nSlow.");
        assert_eq!(comment.params, [("id".to_owned(), "its number".to_owned())]);
        assert_eq!(comment.returns.as_deref(), Some("the user"));
        let throws = [(Some("NotFound".to_owned()), "when there is none".to_owned()), (None, "at night".to_owned())];
        assert_eq!(comment.throws, throws);
        assert_eq!(comment.others, [("wrong".to_owned(), "thing".to_owned())]);
        assert_eq!(comment.deprecated.as_deref(), Some("use `load`"));
    }

    #[test]
    fn a_line_of_code_that_starts_with_an_at_is_no_tag() {
        let comment = Comment::of("Text.\n@example\n```ts\n@decorated\nclass A {}\n```\n@example\nplain(1);");
        assert_eq!(comment.examples, ["@decorated\nclass A {}", "plain(1);"]);
    }
}
