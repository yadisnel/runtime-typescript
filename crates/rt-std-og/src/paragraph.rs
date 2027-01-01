//! Text in lines: which font each character has, how wide it is and where the lines end.

use std::cell::Cell;
use std::ops::Range;

use rt_cldr::{Category, Direction, Granularity, Levels, breaks, category, line_breaks, script};

use crate::error::Error;
use crate::font::{Fonts, Glyph, Metrics};
use crate::style::{Align, Case, LineHeight, TextStyle};

const ELLIPSIS: &str = "…";
/// The columns between two tab stops.
const TAB: usize = 8;
/// How much wider than its place text may be, which is what adding its parts may differ from adding all.
const SLACK: f32 = 0.01;
/// The scripts of the characters that go with those around them.
const ANY_SCRIPT: [[u8; 4]; 3] = [*b"Zyyy", *b"Zinh", *b"Zzzz"];

/// Text with the styles of its parts.
#[derive(Debug)]
pub struct Paragraph {
    text: String,
    styles: Vec<TextStyle>,
    pieces: Vec<Piece>,
    /// The parts between the ends of line that are written.
    parts: Vec<Part>,
    /// How far each byte is from the start of the text.
    places: Vec<f32>,
    /// The style of the element around the text.
    block: TextStyle,
    widest: Cell<Option<[f32; 2]>>,
}

/// Characters that follow each other with the same style, font and script, and go the same way.
#[derive(Clone, Debug)]
struct Piece {
    range: Range<usize>,
    style: usize,
    font: usize,
    script: [u8; 4],
}

#[derive(Debug)]
struct Part {
    range: Range<usize>,
    levels: Levels,
    /// The place in the text of each character, and the end.
    starts: Vec<usize>,
}

impl Part {
    /// The place in the text of the characters `range` of the part.
    fn bytes(&self, range: &Range<usize>) -> Range<usize> {
        self.starts[range.start]..self.starts[range.end]
    }
}

/// A line of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    part: usize,
    range: Range<usize>,
    /// Without the spaces at the end.
    width: f32,
    has_ellipsis: bool,
}

/// Glyphs that are drawn with one font and one style.
#[derive(Debug)]
pub struct Drawn<'p> {
    pub font: usize,
    pub style: &'p TextStyle,
    /// Where the first one starts, and the line that they stand on.
    pub at: [f32; 2],
    pub glyphs: Vec<Glyph>,
}

/// Collects the text of an element and gives it as its `white-space` says.
pub struct Writer {
    text: String,
    /// The characters of the last line.
    column: usize,
    spans: Vec<(usize, TextStyle)>,
    block: TextStyle,
}

impl Writer {
    pub fn new(block: &TextStyle) -> Self {
        Self { text: String::new(), column: 0, spans: Vec::new(), block: block.clone() }
    }

    /// Adds `text`, which has `style`. Spaces that follow others are one, and a line does not start with them.
    pub fn push(&mut self, text: &str, style: &TextStyle) {
        self.spans.push((self.text.len(), style.inherited()));
        for c in changed(text, style.case).chars() {
            let is_space = matches!(c, ' ' | '\t' | '\n' | '\r');
            match c {
                '\t' if style.space.is_kept => {
                    for _ in self.column % TAB..TAB {
                        self.add(' ');
                    }
                }
                '\r' => {}
                c if !is_space || style.space.is_kept => self.add(c),
                _ if self.text.is_empty() || self.text.ends_with([' ', '\n']) => {}
                _ => self.add(' '),
            }
        }
    }

    fn add(&mut self, c: char) {
        self.text.push(c);
        self.column = if c == '\n' { 0 } else { self.column + 1 };
    }

    /// The paragraph, or nothing when there is no text.
    pub fn finish(mut self, fonts: &Fonts<'_>) -> Result<Option<Paragraph>, Error> {
        // The end of the last line does not start another one.
        let end = if self.block.space.is_kept { '\n' } else { ' ' };
        if self.text.ends_with(end) {
            self.text.pop();
        }
        if self.text.is_empty() {
            return Ok(None);
        }
        Paragraph::new(self.text, &self.spans, self.block, fonts).map(Some)
    }
}

fn changed(text: &str, case: Case) -> String {
    match case {
        Case::Same => text.to_owned(),
        Case::Upper => text.to_uppercase(),
        Case::Lower => text.to_lowercase(),
        Case::Capital => {
            let places = text.char_indices().map(|(at, c)| (at, u32::from(c)));
            let mut start = 0;
            let mut out = String::with_capacity(text.len());
            for end in breaks(Granularity::Word, places, text.len()) {
                let mut word = text[start..end].chars();
                out.extend(word.next().into_iter().flat_map(char::to_uppercase));
                out.push_str(word.as_str());
                start = end;
            }
            out
        }
    }
}

