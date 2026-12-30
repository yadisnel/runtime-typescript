//! The children of a box in their places, by section 9 of CSS Flexible Box Layout. A box that is not flexible has them
//! as a column whose children do not shrink.

use crate::items::{Item, fill, spread, within};
use crate::number::{Length, many};
use crate::style::{Place, Position, Wrap};
use crate::tree::{Node, Room, Tree, edges};

/// A box with its children in their places.
pub struct Flow {
    /// The size of the box with its borders.
    pub size: [f32; 2],
    /// Its size inside.
    pub inside: [f32; 2],
    /// Each child with its left, its top, its width and its height, from the corner of the box.
    pub children: Vec<(usize, [f32; 4])>,
}

/// A box whose children are looking for their places. Every pair is of the main axis and the other one, except those of
/// the styles and of the room.
pub struct Flex<'t, 'f, 'a> {
    tree: &'t Tree<'f, 'a>,
    node: &'t Node,
    room: Room,
    /// The axis on which the children follow each other: 0 is the horizontal one.
    main: usize,
    edges: [f32; 4],
    /// The size inside, where it is known.
    inside: [Option<f32>; 2],
    /// The width that the content has at most.
    width: Option<f32>,
}

/// Which children go in a line, and how long the line is across.
struct Row {
    items: std::ops::Range<usize>,
    across: f32,
    at: f32,
}

impl<'t, 'f, 'a> Flex<'t, 'f, 'a> {
    pub fn new(tree: &'t Tree<'f, 'a>, node: &'t Node, room: Room) -> Self {
        let main = if node.style.is_flexible() { node.style.axis } else { 1 };
        let edges = edges(&node.style, room.parent[0]);
        let around = [edges[1] + edges[3], edges[0] + edges[2]];
        let inside = [main, 1 - main].map(|axis| room.known[axis].map(|size| (size - around[axis]).max(0.0)));
        let width = room.known[0].or(room.width).map(|width| (width - around[0]).max(0.0));
        Self { tree, node, room, main, edges, inside, width }
    }

    pub fn flow(&self) -> Flow {
        let (absolute, flowing): (Vec<usize>, Vec<usize>) =
            self.node.children.iter().partition(|id| self.tree.nodes[**id].style.position == Position::Absolute);
        let mut items: Vec<Item> = flowing.into_iter().map(|id| self.item(id)).collect();
        let gap = self.gaps();
        let mut rows = self.rows(&items, gap[0]);
        let natural = |row: &Row| {
            let items = &items[row.items.clone()];
            items.iter().map(|item| item.natural() + item.margins(0)).sum::<f32>()
                + gap[0] * many(items.len().max(1) - 1)
        };
        let longest = rows.iter().map(natural).fold(0.0, f32::max);
        let limit = if self.main == 0 { self.width } else { None };
        let long = self.inside[0].unwrap_or_else(|| limit.map_or(longest, |limit| longest.min(limit)));
        let mut used = long;
        for row in &mut rows {
            let items = &mut items[row.items.clone()];
            fill(items, long, gap[0]);
            let sum = items.iter().map(|item| item.outer(0)).sum::<f32>() + gap[0] * many(items.len().max(1) - 1);
            used = used.max(sum);
            for item in &mut *items {
                item.size[1] = self.across(item);
            }
            row.across = items.iter().map(|item| item.outer(1)).fold(0.0, f32::max);
        }
        // A box without a size of its own is as long as what does not fit in it.
        let long = if self.inside[0].is_none() { used } else { long };
        let across = self.cross(&mut rows, gap[1]);
        for row in &rows {
            self.along(&mut items[row.items.clone()], long, gap[0]);
            self.sideways(&mut items[row.items.clone()], row);
        }
        self.finish(&items, [long, across], &absolute)
    }

    /// The space between two children and between two lines.
    fn gaps(&self) -> [f32; 2] {
        if !self.node.style.is_flexible() {
            return [0.0, 0.0];
        }
        let inside = self.by_axis(self.inside);
        [self.main, 1 - self.main].map(|axis| self.node.style.gap[axis].or_zero(inside[axis]))
    }

    /// A pair of the main axis and the other one as one of the horizontal axis and the vertical one, or the reverse.
    fn by_axis<T: Copy>(&self, pair: [T; 2]) -> [T; 2] {
        [pair[self.main], pair[1 - self.main]]
    }

