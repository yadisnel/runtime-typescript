//! The events of a document as HTML, and those of a text of MDX as JSX.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::characters::address;
use crate::{Align, Event, Options, Tag, Tags, highlight};

/// `text` for the inside of an element or of an attribute.
#[must_use]
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// The `id` of a heading with this text, as GitHub gives it.
///
/// ```
/// assert_eq!(rtc_content::slug("¿Qué hay, `rt`?"), "qué-hay-rt");
/// ```
#[must_use]
pub fn slug(text: &str) -> String {
    let kept = text.trim().chars().filter_map(|c| match c {
        ' ' => Some('-'),
        '-' | '_' => Some(c),
        _ => c.is_alphanumeric().then_some(c),
    });
    kept.flat_map(char::to_lowercase).collect()
}

/// The HTML of some events.
#[must_use]
pub fn to_html(events: &[Event], options: Options) -> String {
    let mut writer = Writer::new(events, options, None);
    writer.write_all();
    writer.out
}

/// The elements that components of a folder write.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Overrides<'o> {
    /// The object that has the components.
    pub object: &'o str,
    /// The names of the elements.
    pub names: &'o [String],
}

/// The JSX of some events, and the lines of it, from 0, that begin with code of the text, each with its line there.
pub(crate) fn to_jsx(events: &[Event], options: Options, overrides: Overrides<'_>) -> (String, Vec<(usize, usize)>) {
    let mut writer = Writer::new(events, options, Some(overrides));
    writer.write_all();
    (writer.out, writer.marks)
}

/// `text` as a literal of the code.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::new();
    // Only a number may have no JSON.
    let _ = rt_json_core::write_into(&rt_json_core::Value::String(text.to_owned()), &mut out);
    out
}

struct Writer<'e> {
    events: &'e [Event],
    options: Options,
    out: String,
    /// How many images what is written is the text of.
    images: usize,
    /// How many headings have had each `id`.
    slugs: HashMap<String, usize>,
    /// The footnotes that are written.
    notes: usize,
    /// What is written is JSX.
    jsx: Option<Overrides<'e>>,
    marks: Vec<(usize, usize)>,
}

/// The text of some events, without their tags.
fn plain(events: &[Event]) -> String {
    let text = events.iter().map(|event| match event {
        Event::Text(text) | Event::Code(text) => text.as_str(),
        Event::SoftBreak | Event::HardBreak => " ",
        _ => "",
    });
    text.collect()
}

impl<'e> Writer<'e> {
    fn new(events: &'e [Event], options: Options, jsx: Option<Overrides<'e>>) -> Self {
        let slugs = HashMap::new();
        Self { events, options, out: String::new(), images: 0, slugs, notes: 0, jsx, marks: Vec::new() }
    }

    fn write_all(&mut self) {
        for (at, event) in self.events.iter().enumerate() {
            self.write(at, event);
        }
    }

    /// Writes text of the document.
    fn text(&mut self, text: &str) {
        let shown = if self.jsx.is_some() { format!("{{{}}}", quoted(text)) } else { escaped(text) };
        self.out.push_str(&shown);
    }

    /// Writes a text with the colours of its language, if it is in a block of code that says one that is known.
    fn coloured(&mut self, at: usize, text: &str) {
        let before = at.checked_sub(1).map(|before| &self.events[before]);
        let info = if let Some(Event::Start(Tag::Code(info))) = before { info.as_str() } else { "" };
        let language = info.split_whitespace().next().unwrap_or_default();
        let Some(pieces) = highlight::pieces(language, text) else {
            self.text(text);
            return;
        };
        for piece in pieces {
            if piece.class.is_empty() {
                self.text(&text[piece.range]);
                continue;
            }
            self.put(&format!("<span class=\"{}\">", piece.class));
            self.text(&text[piece.range]);
            self.put("</span>");
        }
    }

    /// Writes a piece of code of the text, which starts at a line.
    fn code(&mut self, code: &str, line: usize) {
        // What goes before it in its line is not of the text.
        self.marks.push((self.out.matches('\n').count(), line));
        self.out.push_str(code);
    }

    /// The name of the element that writes `name`.
    fn element(&self, name: &str) -> String {
        let is_own = |jsx: &Overrides<'_>| jsx.names.iter().any(|own| own == name);
        self.jsx.filter(is_own).map_or_else(|| name.to_owned(), |jsx| format!("{}.{name}", jsx.object))
    }

