//! Literals, names and templates.

use rtc_swc::ast::{Expr, Ident, Lit, Str, TplElement, TsType};
use rtc_swc::common::{Span, Spanned};

use crate::doc::{Doc, cat};
use crate::print::Printer;
use crate::render::render;
use crate::source::{at, end, start};

/// The part of a template between its texts.
#[derive(Clone, Copy)]
pub enum Hole<'a> {
    Expr(&'a Expr),
    Type(&'a TsType),
}

impl<'a> Printer<'a> {
    pub fn lit(&mut self, lit: &'a Lit) -> Doc<'a> {
        match lit {
            Lit::Str(str) => self.string(str),
            // Numbers, big integers, expressions and the words keep the way they are written.
            other => Doc::Text(self.source.slice(other.span())),
        }
    }

    /// A string between double quotes.
    pub fn string(&self, str: &Str) -> Doc<'a> {
        let raw = self.source.slice(str.span);
        let Some(inner) = raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) else {
            return if raw.contains('\n') { Doc::Verbatim(raw.into()) } else { Doc::Text(raw) };
        };
        let mut text = String::with_capacity(raw.len());
        text.push('"');
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => text.push_str("\\\""),
                '\\' => match chars.next() {
                    Some('\'') => text.push('\''),
                    Some(escaped) => text.extend(['\\', escaped]),
                    None => text.push('\\'),
                },
                other => text.push(other),
            }
        }
        text.push('"');
        if text.contains('\n') { Doc::Verbatim(text.into()) } else { Doc::Owned(text.into()) }
    }

    /// A name, with the escapes it is written with.
    pub fn ident(&self, ident: &'a Ident) -> Doc<'a> {
        self.name(ident.span, &ident.sym)
    }

    pub fn name(&self, span: Span, name: &'a str) -> Doc<'a> {
        let written = self.source.slice(span);
        let word = written.split(|c: char| c.is_whitespace() || "?!:/".contains(c)).next().unwrap_or_default();
        if word.contains('\\') { Doc::Text(word) } else { Doc::Text(name) }
    }

    /// A template: its texts as they are, and between them what is written on one line or, when it takes more, as it
    /// was.
    pub fn template(&mut self, span: Span, texts: &'a [TplElement], holes: &[Hole<'a>]) -> Doc<'a> {
        let mut parts = vec![Doc::Text("`")];
        for (text, hole) in texts.iter().zip(holes.iter().map(Some).chain([None])) {
            parts.push(verbatim(self.source.slice(text.span)));
            let Some(hole) = hole else { continue };
            let from = end(text) + "${".len();
            let to = texts.iter().map(start).find(|start| *start > from).map_or(at(span.hi), |start| start - 1);
            parts.extend([Doc::Text("${"), self.hole(*hole, from, to), Doc::Text("}")]);
        }
        parts.push(Doc::Text("`"));
        cat(parts)
    }

    fn hole(&mut self, hole: Hole<'a>, from: usize, to: usize) -> Doc<'a> {
        let saved = self.next;
        let doc = match hole {
            Hole::Expr(expr) => self.expr(expr),
            Hole::Type(ty) => self.ty(ty),
        };
        if self.next == saved && !self.commented(to) {
            let line = render(&doc, usize::MAX);
            if !line.contains('\n') {
                return Doc::Owned(line.into());
            }
        }
        // The comments inside are part of the text.
        self.next = self.source.comments.partition_point(|c| (c.start as usize) < to);
        verbatim(&self.source.text[from..to])
    }
}

/// Text as it is written.
pub fn verbatim(text: &str) -> Doc<'_> {
    if text.contains('\n') { Doc::Verbatim(text.into()) } else { Doc::Text(text) }
}