    /// What a child is told, when it has `known`.
    fn room(&self, known: [Option<f32>; 2], width: Option<f32>) -> Room {
        Room { known: self.by_axis(known), width, parent: self.by_axis(self.inside) }
    }

    fn item(&self, id: usize) -> Item {
        let style = &self.tree.nodes[id].style;
        let parent = self.by_axis(self.inside);
        let side = |side: usize| {
            style.margin[side].of(parent[0]).or(match style.margin[side] {
                // A part of something that is not known yet is nothing.
                Length::Percent(_) => Some(0.0),
                _ => None,
            })
        };
        let margin = [[side(3), side(1)], [side(0), side(2)]];
        let around = edges(style, parent[0]);
        let around = [around[1] + around[3], around[0] + around[2]];
        let limits = [self.main, 1 - self.main].map(|axis| {
            let least = style.least[axis].or_zero(parent[axis]).max(around[axis]);
            [least, style.most[axis].of(parent[axis]).unwrap_or(f32::INFINITY)]
        });
        let is_flexible = self.node.style.is_flexible();
        let mut item = Item {
            node: id,
            margin: self.by_axis(margin),
            basis: 0.0,
            limits,
            grow: if is_flexible { style.grow } else { 0.0 },
            shrink: if is_flexible { style.shrink } else { 0.0 },
            align: if is_flexible { style.align_self.unwrap_or(self.node.style.align) } else { Place::Stretch },
            size: [0.0; 2],
            at: [0.0; 2],
        };
        let own = style.size[self.main].of(parent[self.main]);
        let basis = if is_flexible { style.basis.of(parent[self.main]).or(own) } else { own };
        item.basis = basis.unwrap_or_else(|| self.content(&item, None)).max(around[self.main]);
        if style.least[self.main] == Length::Auto && !style.hides_overflow && is_flexible {
            let least = self.content(&item, Some(0.0));
            let most = item.limits[0][1];
            item.limits[0][0] = item.limits[0][0].max(own.map_or(least, |own| own.min(least)).min(most));
        }
        item
    }

    /// How long the content of a child makes it on the main axis: in as much width as it wants, or in `width`.
    fn content(&self, item: &Item, width: Option<f32>) -> f32 {
        let across = self.known_across(item);
        let width = if self.main == 0 { width } else { self.widest(item) };
        self.tree.size(item.node, self.room([None, across], width))[self.main]
    }

    /// The width that a child of a column has at most.
    fn widest(&self, item: &Item) -> Option<f32> {
        let most = Some(item.limits[1][1]).filter(|most| most.is_finite());
        self.width.map(|width| within(width - item.margins(1), item.limits[1])).or(most)
    }

    fn is_stretched(&self, item: &Item) -> bool {
        let style = &self.tree.nodes[item.node].style;
        let is_auto = style.size[1 - self.main].of(self.by_axis(self.inside)[1 - self.main]).is_none();
        item.align == Place::Stretch && is_auto && item.margin[1].iter().all(Option::is_some)
    }

    /// The size across of a child when its style says it, or when it takes that of the only line.
    fn known_across(&self, item: &Item) -> Option<f32> {
        let axis = 1 - self.main;
        let style = &self.tree.nodes[item.node].style;
        let own = style.size[axis].of(self.by_axis(self.inside)[axis]);
        let line = self.inside[1].filter(|_| self.is_one() && self.is_stretched(item));
        own.or(line.map(|line| line - item.margins(1))).map(|size| within(size, item.limits[1]))
    }

    fn is_one(&self) -> bool {
        !self.node.style.is_flexible() || self.node.style.wrap == Wrap::One
    }

    /// The size across of a child that has its size along the line.
    fn across(&self, item: &Item) -> f32 {
        self.known_across(item).unwrap_or_else(|| {
            let width = if self.main == 1 { self.widest(item) } else { None };
            let size = self.tree.size(item.node, self.room([Some(item.size[0]), None], width));
            within(size[1 - self.main], item.limits[1])
        })
    }

