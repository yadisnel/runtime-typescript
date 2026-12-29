//! Draws the boxes in their places.

use rt_raster::path::PathBuilder;
use rt_raster::skia::{Color, FillRule, IntSize, Mask, Paint, Pixmap, PixmapPaint, Rect, Shader, Transform};
use rt_raster::ttf::{GlyphId, LineMetrics, OutlineBuilder};

use crate::font::{Fonts, scale};
use crate::paragraph::{Drawn, Paragraph};
use crate::picture::Picture;
use crate::round::Round;
use crate::style::{Fit, Style};
use crate::tree::{Content, Placed, Tree};

/// The pixels of an image of `size` with the boxes `root`.
pub fn paint(tree: &Tree<'_, '_>, root: &Placed, size: (u32, u32)) -> Option<Pixmap> {
    let mut pixels = Pixmap::new(size.0, size.1)?;
    let painter = Painter { tree, size };
    painter.element(root, &mut pixels, None)?;
    Some(pixels)
}

struct Painter<'t, 'f, 'a> {
    tree: &'t Tree<'f, 'a>,
    size: (u32, u32),
}

impl Painter<'_, '_, '_> {
    /// Draws a box and what it has inside, where `mask` lets.
    fn element(&self, placed: &Placed, pixels: &mut Pixmap, mask: Option<&Mask>) -> Option<()> {
        let style = &self.tree.nodes[placed.node].style;
        if style.opacity >= 1.0 {
            return self.contents(placed, pixels, mask);
        }
        let mut layer = Pixmap::new(self.size.0, self.size.1)?;
        self.contents(placed, &mut layer, mask)?;
        let paint = PixmapPaint { opacity: style.opacity, ..PixmapPaint::default() };
        pixels.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
        Some(())
    }

    fn contents(&self, placed: &Placed, pixels: &mut Pixmap, mask: Option<&Mask>) -> Option<()> {
        let node = &self.tree.nodes[placed.node];
        let style = &node.style;
        let [x, y, width, height] = placed.rect;
        let outer = Round::new(style, placed.rect);
        let inner = outer.smaller(style.border.widths());
        background(style, &outer, &inner, pixels, mask);
        self.borders(style, (&outer, &inner), pixels, mask)?;
        match &node.content {
            Content::Text(paragraph) => text(paragraph, ([x, y], width), self.tree.fonts, pixels, mask),
            Content::Picture(picture) => {
                let edges = placed.edges;
                let inside = [x + edges[3], y + edges[0], width - edges[1] - edges[3], height - edges[0] - edges[2]];
                self.picture(picture, style, (inside, &outer.smaller(edges)), pixels, mask)?;
            }
            Content::Boxes => {}
        }
        let clip = if style.hides_overflow { Some(self.clip(&inner, mask)?) } else { None };
        // A box with `position` goes over those without.
        let (over, under): (Vec<&Placed>, Vec<&Placed>) =
            placed.children.iter().partition(|child| self.tree.nodes[child.node].style.is_positioned);
        for child in under.into_iter().chain(over) {
            self.element(child, pixels, clip.as_ref().or(mask))?;
        }
        Some(())
    }

    /// What `mask` lets inside `shape`.
    fn clip(&self, shape: &Round, mask: Option<&Mask>) -> Option<Mask> {
        let mut clip = Mask::new(self.size.0, self.size.1)?;
        let Some(path) = shape.path() else { return Some(clip) };
        match mask {
            Some(mask) => {
                clip = mask.clone();
                clip.intersect_path(&path, FillRule::Winding, true, Transform::identity());
            }
            None => clip.fill_path(&path, FillRule::Winding, true, Transform::identity()),
        }
        Some(clip)
    }

    fn borders(
        &self,
        style: &Style,
        (outer, inner): (&Round, &Round),
        pixels: &mut Pixmap,
        mask: Option<&Mask>,
    ) -> Option<()> {
        let widths = style.border.widths();
        let colors = style.border.color.map(|color| color.unwrap_or(style.text.color));
        let mut ring = PathBuilder::new();
        outer.add(&mut ring);
        inner.add(&mut ring);
        let used: Vec<usize> = (0..4).filter(|side| widths[*side] > 0.0).collect();
        let (Some(ring), Some(first)) = (ring.finish(), used.first()) else { return Some(()) };
        let mut fill = |color: Color, mask: Option<&Mask>| {
            let paint = filled(Shader::SolidColor(color));
            pixels.fill_path(&ring, &paint, FillRule::EvenOdd, Transform::identity(), mask);
        };
        if used.iter().all(|side| colors[*side] == colors[*first]) {
            fill(colors[*first], mask);
            return Some(());
        }
        for side in used {
            let Some(part) = outer.part(side, inner) else { continue };
            let mut clip = match mask {
                Some(mask) => mask.clone(),
                None => self.clip(outer, None)?,
            };
            clip.intersect_path(&part, FillRule::Winding, true, Transform::identity());
            fill(colors[side], Some(&clip));
        }
        Some(())
    }

    fn picture(
        &self,
        picture: &Picture,
        style: &Style,
        ([x, y, width, height], shape): ([f32; 4], &Round),
        pixels: &mut Pixmap,
        mask: Option<&Mask>,
    ) -> Option<()> {
        let own = picture.size();
        let (across, down) = (width / own[0], height / own[1]);
        let [across, down] = match style.fit {
            Fit::Fill => [across, down],
            Fit::Contain => [across.min(down); 2],
            Fit::Cover => [across.max(down); 2],
        };
        let size = [own[0] * across, own[1] * down];
        let corner = [x + (width - size[0]) / 2.0, y + (height - size[1]) / 2.0];
        let Some(place) = snapped(corner[0], corner[1], size[0], size[1]).and_then(|rect| rect.round()) else {
            // It is smaller than a pixel.
            return Some(());
        };
        let drawn = picture.drawn(IntSize::from_wh(place.width(), place.height())?)?;
        let clip = self.clip(shape, mask)?;
        let paint = PixmapPaint::default();
        pixels.draw_pixmap(place.x(), place.y(), drawn.as_ref(), &paint, Transform::identity(), Some(&clip));
        Some(())
    }
}

