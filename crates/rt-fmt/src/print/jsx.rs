//! Elements. Their text keeps its line breaks, which JSX drops with the spaces around them.

use rtc_swc::ast::{
    JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXExpr, JSXExprContainer, JSXFragment,
    JSXOpeningElement,
};
use rtc_swc::common::Spanned;

use crate::doc::{Doc, cat, group, indent};
use crate::print::Printer;
use crate::print::literal::verbatim;
use crate::source::{at, start};

/// What separates two children.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gap {
    /// Text: a line break would add or drop a space.
    None,
    /// A line break means nothing.
    Free,
    /// A space of a text, where a line break is the same.
    Space,
    /// An empty line.
    Blank,
}

/// The spaces JSX drops around a line break.
const fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

impl<'a> Printer<'a> {
    pub fn element(&mut self, element: &'a JSXElement) -> Doc<'a> {
        let opening = self.opening(&element.opening);
        let Some(closing) = &element.closing else { return opening };
        let name = Doc::Text(self.source.slice(closing.name.span()));
        let children = self.children(&element.children);
        let comments = self.in_tag(at(closing.span.hi) - 1);
        enclosed(opening, children, cat(vec![Doc::Text("</"), name, comments, Doc::Text(">")]))
    }

    pub fn fragment(&mut self, fragment: &'a JSXFragment) -> Doc<'a> {
        let open = cat(vec![Doc::Text("<"), self.in_tag(at(fragment.opening.span.hi) - 1), Doc::Text(">")]);
        let children = self.children(&fragment.children);
        let comments = self.in_tag(at(fragment.closing.span.hi) - 1);
        enclosed(open, children, cat(vec![Doc::Text("</"), comments, Doc::Text(">")]))
    }

    /// The comments left before the end of a tag, which has to end after them.
    fn in_tag(&mut self, close: usize) -> Doc<'a> {
        let comments = self.tail(close);
        let end = if comments.breaks() { Doc::Hard } else { Doc::Nil };
        cat(vec![comments, end])
    }

    fn opening(&mut self, opening: &'a JSXOpeningElement) -> Doc<'a> {
        let name = Doc::Text(self.source.slice(opening.name.span()));
        let types = self.type_args(opening.type_args.as_deref());
        let mut attrs = Vec::new();
        for attr in &opening.attrs {
            attrs.extend([Doc::Line, self.lead(start(attr)), self.attr(attr)]);
        }
        let close = at(opening.span.hi) - if opening.self_closing { 2 } else { 1 };
        attrs.push(self.in_tag(close));
        let end = match (opening.self_closing, opening.attrs.is_empty()) {
            (true, _) => cat(vec![Doc::Line, Doc::Text("/>")]),
            (false, true) => Doc::Text(">"),
            (false, false) => cat(vec![Doc::Soft, Doc::Text(">")]),
        };
        group(cat(vec![Doc::Text("<"), name, types, indent(cat(attrs)), end]))
    }

    fn attr(&mut self, attr: &'a JSXAttrOrSpread) -> Doc<'a> {
        let attr = match attr {
            JSXAttrOrSpread::JSXAttr(attr) => attr,
            JSXAttrOrSpread::SpreadElement(spread) => {
                return cat(vec![Doc::Text("{..."), self.expr(&spread.expr), Doc::Text("}")]);
            }
        };
        let name = Doc::Text(self.source.slice(attr.name.span()));
        let Some(value) = &attr.value else { return name };
        let lead = self.lead(start(value));
        let value = match value {
            JSXAttrValue::Str(str) => {
                let raw = self.source.slice(str.span);
                match raw.strip_prefix('\'').and_then(|raw| raw.strip_suffix('\'')) {
                    Some(inner) if !inner.contains('"') => cat(vec![Doc::Text("\""), verbatim(inner), Doc::Text("\"")]),
                    _ => verbatim(raw),
                }
            }
            JSXAttrValue::JSXExprContainer(container) => self.container(container),
            JSXAttrValue::JSXElement(element) => self.element(element),
            JSXAttrValue::JSXFragment(fragment) => self.fragment(fragment),
        };
        cat(vec![name, Doc::Text("="), lead, value])
    }

    fn container(&mut self, container: &'a JSXExprContainer) -> Doc<'a> {
        let close = at(container.span.hi) - 1;
        let inner = match &container.expr {
            JSXExpr::JSXEmptyExpr(_) => {
                let mut parts = Vec::new();
                let mut own_line = false;
                for (comment, _) in self.dangling(close) {
                    if !parts.is_empty() {
                        parts.push(Doc::Hard);
                    }
                    own_line = own_line || matches!(comment, Doc::Text(text) if text.starts_with("//"));
                    parts.push(comment);
                }
                if own_line || parts.len() > 1 {
                    let inner = indent(cat([vec![Doc::Hard], parts].concat()));
                    return cat(vec![Doc::Text("{"), inner, Doc::Hard, Doc::Text("}")]);
                }
                cat(parts)
            }
            JSXExpr::Expr(expr) => {
                let before = self.next;
                let doc = self.expr(expr);
                let doc = cat(vec![doc, self.tail(close)]);
                if self.next > before && doc.breaks()
                    || matches!(expr.as_ref(), rtc_swc::ast::Expr::Bin(_) | rtc_swc::ast::Expr::Cond(_))
                {
                    group(cat(vec![indent(cat(vec![Doc::Soft, doc])), Doc::Soft]))
                } else {
                    doc
                }
            }
        };
        cat(vec![Doc::Text("{"), inner, Doc::Text("}")])
    }

    /// The children of an element, each with what separates it from the one before, and what follows the last.
    fn children(&mut self, children: &'a [JSXElementChild]) -> (Vec<(Gap, Doc<'a>)>, Gap) {
        let mut pieces: Vec<(Gap, Doc<'a>)> = Vec::new();
        let mut gap = Gap::Free;
        for child in children {
            if let JSXElementChild::JSXText(text) = child {
                // What looks like a comment in a text is text.
                self.next = self.source.comments.partition_point(|c| (c.start as usize) < at(text.span.hi));
                gap = text_pieces(self.source.slice(text.span), &mut pieces);
                continue;
            }
            let doc = match child {
                JSXElementChild::JSXExprContainer(container) => self.container(container),
                JSXElementChild::JSXSpreadChild(spread) => {
                    let inner = self.expr(&spread.expr);
                    cat(vec![Doc::Text("{..."), inner, self.tail(at(spread.span.hi) - 1), Doc::Text("}")])
                }
                JSXElementChild::JSXElement(element) => self.element(element),
                JSXElementChild::JSXFragment(fragment) => self.fragment(fragment),
                JSXElementChild::JSXText(_) => Doc::Nil,
            };
            pieces.push((gap, doc));
            gap = Gap::Free;
        }
        (pieces, gap)
    }
}

/// An element: its children between its tags.
fn enclosed<'a>(open: Doc<'a>, (pieces, last): (Vec<(Gap, Doc<'a>)>, Gap), close: Doc<'a>) -> Doc<'a> {
    if pieces.is_empty() {
        return cat(vec![open, close]);
    }
    let break_of = |gap| match gap {
        Gap::None => Doc::Nil,
        Gap::Free => Doc::Soft,
        Gap::Space => group(Doc::Line),
        Gap::Blank => Doc::Blank,
    };
    // Beside a tag, an empty line is dropped, and a line break before or after a word means nothing.
    let beside = |gap, doc: &Doc<'a>| match (gap, doc) {
        (Gap::None, Doc::Text(text)) if text.starts_with(is_blank) || text.ends_with(is_blank) => Doc::Nil,
        (Gap::None | Gap::Blank, _) => Doc::Soft,
        _ => break_of(gap),
    };
    let after = pieces.last().map_or(Doc::Nil, |(_, doc)| beside(last, doc));
    let mut inner = Vec::new();
    for (at, (gap, doc)) in pieces.into_iter().enumerate() {
        inner.extend([if at == 0 { beside(gap, &doc) } else { break_of(gap) }, doc]);
    }
    group(cat(vec![open, indent(cat(inner)), after, close]))
}

/// The words of a text as pieces; gives what separates the last one from what follows.
fn text_pieces<'a>(text: &'a str, pieces: &mut Vec<(Gap, Doc<'a>)>) -> Gap {
    let count = text.split('\n').count();
    let (mut gap, mut empty, mut any) = (Gap::None, 0, false);
    for (at, line) in text.split('\n').enumerate() {
        let line = if at == 0 { line } else { line.trim_start_matches(is_blank) };
        let line = if at + 1 == count { line } else { line.trim_end_matches(is_blank) };
        if line.is_empty() {
            empty += usize::from(at > 0 && at + 1 < count);
            continue;
        }
        if at > 0 {
            gap = match (empty, any) {
                (0, true) => Gap::Space,
                (0, false) => Gap::Free,
                _ => Gap::Blank,
            };
        }
        for word in words(line) {
            pieces.push((gap, Doc::Text(word)));
            gap = Gap::Space;
        }
        (gap, empty, any) = (Gap::None, 0, true);
    }
    let ended = count > 1 && text.ends_with(is_blank) && text.trim_end_matches([' ', '\t']).ends_with('\n');
    match (ended, empty) {
        (true, 0) => Gap::Free,
        (true, _) => Gap::Blank,
        (false, _) => gap,
    }
}

/// The parts of a line of text that a line break may separate: at each space alone between two other characters.
fn words(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let alone = |at: usize| {
        let beside = |at: usize| bytes.get(at).is_some_and(|b| !b.is_ascii_whitespace());
        bytes[at] == b' ' && at > 0 && beside(at - 1) && beside(at + 1)
    };
    let mut words = Vec::new();
    let mut from = 0;
    for at in (0..bytes.len()).filter(|at| alone(*at)) {
        words.push(&line[from..at]);
        from = at + 1;
    }
    words.push(&line[from..]);
    words
}
