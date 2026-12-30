//! The boxes of an image: how large each one is and where it goes.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::flex::Flex;
use crate::font::Fonts;
use crate::paragraph::Paragraph;
use crate::picture::Picture;
use crate::style::Style;

/// What a box has inside.
pub enum Content {
    Boxes,
    Text(Paragraph),
    Picture(Picture),
}

/// A box.
pub struct Node {
    pub style: Style,
    pub content: Content,
    /// The places of its children in the tree, in order.
    pub children: Vec<usize>,
}

/// A box and what its parent says of its size, as the bits of each number.
type Asked = (usize, [Option<u32>; 5]);

/// The boxes of an image. The last one is the root.
pub struct Tree<'f, 'a> {
    pub nodes: Vec<Node>,
    pub fonts: &'f Fonts<'a>,
    /// The sizes that were asked for, since each box asks its children more than once.
    sizes: RefCell<BTreeMap<Asked, [f32; 2]>>,
}

/// What the parent says of the size of a box. The pairs are of the horizontal axis and the vertical one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Room {
    /// The size that the box has, with its borders.
    pub known: [Option<f32>; 2],
    /// The width that it has at most, unless its content does not fit.
    pub width: Option<f32>,
    /// The size of the parent inside, which a percentage is of.
    pub parent: [Option<f32>; 2],
}

/// A box in its place: the left, the top, the width and the height.
#[derive(Debug)]
pub struct Placed {
    pub node: usize,
    pub rect: [f32; 4],
    /// Its padding with its border, from the top as a clock goes.
    pub edges: [f32; 4],
    pub children: Vec<Self>,
}

impl<'f, 'a> Tree<'f, 'a> {
    pub fn new(nodes: Vec<Node>, fonts: &'f Fonts<'a>) -> Self {
        Self { nodes, fonts, sizes: RefCell::default() }
    }

    /// The boxes in their places in an image of `size`.
    pub fn placed(&self, size: [f32; 2]) -> Placed {
        let room = Room { known: size.map(Some), width: None, parent: size.map(Some) };
        self.place(self.nodes.len() - 1, room, [0.0, 0.0])
    }

    fn place(&self, id: usize, room: Room, origin: [f32; 2]) -> Placed {
        let node = &self.nodes[id];
        let mut placed = Placed {
            node: id,
            rect: [origin[0], origin[1], 0.0, 0.0],
            edges: edges(&node.style, room.parent[0]),
            children: Vec::new(),
        };
        let size = if let Content::Boxes = node.content {
            let flow = Flex::new(self, node, room).flow();
            let child = |(id, [x, y, width, height]): (usize, [f32; 4])| {
                let known = [Some(width), Some(height)];
                self.place(
                    id,
                    Room { known, width: None, parent: flow.inside.map(Some) },
                    [origin[0] + x, origin[1] + y],
                )
            };
            placed.children = flow.children.into_iter().map(child).collect();
            flow.size
        } else {
            self.size(id, room)
        };
        [placed.rect[2], placed.rect[3]] = size;
        placed
    }

    /// The size of the box `id` with its borders.
    pub fn size(&self, id: usize, room: Room) -> [f32; 2] {
        let bits = |length: Option<f32>| length.map(f32::to_bits);
        let [a, b] = room.known.map(bits);
        let [c, d] = room.parent.map(bits);
        let key = (id, [a, b, c, d, bits(room.width)]);
        if let Some(size) = self.sizes.borrow().get(&key) {
            return *size;
        }
        let node = &self.nodes[id];
        let size = match &node.content {
            Content::Boxes => Flex::new(self, node, room).flow().size,
            Content::Text(paragraph) => self.text_size(paragraph, room),
            Content::Picture(picture) => picture_size(&node.style, picture.size(), room),
        };
        self.sizes.borrow_mut().insert(key, size);
        size
    }

    fn text_size(&self, paragraph: &Paragraph, room: Room) -> [f32; 2] {
        let width = room.known[0].unwrap_or_else(|| {
            let [least, most] = paragraph.widths();
            room.width.map_or(most, |width| most.min(width.max(least)))
        });
        [width, room.known[1].unwrap_or_else(|| paragraph.total_height(width, self.fonts))]
    }
}

/// The size of a picture that has `own` without a style: what one side says gives the other one its proportion.
fn picture_size(style: &Style, own: [f32; 2], room: Room) -> [f32; 2] {
    let edges = edges(style, room.parent[0]);
    let around = [edges[1] + edges[3], edges[0] + edges[2]];
    let known = [0, 1].map(|axis| room.known[axis].or(style.size[axis].of(room.parent[axis])));
    let inside = [0, 1].map(|axis| known[axis].map(|size| (size - around[axis]).max(0.0)));
    let [width, height] = match inside {
        [Some(width), Some(height)] => [width, height],
        [Some(width), None] => [width, width * own[1] / own[0]],
        [None, Some(height)] => [height * own[0] / own[1], height],
        [None, None] => own,
    };
    [width + around[0], height + around[1]]
}

/// The padding and the border of each side, where a percentage is of the width of the parent.
pub fn edges(style: &Style, parent: Option<f32>) -> [f32; 4] {
    let borders = style.border.widths();
    [0, 1, 2, 3].map(|side| style.padding[side].or_zero(parent) + borders[side])
}