    fn rows(&self, items: &[Item], gap: f32) -> Vec<Row> {
        let limit = self.inside[0].or(if self.main == 0 { self.width } else { None });
        let limit = limit.filter(|_| !self.is_one()).unwrap_or(f32::INFINITY);
        let (mut rows, mut start, mut long) = (Vec::new(), 0, 0.0);
        for (n, item) in items.iter().enumerate() {
            let own = item.natural() + item.margins(0);
            if n > start && long + gap + own > limit {
                rows.push(Row { items: start..n, across: 0.0, at: 0.0 });
                (start, long) = (n, own);
            } else {
                long += own + if n > start { gap } else { 0.0 };
            }
        }
        rows.push(Row { items: start..items.len(), across: 0.0, at: 0.0 });
        rows
    }

    /// Puts the lines in their places and gives the size of the box across.
    fn cross(&self, rows: &mut [Row], gap: f32) -> f32 {
        let gaps = gap * many(rows.len() - 1);
        let sum: f32 = rows.iter().map(|row| row.across).sum::<f32>() + gaps;
        let whole = self.inside[1].unwrap_or(sum);
        if self.is_one() {
            rows[0].across = whole;
            return whole;
        }
        let (free, count) = (whole - sum, rows.len());
        let place = self.node.style.align_lines;
        let more = if place == Place::Stretch { free.max(0.0) / many(count) } else { 0.0 };
        let [mut at, between] = spread(place, free, count);
        for row in rows {
            row.across += more;
            row.at = at;
            at += row.across + gap + between;
        }
        whole
    }

    /// Puts the items of a line along it.
    fn along(&self, items: &mut [Item], long: f32, gap: f32) {
        let style = &self.node.style;
        let sum: f32 = items.iter().map(|item| item.outer(0)).sum::<f32>() + gap * many(items.len().max(1) - 1);
        let free = long - sum;
        let autos = items.iter().flat_map(|item| item.margin[0]).filter(Option::is_none).count();
        let share = if autos > 0 { free.max(0.0) / many(autos) } else { 0.0 };
        let place = match style.justify {
            Place::TextStart if style.is_reversed => Place::End,
            Place::TextEnd if style.is_reversed => Place::Start,
            place => place,
        };
        let is_free = autos > 0 && free > 0.0 || !style.is_flexible();
        let [mut at, between] = if is_free { [0.0, 0.0] } else { spread(place, free, items.len()) };
        let is_mirrored = self.is_mirrored(0);
        // Where the line starts on the right or at the bottom, the margin of that side goes first.
        let [first, last] = if is_mirrored { [1, 0] } else { [0, 1] };
        for item in &mut *items {
            at += item.margin[0][first].unwrap_or(share);
            item.at[0] = at;
            at += item.size[0] + item.margin[0][last].unwrap_or(share) + gap + between;
        }
        if is_mirrored {
            for item in items {
                item.at[0] = long - item.at[0] - item.size[0];
            }
        }
    }

    /// Whether what is at the start of an axis is on the right or at the bottom.
    fn is_mirrored(&self, axis: usize) -> bool {
        let style = &self.node.style;
        let is_horizontal = (self.main == 0) == (axis == 0);
        let turns = if axis == 0 { style.is_reversed } else { style.wrap == Wrap::Reverse };
        (is_horizontal && style.text.is_right_to_left) != (turns && style.is_flexible())
    }

    /// Puts the items of a line across it.
    fn sideways(&self, items: &mut [Item], row: &Row) {
        for item in items {
            if self.is_stretched(item) {
                item.size[1] = within(row.across - item.margins(1), item.limits[1]);
            }
            let free = row.across - item.outer(1);
            let [mut before, mut after] = item.margin[1];
            if self.is_mirrored(1) {
                (before, after) = (after, before);
            }
            let place = match item.align {
                // These two do not go with the order of the lines.
                Place::TextStart if self.node.style.wrap == Wrap::Reverse => Place::End,
                Place::TextEnd if self.node.style.wrap == Wrap::Reverse => Place::Start,
                place => place,
            };
            let start = match (before, after) {
                (None, None) => free.max(0.0) / 2.0,
                (None, Some(_)) => free.max(0.0),
                (Some(_), None) => 0.0,
                (Some(_), Some(_)) => spread(place, free, 1)[0],
            };
            item.at[1] = row.at + start + before.unwrap_or(0.0);
        }
    }