/// A rectangle whose sides are between two pixels, or nothing when it is empty.
fn snapped(x: f32, y: f32, width: f32, height: f32) -> Option<Rect> {
    let rect = Rect::from_ltrb(x.round(), y.round(), (x + width).round(), (y + height).round())?;
    (rect.width() > 0.0 && rect.height() > 0.0).then_some(rect)
}

fn filled(shader: Shader<'_>) -> Paint<'_> {
    Paint { shader, anti_alias: true, ..Paint::default() }
}

/// The colour and the gradients of a box. The first gradient is over the others.
fn background(style: &Style, outer: &Round, inner: &Round, pixels: &mut Pixmap, mask: Option<&Mask>) {
    let Some(path) = outer.path() else { return };
    let mut fill = |shader| {
        pixels.fill_path(&path, &filled(shader), FillRule::Winding, Transform::identity(), mask);
    };
    if style.background.alpha() > 0.0 {
        fill(Shader::SolidColor(style.background));
    }
    let [left, top, right, bottom] = inner.sides;
    for gradient in style.gradients.iter().rev() {
        if let Some(shader) = gradient.shader([left, top], [right - left, bottom - top]) {
            fill(shader);
        }
    }
}

fn text(
    paragraph: &Paragraph,
    (origin, width): ([f32; 2], f32),
    fonts: &Fonts<'_>,
    pixels: &mut Pixmap,
    mask: Option<&Mask>,
) {
    for drawn in paragraph.drawn(origin, width, fonts) {
        let paint = filled(Shader::SolidColor(drawn.style.color));
        if let Some(path) = outlines(&drawn, fonts).finish() {
            pixels.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), mask);
        }
        for line in decorations(&drawn, fonts) {
            pixels.fill_rect(line, &paint, Transform::identity(), mask);
        }
    }
}

/// The outlines of glyphs in their places.
struct Outlines {
    path: PathBuilder,
    scale: f32,
    at: [f32; 2],
}

impl Outlines {
    /// A place of the font, whose vertical axis goes up, in the image.
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (self.at[0] + x * self.scale, self.at[1] - y * self.scale)
    }
}

impl OutlineBuilder for Outlines {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.point(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.point(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.point(x1, y1), self.point(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

fn outlines(drawn: &Drawn<'_>, fonts: &Fonts<'_>) -> PathBuilder {
    let face = fonts.face(drawn.font, drawn.style);
    // The line that the text stands on is between two pixels, so that the feet of the letters are sharp.
    let [mut x, y] = [drawn.at[0], drawn.at[1].round()];
    let mut outlines = Outlines { path: PathBuilder::new(), scale: scale(&face, drawn.style), at: [x, y] };
    for glyph in &drawn.glyphs {
        outlines.at = [x + glyph.offset[0], y - glyph.offset[1]];
        face.outline_glyph(GlyphId(glyph.id), &mut outlines);
        x += glyph.advance;
    }
    outlines.path
}

/// The lines of `text-decoration` under the glyphs and through them.
fn decorations(drawn: &Drawn<'_>, fonts: &Fonts<'_>) -> Vec<Rect> {
    let face = fonts.face(drawn.font, drawn.style);
    let scale = scale(&face, drawn.style);
    let lines = [face.underline_metrics(), face.strikeout_metrics()];
    let line = |(metrics, _): (Option<LineMetrics>, bool)| {
        let metrics = metrics?;
        let thick = (f32::from(metrics.thickness) * scale).round().max(1.0);
        let top = drawn.at[1].round() - f32::from(metrics.position) * scale;
        snapped(drawn.at[0], top, drawn.width(), thick)
    };
    lines.into_iter().zip(drawn.style.decoration).filter(|(_, is_drawn)| *is_drawn).filter_map(line).collect()
}
