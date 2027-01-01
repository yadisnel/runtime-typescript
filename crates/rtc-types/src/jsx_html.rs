//! What the HTML standard says of the names and the texts of JSX: which elements have no end tag, how an attribute is
//! written, and what of the text between two tags is part of it.

/// The elements without content nor end tag.
const VOID: [&str; 14] =
    ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
/// The elements whose text the parser reads as it is.
const RAW: [&str; 2] = ["script", "style"];
/// The elements whose content is text, without elements nor comments, as the ones whose text is read as it is.
const TEXT: [&str; 2] = ["textarea", "title"];
/// The elements whose first line break the parser drops.
const DROPS_LINE_BREAK: [&str; 3] = ["pre", "textarea", "listing"];
/// The attributes that hold a URL, and those with which an animation of SVG changes one.
const URLS: [&str; 14] = [
    "href",
    "src",
    "action",
    "formaction",
    "poster",
    "data",
    "cite",
    "background",
    "ping",
    "xlink:href",
    "by",
    "from",
    "to",
    "values",
];
/// The attributes whose `true` and `false` are texts.
const TRUTHS: [&str; 3] = ["contenteditable", "draggable", "spellcheck"];

/// How the value of an attribute is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// `true` is the name alone, and `false`, `null` and `undefined` leave it out.
    Plain,
    /// `true` and `false` are texts.
    Truth,
    /// A URL, which may not run a program.
    Url,
    /// The list of the URLs of an image.
    Urls,
    /// A text or an object of properties.
    Style,
    /// A handler of the browser, which a server never writes.
    Handler,
}

/// Whether the element `tag` has no content nor end tag.
#[must_use]
pub fn is_void(tag: &str) -> bool {
    VOID.contains(&tag)
}

/// Whether the parser reads the text of the element `tag` as it is.
#[must_use]
pub fn is_raw(tag: &str) -> bool {
    RAW.contains(&tag)
}

/// Whether the element `tag` holds only text: a comment inside would be a part of it.
#[must_use]
pub fn holds_text(tag: &str) -> bool {
    is_raw(tag) || TEXT.contains(&tag)
}

pub(crate) fn drops_line_break(tag: &str) -> bool {
    DROPS_LINE_BREAK.contains(&tag)
}

/// The name of an attribute in HTML. Only the elements of SVG have names with capitals.
#[must_use]
pub fn attribute(prop: &str) -> String {
    match prop {
        "className" => "class".to_owned(),
        "htmlFor" => "for".to_owned(),
        "httpEquiv" => "http-equiv".to_owned(),
        "accessKey" | "formEncType" | "formMethod" | "formNoValidate" | "formTarget" | "isMap" | "useMap"
        | "srcLang" | "noModule" | "tabIndex" | "readOnly" | "maxLength" | "minLength" | "autoComplete"
        | "autoFocus" | "autoPlay" | "colSpan" | "rowSpan" | "crossOrigin" | "dateTime" | "encType" | "formAction"
        | "contentEditable" | "spellCheck" | "srcSet" | "noValidate" | "playsInline" | "fetchPriority"
        | "referrerPolicy" | "inputMode" | "enterKeyHint" | "allowFullScreen" => prop.to_ascii_lowercase(),
        _ => prop.to_owned(),
    }
}

/// How the attribute that `prop` gives is written.
#[must_use]
pub fn written(prop: &str) -> Written {
    if prop.strip_prefix("on").is_some_and(|event| event.starts_with(|c: char| c.is_ascii_uppercase())) {
        return Written::Handler;
    }
    let name = attribute(prop);
    match name.as_str() {
        "style" => Written::Style,
        "srcset" => Written::Urls,
        name if URLS.contains(&name) => Written::Url,
        name if TRUTHS.contains(&name) || name.starts_with("aria-") || name.starts_with("data-") => Written::Truth,
        _ => Written::Plain,
    }
}

pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\r', "&#13;")
}

pub(crate) fn escaped_value(text: &str) -> String {
    escaped(text).replace('"', "&quot;")
}

/// The part of a text of JSX that is shown: each line without the spaces that its place in the code gives it, and the
/// lines with something joined by a space.
#[must_use]
pub fn shown(text: &str) -> String {
    let lines: Vec<&str> = text.split(['\n', '\r']).collect();
    let last = lines.len() - 1;
    let is_space = |c: char| c == ' ' || c == '\t';
    let trimmed = lines.iter().enumerate().map(|(at, line)| {
        let line = if at == 0 { line } else { line.trim_start_matches(is_space) };
        if at == last { line } else { line.trim_end_matches(is_space) }
    });
    trimmed.filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_between_two_tags_loses_the_spaces_of_the_code() {
        for (text, expected) in [
            ("Hello ", "Hello "),
            ("\n  Hello\n  world  \n", "Hello world"),
            ("a\n\n\n   b", "a b"),
            (" \n ", ""),
            (" ", " "),
            ("\u{a0}\n\u{a0}", "\u{a0} \u{a0}"),
        ] {
            assert_eq!(shown(text), expected, "{text:?}");
        }
    }

    #[test]
    fn the_name_of_a_prop_says_how_its_attribute_is_written() {
        for (prop, name, how) in [
            ("className", "class", Written::Plain),
            ("href", "href", Written::Url),
            ("formAction", "formaction", Written::Url),
            ("srcSet", "srcset", Written::Urls),
            ("httpEquiv", "http-equiv", Written::Plain),
            ("values", "values", Written::Url),
            ("aria-hidden", "aria-hidden", Written::Truth),
            ("contentEditable", "contenteditable", Written::Truth),
            ("viewBox", "viewBox", Written::Plain),
            ("style", "style", Written::Style),
            ("one", "one", Written::Plain),
        ] {
            assert_eq!((attribute(prop).as_str(), written(prop)), (name, how), "{prop}");
        }
        assert_eq!(written("onClick"), Written::Handler);
    }

    #[test]
    fn a_text_and_a_value_cannot_end_where_they_are() {
        assert_eq!(escaped("<a href=\"&\">"), "&lt;a href=\"&amp;\"&gt;");
        assert_eq!(escaped("a\r\nb"), "a&#13;\nb");
        assert_eq!(escaped_value("\"><b>"), "&quot;&gt;&lt;b&gt;");
    }
}