/// Whether `c` is drawn with the character before: a mark, or one that is not seen.
fn follows(c: char) -> bool {
    matches!(category(c), Category::Mn | Category::Mc | Category::Me | Category::Cf | Category::Cc)
}

impl Paragraph {
    fn new(text: String, spans: &[(usize, TextStyle)], block: TextStyle, fonts: &Fonts<'_>) -> Result<Self, Error> {
        let direction = if block.is_right_to_left { Direction::RightToLeft } else { Direction::LeftToRight };
        let mut parts = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let range = start..start + line.len();
            let starts = line.char_indices().map(|(at, _)| start + at).chain([range.end]).collect();
            start = range.end + 1;
            parts.push(Part { range, levels: Levels::new(line, direction), starts });
        }
        let styles: Vec<TextStyle> = spans.iter().map(|(_, style)| style.clone()).collect();
        let starts: Vec<usize> = spans.iter().map(|(at, _)| *at).collect();
        let pieces = pieces(&text, &parts, (&starts, &styles), fonts)?;
        let mut paragraph = Self { text, styles, pieces, parts, places: Vec::new(), block, widest: Cell::new(None) };
        paragraph.places = paragraph.measured(fonts);
        Ok(paragraph)
    }

    fn measured(&self, fonts: &Fonts<'_>) -> Vec<f32> {
        let mut widths = vec![0.0; self.text.len() + 1];
        for part in &self.parts {
            for run in part.levels.runs(0..part.starts.len() - 1) {
                for (piece, range) in self.pieces_in(&part.bytes(&run.characters)) {
                    let style = (piece.font, &self.styles[piece.style]);
                    for glyph in fonts.glyphs((&self.text, range), style, (piece.script, run.is_right_to_left)) {
                        widths[glyph.at + 1] += glyph.advance;
                    }
                }
            }
        }
        let mut at = 0.0;
        for width in &mut widths {
            at += *width;
            *width = at;
        }
        widths
    }

    /// The pieces in `range`, each with its part of it. They are in the order of the text, so only these are looked at.
    fn pieces_in(&self, range: &Range<usize>) -> impl DoubleEndedIterator<Item = (&Piece, Range<usize>)> {
        let start = self.pieces.partition_point(|piece| piece.range.end <= range.start);
        let end = self.pieces.partition_point(|piece| piece.range.start < range.end).max(start);
        let range = range.clone();
        self.pieces[start..end].iter().map(move |piece| (piece, shared(&piece.range, &range)))
    }

    /// The width of a part of the text without the spaces at its end.
    fn width(&self, range: &Range<usize>) -> f32 {
        let end = range.start + self.text[range.clone()].trim_end_matches([' ', '\n']).len();
        self.places[end] - self.places[range.start]
    }

    /// The width of the longest part that does not break and that of the longest line.
    pub fn widths(&self) -> [f32; 2] {
        if let Some(widths) = self.widest.get() {
            return widths;
        }
        let widest = |lines: Vec<Line>| lines.iter().map(|line| line.width).fold(0.0, f32::max);
        let mut least = 0.0_f32;
        for part in &self.parts {
            let mut start = part.range.start;
            for end in self.ends(part) {
                least = least.max(self.width(&(start..end)));
                start = end;
            }
        }
        let widths = [least, widest(self.broken(f32::INFINITY))];
        self.widest.set(Some(widths));
        widths
    }

    /// Where the lines of `part` may end.
    fn ends(&self, part: &Part) -> Vec<usize> {
        if !self.block.space.wraps {
            return vec![part.range.end];
        }
        let places = line_breaks(&self.text[part.range.clone()]);
        let mut ends: Vec<usize> = places.into_iter().map(|place| part.range.start + place.at).collect();
        if ends.is_empty() {
            ends.push(part.range.end);
        }
        ends
    }

    /// The lines in a place of `width` pixels, as many as `line-clamp` lets.
    pub fn lines(&self, width: f32, fonts: &Fonts<'_>) -> Vec<Line> {
        let mut lines = self.broken(width);
        let most = self.block.clamp.unwrap_or(lines.len());
        let is_cut = lines.len() > most;
        lines.truncate(most);
        let last = lines.len().saturating_sub(1);
        for (n, line) in lines.iter_mut().enumerate() {
            let overflows = self.block.has_ellipsis && line.width > width + SLACK;
            if overflows || n == last && is_cut {
                self.shorten(line, width, fonts);
            }
        }
        lines
    }

    fn broken(&self, width: f32) -> Vec<Line> {
        let mut lines = Vec::new();
        for (which, part) in self.parts.iter().enumerate() {
            let line =
                |range: Range<usize>| Line { part: which, width: self.width(&range), range, has_ellipsis: false };
            let mut start = part.range.start;
            let mut fits = start;
            for end in self.ends(part) {
                if fits > start && self.width(&(start..end)) > width + SLACK {
                    lines.push(line(start..fits));
                    start = fits;
                }
                while self.block.space.wraps && self.width(&(start..end)) > width + SLACK {
                    let Some(cut) = self.cut(start..end, width) else { break };
                    lines.push(line(start..cut));
                    start = cut;
                }
                fits = end;
            }
            lines.push(line(start..part.range.end));
        }
        lines
    }

    /// Where the graphemes of `range` that fit in `width` end: one at least, and nothing when all of them are one.
    fn cut(&self, range: Range<usize>, width: f32) -> Option<usize> {
        let fits = |end: &usize| self.width(&(range.start..*end)) <= width + SLACK;
        let mut ends = self.graphemes(&range);
        let first = ends.next()?;
        let last = if fits(&first) { ends.take_while(fits).last() } else { None };
        Some(last.unwrap_or(first)).filter(|end| *end < range.end)
    }

    /// Where each grapheme of `range` ends. They are read one by one: a line has few of those that are left.
    fn graphemes(&self, range: &Range<usize>) -> impl Iterator<Item = usize> {
        let (start, text) = (range.start, &self.text[range.clone()]);
        let places = text.char_indices().map(|(at, c)| (at, u32::from(c)));
        breaks(Granularity::Grapheme, places, text.len()).map(move |end| start + end)
    }

    /// Leaves in `line` the graphemes that fit in `width` with an ellipsis after them.
    fn shorten(&self, line: &mut Line, width: f32, fonts: &Fonts<'_>) {
        let own: f32 = self.ellipsis(line.range.start, fonts).1.iter().map(|glyph| glyph.advance).sum();
        let ends: Vec<usize> = self.graphemes(&line.range).collect();
        let fits = |end: &&usize| self.width(&(line.range.start..**end)) + own <= width + SLACK;
        line.range.end = ends.iter().rev().find(fits).copied().unwrap_or(line.range.start);
        line.range.end = line.range.start + self.text[line.range.clone()].trim_end().len();
        line.width = self.width(&line.range) + own;
        line.has_ellipsis = true;
    }

    /// The piece at `at` and the glyphs of an ellipsis of its style.
    fn ellipsis(&self, at: usize, fonts: &Fonts<'_>) -> (&Piece, Vec<Glyph>) {
        let after = self.pieces.partition_point(|piece| piece.range.start <= at);
        let piece = &self.pieces[after.saturating_sub(1)];
        let style = &self.styles[piece.style];
        let font = fonts.with(&fonts.order(style), '…').unwrap_or(piece.font);
        (piece, fonts.glyphs((ELLIPSIS, 0..ELLIPSIS.len()), (font, style), (*b"Zyyy", false)))
    }

    /// How far `line` goes up and down from the line that its text stands on.
    fn height(&self, line: &Line, fonts: &Fonts<'_>) -> [f32; 2] {
        let mut most = [f32::NEG_INFINITY; 2];
        let mut add = |font: usize, style: &TextStyle| {
            let Metrics { up, down, gap } = fonts.metrics(font, style);
            let height = match style.line_height {
                LineHeight::Normal => up + down + gap,
                LineHeight::Times(times) => style.size * times,
                LineHeight::Px(height) => height,
            };
            // What the line has over the letters goes half above them, in whole pixels as browsers have it, and the
            // rest below.
            let free = height - up - down;
            let above = (free / 2.0).floor();
            most = [most[0].max(up + above), most[1].max(down + free - above)];
        };
        let first = |style: &TextStyle| fonts.order(style).first().copied();
        let mut is_empty = true;
        for (piece, _) in self.pieces_in(&line.range) {
            is_empty = false;
            let style = &self.styles[piece.style];
            let is_normal = style.line_height == LineHeight::Normal;
            add(if is_normal { piece.font } else { first(style).unwrap_or(piece.font) }, style);
        }
        if is_empty {
            add(first(&self.block).unwrap_or(0), &self.block);
        }
        most
    }

    /// How high the paragraph is in a place of `width` pixels.
    pub fn total_height(&self, width: f32, fonts: &Fonts<'_>) -> f32 {
        self.lines(width, fonts).iter().map(|line| self.height(line, fonts).iter().sum::<f32>()).sum()
    }

    /// The glyphs of the paragraph in a place at `origin` of `width` pixels.
    pub fn drawn(&self, origin: [f32; 2], width: f32, fonts: &Fonts<'_>) -> Vec<Drawn<'_>> {
        let mut drawn = Vec::new();
        let mut top = origin[1];
        for line in self.lines(width, fonts) {
            let [up, down] = self.height(&line, fonts);
            let free = width - line.width;
            let is_right_to_left = self.block.is_right_to_left;
            let left = match self.block.align {
                Align::Left => 0.0,
                Align::Right => free,
                Align::Center => free / 2.0,
                Align::Start => {
                    if is_right_to_left {
                        free
                    } else {
                        0.0
                    }
                }
                Align::End => {
                    if is_right_to_left {
                        0.0
                    } else {
                        free
                    }
                }
            };
            self.draw_line(&line, [origin[0] + left, top + up], fonts, &mut drawn);
            top += up + down;
        }
        drawn
    }

    fn draw_line<'p>(&'p self, line: &Line, at: [f32; 2], fonts: &Fonts<'_>, drawn: &mut Vec<Drawn<'p>>) {
        let [mut x, y] = at;
        let mut add = |font: usize, style: &'p TextStyle, glyphs: Vec<Glyph>| {
            let start = x;
            x += glyphs.iter().map(|glyph| glyph.advance).sum::<f32>();
            drawn.push(Drawn { font, style, at: [start, y], glyphs });
        };
        let ellipsis = |add: &mut dyn FnMut(usize, &'p TextStyle, Vec<Glyph>)| {
            let (piece, glyphs) = self.ellipsis(line.range.start, fonts);
            let style = &self.styles[piece.style];
            add(fonts.with(&fonts.order(style), '…').unwrap_or(piece.font), style, glyphs);
        };
        if line.has_ellipsis && self.block.is_right_to_left {
            ellipsis(&mut add);
        }
        let part = &self.parts[line.part];
        let place = |at: usize| part.starts.partition_point(|start| *start < at);
        // The spaces at the end of a line are out of its width.
        let end = line.range.start + self.text[line.range.clone()].trim_end_matches(' ').len();
        for run in part.levels.runs(place(line.range.start)..place(end)) {
            let mut pieces: Vec<(&Piece, Range<usize>)> = self.pieces_in(&part.bytes(&run.characters)).collect();
            if run.is_right_to_left {
                pieces.reverse();
            }
            for (piece, range) in pieces {
                let style = &self.styles[piece.style];
                let way = (piece.script, run.is_right_to_left);
                add(piece.font, style, fonts.glyphs((&self.text, range), (piece.font, style), way));
            }
        }
        if line.has_ellipsis && !self.block.is_right_to_left {
            ellipsis(&mut add);
        }
    }
}

