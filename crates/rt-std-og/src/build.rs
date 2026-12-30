//! The boxes of the elements. The text of a box that is not flexible goes in lines with that of the spans beside it, and
//! each child of a flexible box is a box of its own.

use crate::error::Error;
use crate::font::Fonts;
use crate::paragraph::Writer;
use crate::picture::Picture;
use crate::style::{Display, Style, TextStyle};
use crate::tree::{Content, Node, Tree};
use crate::{Element, Kind, Node as Child};

/// The boxes of `root` and all that it has inside.
pub fn tree<'f, 'a>(root: &Element, fonts: &'f Fonts<'a>) -> Result<Tree<'f, 'a>, Error> {
    let mut builder = Builder { nodes: Vec::new(), fonts };
    let style = Style::read(&root.style, &TextStyle::default())?;
    builder.element(root, style)?;
    Ok(Tree::new(builder.nodes, fonts))
}

struct Builder<'f, 'a> {
    nodes: Vec<Node>,
    fonts: &'f Fonts<'a>,
}

impl Builder<'_, '_> {
    fn add(&mut self, style: Style, content: Content, children: Vec<usize>) -> usize {
        self.nodes.push(Node { style, content, children });
        self.nodes.len() - 1
    }

    /// Adds a box for `element`, after those of what it has inside.
    fn element(&mut self, element: &Element, style: Style) -> Result<usize, Error> {
        if let Kind::Image(file) = &element.kind {
            return Ok(self.add(style, Content::Picture(Picture::read(file)?), Vec::new()));
        }
        let mut children = Vec::new();
        let mut text = Writer::new(&style.text);
        for child in &element.children {
            if let Child::Element(inner) = child
                && !(inner.kind == Kind::Span && !style.is_flexible())
            {
                let own = Style::read(&inner.style, &style.text)?;
                if own.display != Display::None {
                    self.paragraph(&mut text, &style, &mut children)?;
                    children.push(self.element(inner, own)?);
                }
                continue;
            }
            write(&mut text, child, &style.text)?;
        }
        self.paragraph(&mut text, &style, &mut children)?;
        Ok(self.add(style, Content::Boxes, children))
    }

    /// Adds a box for the text collected, if there is any, and starts again.
    fn paragraph(&mut self, text: &mut Writer, style: &Style, children: &mut Vec<usize>) -> Result<(), Error> {
        let written = std::mem::replace(text, Writer::new(&style.text));
        if let Some(paragraph) = written.finish(self.fonts)? {
            children.push(self.add(Style::new(style.text.inherited()), Content::Text(paragraph), Vec::new()));
        }
        Ok(())
    }
}

/// Adds a child of a line to `text`: text, or a span with what it has inside.
fn write(text: &mut Writer, child: &Child, style: &TextStyle) -> Result<(), Error> {
    match child {
        Child::Text(written) => text.push(written, style),
        Child::Element(span) if span.kind == Kind::Span => {
            let own = TextStyle::of_span(&span.style, style)?;
            for child in &span.children {
                write(text, child, &own)?;
            }
        }
        // A box does not go inside a line.
        Child::Element(_) => return Err(Error::Nesting),
    }
    Ok(())
}
