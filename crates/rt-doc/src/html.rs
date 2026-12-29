//! The documentation as static pages (062 FR-004): one for each module, and the first one with all of them.

use rtc_content::{Options, escaped, parse, to_html};
use std::fmt::Write as _;

use crate::comment::Comment;
use crate::package::{Item, ModuleDoc, Package};
use crate::page::{Around, Pages, link, whole};
use crate::search;

const STYLE: &str = include_str!("style.css");
/// What a comment writes to link a name.
const LINK: &str = "{@link ";

/// The files of the documentation, by their names.
#[must_use]
pub fn pages(package: &Package) -> Vec<(String, String)> {
    let pages = Pages::of(package);
    let mut files = vec![
        ("index.html".to_owned(), index(package, &pages)),
        ("style.css".to_owned(), STYLE.to_owned()),
        ("search.js".to_owned(), search::script(package, &pages)),
    ];
    files.extend(package.modules.iter().map(|module| {
        let main = of_module(Around { package, pages: &pages, module });
        let page = whole(package, &pages, (&module.name, Some(&module.name)), &main);
        (pages.file(&module.name).to_owned(), page)
    }));
    files
}

/// Text in Markdown as HTML. Its headings have no `id`, which could be that of a symbol.
fn markdown(text: &str) -> String {
    let options = Options { heading_ids: false, ..Options::default() };
    to_html(&parse(text, options), options)
}

fn index(package: &Package, pages: &Pages) -> String {
    let title = if package.name.is_empty() { "Documentation" } else { &package.name };
    let version = if package.version.is_empty() {
        String::new()
    } else {
        format!(" <span class=\"kind\">{}</span>", escaped(&package.version))
    };
    let mut main =
        format!("<h1>{}{version}</h1>\n{}<ul class=\"names\">\n", escaped(title), markdown(&package.description));
    for module in &package.modules {
        let link = link(pages.file(&module.name), &escaped(&module.name));
        let said = escaped(&Comment::of(&module.text).summary());
        let _ = writeln!(main, "<li>{link}<span>{said}</span></li>");
    }
    main.push_str("</ul>\n");
    whole(package, pages, (title, None), &main)
}

fn of_module(around: Around<'_>) -> String {
    let ModuleDoc { name, text, items, .. } = around.module;
    let mut main = format!("<h1>{}</h1>\n{}<ul class=\"names\">\n", escaped(name), around.markdown(text));
    for item in items {
        let link = link(&format!("#{}", item.name), &escaped(&item.name));
        let said = escaped(&item.comment.summary());
        let _ = writeln!(main, "<li>{link}{}<span>{said}</span></li>", kind(item));
    }
    main.push_str("</ul>\n");
    for item in items {
        main.push_str(&around.item(item, 2));
    }
    main
}

fn kind(item: &Item) -> String {
    item.kind().map_or_else(String::new, |kind| format!("<small class=\"kind\">{kind}</small>"))
}

impl Around<'_> {
    /// Markdown with the names that `{@link …}` has as links.
    fn markdown(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once(LINK) {
            let Some((inside, next)) = after.split_once('}') else { break };
            let (name, shown) = inside.trim().split_once(['|', ' ']).unwrap_or((inside.trim(), ""));
            let shown = if shown.trim().is_empty() { format!("`{name}`") } else { shown.trim().to_owned() };
            let place = if name.contains("://") { Some(name.to_owned()) } else { self.place(name) };
            out.push_str(before);
            out.push_str(&place.map_or_else(|| shown.clone(), |place| format!("[{shown}](<{place}>)")));
            rest = next;
        }
        markdown(&(out + rest))
    }

    /// An item, with a heading of a level; its members have the next one.
    fn item(&self, item: &Item, level: u8) -> String {
        let (class, own) = if level == 2 { ("item", item.name.as_str()) } else { ("member", item.own_name()) };
        let mut out = format!(
            "<section class=\"{class}\" id=\"{}\">\n<h{level}>{}{}</h{level}>\n<pre><code>{}</code></pre>\n",
            escaped(&item.name),
            escaped(own),
            kind(item),
            self.signature(&item.signature, own),
        );
        if let Some(from) = &item.from {
            let has_page = self.package.modules.iter().any(|module| module.name == *from);
            let shown = escaped(from);
            let place = format!("{}#{}", self.pages.file(from), item.name);
            let shown = if has_page { link(&place, &shown) } else { format!("<code>{shown}</code>") };
            let _ = writeln!(out, "<p>Its documentation is in {shown}.</p>");
        } else {
            out.push_str(&self.comment(&item.comment));
            out.extend(item.members.iter().map(|member| self.item(member, level + 1)));
        }
        out + "</section>\n"
    }

    fn comment(&self, comment: &Comment) -> String {
        let mut out = String::new();
        if let Some(why) = &comment.deprecated {
            let _ = writeln!(out, "<div class=\"old\"><strong>Deprecated</strong>{}</div>", self.markdown(why));
        }
        out.push_str(&self.markdown(&comment.text));
        out.push_str(&self.terms("Parameters", comment.params.iter().map(|(name, said)| (Some(name.as_str()), said))));
        out.push_str(&self.terms("Returns", comment.returns.iter().map(|said| (None, said))));
        out.push_str(&self.terms("Throws", comment.throws.iter().map(|(class, said)| (class.as_deref(), said))));
        for (tag, said) in &comment.others {
            out.push_str(&self.markdown(&format!("`@{tag}` {said}")));
        }
        for code in &comment.examples {
            let _ = writeln!(out, "<h4>Example</h4>\n<pre><code>{}</code></pre>", escaped(code));
        }
        out
    }

    fn terms<'a>(&self, title: &str, all: impl Iterator<Item = (Option<&'a str>, &'a String)>) -> String {
        let one = |(name, said): (Option<&str>, &String)| {
            let name =
                name.map_or_else(String::new, |name| format!("<dt><code>{}</code></dt>", self.signature(name, "")));
            format!("{name}<dd>{}</dd>\n", self.markdown(said))
        };
        let all: String = all.map(one).collect();
        if all.is_empty() { all } else { format!("<h4>{title}</h4>\n<dl>\n{all}</dl>\n") }
    }
}