/// What two ranges share.
fn shared(a: &Range<usize>, b: &Range<usize>) -> Range<usize> {
    let start = a.start.max(b.start);
    start..a.end.min(b.end).max(start)
}

/// The pieces of `text`. A character that no font has is of the first font, which draws a box in its place.
fn pieces(
    text: &str,
    parts: &[Part],
    (starts, styles): (&[usize], &[TextStyle]),
    fonts: &Fonts<'_>,
) -> Result<Vec<Piece>, Error> {
    let orders: Vec<Vec<usize>> = styles.iter().map(|style| fonts.order(style)).collect();
    let mut pieces: Vec<Piece> = Vec::new();
    for part in parts {
        let line = &text[part.range.clone()];
        // The signs before the first letter of a line are of its script.
        let mut own = line.chars().map(script).find(|own| !ANY_SCRIPT.contains(own)).unwrap_or(*b"Latn");
        let first = pieces.len();
        for (at, c) in line.char_indices().map(|(at, c)| (part.range.start + at, c)) {
            let style = starts.partition_point(|start| *start <= at) - 1;
            let last = pieces.last().filter(|_| pieces.len() > first).filter(|last| last.style == style);
            let font = match last {
                Some(last) if follows(c) => last.font,
                _ => fonts.with(&orders[style], c).or(orders[style].first().copied()).ok_or(Error::NoFont)?,
            };
            own = Some(script(c)).filter(|own| !ANY_SCRIPT.contains(own)).unwrap_or(own);
            match last {
                Some(last) if last.font == font && last.script == own => {}
                _ => pieces.push(Piece { range: at..at, style, font, script: own }),
            }
            if let Some(last) = pieces.last_mut() {
                last.range.end = at + c.len_utf8();
            }
        }
    }
    if pieces.is_empty() {
        // Only ends of line, whose height is that of the first font.
        let font = orders.first().and_then(|order| order.first()).copied().ok_or(Error::NoFont)?;
        pieces.push(Piece { range: 0..0, style: 0, font, script: *b"Latn" });
    }
    Ok(pieces)
}

impl Drawn<'_> {
    /// How wide the glyphs are.
    pub fn width(&self) -> f32 {
        self.glyphs.iter().map(|glyph| glyph.advance).sum()
    }
}