    fn finish(&self, items: &[Item], inside: [f32; 2], absolute: &[usize]) -> Flow {
        let [across, down] = [inside[self.main], inside[1 - self.main]];
        let edges = self.edges;
        let around = [edges[1] + edges[3], edges[0] + edges[2]];
        let size = [0, 1].map(|axis| self.room.known[axis].unwrap_or([across, down][axis] + around[axis]));
        let mut children: Vec<(usize, [f32; 4])> = Vec::new();
        for item in items {
            let mut at = item.at;
            if self.is_mirrored(1) {
                at[1] = inside[1] - at[1] - item.size[1];
            }
            let (at, [width, height]) = (self.by_axis(at), self.by_axis(item.size));
            let moved = self.moved(item.node, [across, down]);
            children.push((item.node, [edges[3] + at[0] + moved[0], edges[0] + at[1] + moved[1], width, height]));
        }
        children.extend(absolute.iter().map(|id| (*id, self.absolute(*id, size))));
        // The children are drawn in the order of the source.
        children.sort_unstable_by_key(|(id, _)| self.node.children.iter().position(|child| child == id));
        Flow { size, inside: [across, down], children }
    }

    /// How far `position: relative` takes a child from its place.
    fn moved(&self, id: usize, inside: [f32; 2]) -> [f32; 2] {
        let inset = &self.tree.nodes[id].style.inset;
        [(3, 1), (0, 2)].map(|(start, end)| {
            let whole = Some(inside[usize::from(start == 0)]);
            inset[start].of(whole).or(inset[end].of(whole).map(|end| -end)).unwrap_or(0.0)
        })
    }

    /// The place of a child with `position: absolute` in a box of `size`: it goes by the inner side of the borders.
    fn absolute(&self, id: usize, size: [f32; 2]) -> [f32; 4] {
        let style = &self.tree.nodes[id].style;
        let borders = self.node.style.border.widths();
        let whole = [size[0] - borders[1] - borders[3], size[1] - borders[0] - borders[2]];
        let sides = [[3, 1], [0, 2]];
        let inset = [0, 1].map(|axis| sides[axis].map(|side| style.inset[side].of(Some(whole[axis]))));
        let margin = [0, 1].map(|axis| sides[axis].map(|side| style.margin[side].of(Some(whole[0]))));
        let margins = margin.map(|pair| pair.into_iter().flatten().sum::<f32>());
        let free = [0, 1].map(|axis| whole[axis] - inset[axis].into_iter().flatten().sum::<f32>() - margins[axis]);
        let limits = [0, 1].map(|axis| {
            let most = style.most[axis].of(Some(whole[axis])).unwrap_or(f32::INFINITY);
            [style.least[axis].or_zero(Some(whole[axis])), most]
        });
        let known = [0, 1].map(|axis| {
            let both = inset[axis].iter().all(Option::is_some).then_some(free[axis].max(0.0));
            style.size[axis].of(Some(whole[axis])).or(both).map(|size| within(size, limits[axis]))
        });
        let is_picture = matches!(self.tree.nodes[id].content, crate::tree::Content::Picture(_));
        // A picture keeps its proportion: only its style says its size.
        let known = if is_picture { [0, 1].map(|axis| style.size[axis].of(Some(whole[axis]))) } else { known };
        let room = Room { known, width: Some(within(free[0].max(0.0), limits[0])), parent: whole.map(Some) };
        let own = self.tree.size(id, room);
        let own = [0, 1].map(|axis| within(own[axis], limits[axis]));
        let at = [0, 1].map(|axis| {
            let left = free[axis] - own[axis];
            let start = [borders[3], borders[0]][axis];
            match (inset[axis], margin[axis]) {
                ([Some(near), Some(_)], [None, None]) => start + near + left.max(0.0) / 2.0,
                ([Some(near), Some(_)], [None, Some(_)]) => start + near + left.max(0.0),
                ([Some(near), _], [before, _]) => start + near + before.unwrap_or(0.0),
                ([None, Some(_)], [before, _]) => start + left + before.unwrap_or(0.0),
                ([None, None], [before, _]) => [self.edges[3], self.edges[0]][axis] + before.unwrap_or(0.0),
            }
        });
        [at[0], at[1], own[0], own[1]]
    }
}