    /// Writes some markup, with the names that its elements have.
    fn put(&mut self, markup: &str) {
        for piece in markup.split_inclusive('<') {
            let start = usize::from(piece.starts_with('/'));
            let end = piece.find(|c: char| !c.is_ascii_alphanumeric() && c != '/').unwrap_or(piece.len());
            if self.out.ends_with('<') && end > start {
                let name = self.element(&piece[start..end]);
                self.out.push_str(&piece[..start]);
                self.out.push_str(&name);
                self.out.push_str(&piece[end..]);
            } else {
                self.out.push_str(piece);
            }
        }
    }

    /// Goes to a new line, if the last one has something.
    fn line(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    /// Writes a tag that has a line of its own.
    fn alone(&mut self, tag: &str) {
        self.line();
        self.put(tag);
        self.out.push('\n');
    }

    fn write(&mut self, at: usize, event: &Event) {
        if self.images > 0 {
            self.write_in_image(event);
            return;
        }
        match event {
            Event::Start(tag) => self.start(at, tag),
            Event::End(tag) => self.end(at, tag),
            Event::Text(text) if self.options.colours => self.coloured(at, text),
            Event::Text(text) => self.text(text),
            Event::Code(code) => {
                self.put("<code>");
                self.text(code);
                self.put("</code>");
            }
            Event::Html(html) => self.html(html),
            Event::SoftBreak if self.jsx.is_some() => self.text("\n"),
            Event::SoftBreak => self.out.push('\n'),
            Event::HardBreak => self.put("<br />\n"),
            Event::Rule => self.alone("<hr />"),
            Event::Task(is_done) => {
                // The value of these attributes is a boolean in JSX.
                let value = if self.jsx.is_some() { "" } else { "=\"\"" };
                let checked = if *is_done { format!("checked{value} ") } else { String::new() };
                self.put(&format!("<input type=\"checkbox\" {checked}disabled{value} />"));
            }
            Event::Reference { number, label, nth } => {
                let (id, nth) = (address(label), nth_suffix(*nth));
                let link = format!("<a href=\"#fn-{id}\" id=\"fnref-{id}{nth}\" data-footnote-ref>{number}</a>");
                self.put(&format!("<sup class=\"footnote-ref\">{link}</sup>"));
            }
            Event::Expression { text, line } | Event::Jsx { text, line, .. } => self.code(text, *line),
            // The imports and the exports go before the content.
            Event::Module { .. } | Event::Wrong { .. } => {}
        }
    }

    /// An image has its text in an attribute, without tags.
    fn write_in_image(&mut self, event: &Event) {
        match event {
            Event::Start(Tag::Image { .. }) => self.images += 1,
            Event::End(Tag::Image { title, .. }) => {
                self.images -= 1;
                if self.images == 0 {
                    self.out.push('"');
                    self.title(title.as_deref());
                    self.out.push_str(" />");
                }
            }
            Event::Text(text) | Event::Code(text) => self.out.push_str(&escaped(text)),
            Event::SoftBreak | Event::HardBreak => self.out.push('\n'),
            _ => {}
        }
    }

    fn html(&mut self, html: &str) {
        let is_block = html.ends_with('\n');
        if is_block {
            self.line();
        }
        if self.options.tags == Tags::Html {
            self.out.push_str(html);
        } else if is_block {
            let _ = writeln!(self.out, "<p>{}</p>", escaped(html.trim_end()));
        } else {
            self.out.push_str(&escaped(html));
        }
    }

    fn title(&mut self, title: Option<&str>) {
        if let Some(title) = title {
            let _ = write!(self.out, " title=\"{}\"", escaped(title));
        }
    }

    fn start(&mut self, at: usize, tag: &Tag) {
        match tag {
            Tag::Paragraph => self.open("<p>"),
            Tag::Heading(level) => {
                let id = self.heading_id(at);
                self.open(&format!("<h{level}{id}>"));
            }
            Tag::Quote => self.alone("<blockquote>"),
            Tag::List(None) => self.alone("<ul>"),
            Tag::List(Some(1)) => self.alone("<ol>"),
            Tag::List(Some(first)) => self.alone(&format!("<ol start=\"{first}\">")),
            Tag::Item => self.open("<li>"),
            Tag::Code(info) => {
                let language = info.split_whitespace().next().map(escaped);
                let class = language.map(|name| format!(" class=\"language-{name}\"")).unwrap_or_default();
                self.open(&format!("<pre><code{class}>"));
            }
            Tag::Table => self.alone("<table>"),
            Tag::TableHead => self.alone("<thead>"),
            Tag::TableBody => self.alone("<tbody>"),
            Tag::Row => self.alone("<tr>"),
            Tag::Cell(is_head, align) => {
                let align = side(*align, self.jsx.is_some());
                self.open(&format!("<{}{align}>", cell(*is_head)));
            }
            Tag::Emphasis => self.put("<em>"),
            Tag::Strong => self.put("<strong>"),
            Tag::Strikethrough => self.put("<del>"),
            Tag::Link { href, title } => {
                self.put(&format!("<a href=\"{}\"", escaped(href)));
                self.title(title.as_deref());
                self.out.push('>');
            }
            Tag::Image { src, .. } => {
                self.put(&format!("<img src=\"{}\" alt=\"", escaped(src)));
                self.images = 1;
            }
            Tag::Footnotes => self.alone("<section class=\"footnotes\" data-footnotes>\n<ol>"),
            Tag::Footnote(label, _) => {
                self.notes += 1;
                self.alone(&format!("<li id=\"fn-{}\">", address(label)));
            }
        }
    }

    fn open(&mut self, tag: &str) {
        self.line();
        self.put(tag);
    }

    fn close(&mut self, tag: &str) {
        self.put(tag);
        self.out.push('\n');
    }

    fn end(&mut self, at: usize, tag: &Tag) {
        match tag {
            Tag::Paragraph => {
                if let Some(Event::End(Tag::Footnote(label, times))) = self.events.get(at + 1) {
                    self.out.push(' ');
                    self.back(label, *times);
                }
                self.close("</p>");
            }
            Tag::Heading(level) => self.close(&format!("</h{level}>")),
            Tag::Quote => self.alone("</blockquote>"),
            Tag::List(first) => self.alone(if first.is_some() { "</ol>" } else { "</ul>" }),
            Tag::Item => self.close("</li>"),
            Tag::Code(_) => self.close("</code></pre>"),
            Tag::Table => self.alone("</table>"),
            Tag::TableHead => self.alone("</thead>"),
            Tag::TableBody => self.alone("</tbody>"),
            Tag::Row => self.alone("</tr>"),
            Tag::Cell(is_head, _) => self.close(&format!("</{}>", cell(*is_head))),
            Tag::Emphasis => self.put("</em>"),
            Tag::Strong => self.put("</strong>"),
            Tag::Strikethrough => self.put("</del>"),
            Tag::Link { .. } => self.put("</a>"),
            Tag::Image { .. } => {}
            Tag::Footnotes => self.alone("</ol>\n</section>"),
            Tag::Footnote(label, times) => {
                let is_said = at > 0 && self.events[at - 1] == Event::End(Tag::Paragraph);
                if !is_said {
                    self.back(label, *times);
                }
                self.alone("</li>");
            }
        }
    }

    /// The links from a footnote to its references.
    fn back(&mut self, label: &str, times: usize) {
        let (id, number) = (address(label), self.notes);
        let one = |nth: usize| {
            let suffix = nth_suffix(nth);
            let said = if nth > 1 { format!("<sup class=\"footnote-ref\">{nth}</sup>") } else { String::new() };
            let place = format!(
                "data-footnote-backref-idx=\"{number}{suffix}\" aria-label=\"Back to reference {number}{suffix}\""
            );
            format!(
                "<a href=\"#fnref-{id}{suffix}\" class=\"footnote-backref\" data-footnote-backref {place}>↩{said}</a>"
            )
        };
        let links: Vec<String> = (1..=times).map(one).collect();
        self.put(&links.join(" "));
    }

    /// The `id` of the heading that starts at a place, as an attribute.
    fn heading_id(&mut self, at: usize) -> String {
        if !self.options.heading_ids {
            return String::new();
        }
        let rest = &self.events[at..];
        let end = rest.iter().position(|event| matches!(event, Event::End(Tag::Heading(_)))).unwrap_or(rest.len());
        let slug = slug(&plain(&rest[..end]));
        let times = self.slugs.entry(slug.clone()).or_default();
        let suffix = if *times == 0 { String::new() } else { format!("-{times}") };
        *times += 1;
        format!(" id=\"{}\"", escaped(&format!("{slug}{suffix}")))
    }
}

/// The attribute of a cell that says where its text is.
fn side(align: Align, is_jsx: bool) -> String {
    let side = match align {
        Align::Usual => return String::new(),
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
    };
    if is_jsx { format!(" style=\"text-align: {side}\"") } else { format!(" align=\"{side}\"") }
}

fn cell(is_head: bool) -> &'static str {
    if is_head { "th" } else { "td" }
}

/// What the `id` of a reference to a footnote ends with, after the first one.
fn nth_suffix(nth: usize) -> String {
    if nth > 1 { format!("-{nth}") } else { String::new() }
}
