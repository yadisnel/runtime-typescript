//! The boxes of a line: how large each one is along it, by section 9.7 of CSS Flexible Box Layout.

use crate::number::many;
use crate::style::Place;

/// A child on its way to its place. The main axis is that on which the children follow each other.
#[derive(Clone, Debug)]
pub struct Item {
    pub node: usize,
    /// The margins before it and after it on the main axis and on the other one. Nothing is `auto`.
    pub margin: [[Option<f32>; 2]; 2],
    /// The size from which it grows or shrinks.
    pub basis: f32,
    /// The least size and the greatest one on each axis.
    pub limits: [[f32; 2]; 2],
    pub grow: f32,
    pub shrink: f32,
    /// How it goes across its line.
    pub align: Place,
    /// Its size on the main axis and on the other one.
    pub size: [f32; 2],
    /// Where it starts on each axis.
    pub at: [f32; 2],
}

/// `size` between the least and the greatest one. The least one wins.
pub fn within(size: f32, [least, most]: [f32; 2]) -> f32 {
    size.min(most).max(least)
}

impl Item {
    /// The margins on an axis, where `auto` is zero.
    pub fn margins(&self, axis: usize) -> f32 {
        self.margin[axis].iter().flatten().sum()
    }

    /// How long it is on an axis with its margins.
    pub fn outer(&self, axis: usize) -> f32 {
        self.size[axis] + self.margins(axis)
    }

    /// Its size before it grows or shrinks.
    pub fn natural(&self) -> f32 {
        within(self.basis, self.limits[0])
    }
}

/// Gives the items of a line the size that makes them fill `long`, as far as their factors and their limits let.
pub fn fill(items: &mut [Item], long: f32, gap: f32) {
    let around: f32 = items.iter().map(|item| item.margins(0)).sum::<f32>() + gap * many(items.len().max(1) - 1);
    let natural: f32 = items.iter().map(Item::natural).sum();
    let grows = natural + around < long;
    let factor = |item: &Item| if grows { item.grow } else { item.shrink * item.basis };
    let raw = |item: &Item| if grows { item.grow } else { item.shrink };
    let mut is_done: Vec<bool> = items
        .iter()
        .map(|item| {
            let is_past = if grows { item.basis > item.natural() } else { item.basis < item.natural() };
            raw(item) == 0.0 || is_past
        })
        .collect();
    for item in items.iter_mut() {
        item.size[0] = item.natural();
    }
    let left = |items: &[Item], is_done: &[bool]| {
        let used = items.iter().zip(is_done).map(|(item, is_done)| if *is_done { item.size[0] } else { item.basis });
        long - around - used.sum::<f32>()
    };
    let start = left(items, &is_done);
    while is_done.contains(&false) {
        let open = items.iter().zip(&is_done).filter(|(_, is_done)| !**is_done).map(|(item, _)| item);
        let factors: f32 = open.clone().map(raw).sum();
        let mut space = left(items, &is_done);
        // Factors that add up to less than one take that part of the space.
        if factors < 1.0 && (start * factors).abs() < space.abs() {
            space = start * factors;
        }
        let whole: f32 = open.map(factor).sum();
        let wanted: Vec<f32> = items
            .iter()
            .map(|item| item.basis + if whole > 0.0 { space * factor(item) / whole } else { 0.0 })
            .collect();
        let fixed: Vec<f32> = items.iter().zip(&wanted).map(|(item, size)| within(*size, item.limits[0])).collect();
        let excess: f32 = (0..items.len()).filter(|n| !is_done[*n]).map(|n| fixed[n] - wanted[n]).sum();
        for n in 0..items.len() {
            if is_done[n] {
                continue;
            }
            items[n].size[0] = fixed[n];
            let difference = fixed[n] - wanted[n];
            // Those that broke a limit the way that adds up stay, and the others share what is left.
            is_done[n] = excess == 0.0 || difference != 0.0 && (difference > 0.0) == (excess > 0.0);
        }
    }
}

/// The space before the first of `count` things and between two of them, when `free` is left.
pub fn spread(place: Place, free: f32, count: usize) -> [f32; 2] {
    let n = many(count);
    match place {
        Place::Start | Place::TextStart | Place::Stretch => [0.0, 0.0],
        Place::End | Place::TextEnd => [free, 0.0],
        Place::Center => [free / 2.0, 0.0],
        // What does not fit starts at the start, or at the centre for the last two.
        Place::Between if free <= 0.0 || count < 2 => [0.0, 0.0],
        Place::Between => [0.0, free / (n - 1.0)],
        Place::Around | Place::Evenly if free <= 0.0 => [0.0, 0.0],
        Place::Around => [free / n / 2.0, free / n],
        Place::Evenly => [free / (n + 1.0), free / (n + 1.0)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(basis: f32, factors: [f32; 2], limits: [f32; 2]) -> Item {
        Item {
            node: 0,
            margin: [[Some(0.0); 2]; 2],
            basis,
            limits: [limits, [0.0, f32::INFINITY]],
            grow: factors[0],
            shrink: factors[1],
            align: Place::Start,
            size: [0.0; 2],
            at: [0.0; 2],
        }
    }

    fn filled(mut items: Vec<Item>, long: f32) -> Vec<f32> {
        fill(&mut items, long, 0.0);
        items.iter().map(|item| item.size[0]).collect()
    }

    const FREE: [f32; 2] = [0.0, f32::INFINITY];

    #[test]
    fn the_factors_share_the_space() {
        let grown = vec![item(10.0, [1.0, 1.0], FREE), item(10.0, [3.0, 1.0], FREE)];
        assert_eq!(filled(grown, 100.0), [30.0, 70.0]);
        let limited = vec![item(0.0, [1.0, 1.0], [0.0, 20.0]), item(0.0, [1.0, 1.0], FREE)];
        assert_eq!(filled(limited, 100.0), [20.0, 80.0]);
        let shrunk = vec![item(100.0, [0.0, 1.0], FREE), item(50.0, [0.0, 2.0], FREE)];
        assert_eq!(filled(shrunk, 100.0), [75.0, 25.0]);
        let least = vec![item(100.0, [0.0, 1.0], [90.0, f32::INFINITY]), item(100.0, [0.0, 1.0], FREE)];
        assert_eq!(filled(least, 100.0), [90.0, 10.0]);
        assert_eq!(filled(vec![item(0.0, [0.5, 1.0], FREE)], 100.0), [50.0]);
        assert_eq!(filled(vec![item(10.0, [0.0, 0.0], FREE)], 5.0), [10.0]);
    }

    #[test]
    fn the_space_goes_where_the_place_says() {
        assert_eq!(spread(Place::Between, 30.0, 4).map(f32::to_bits), [0.0, 10.0].map(f32::to_bits));
        assert_eq!(spread(Place::Around, 40.0, 4).map(f32::to_bits), [5.0, 10.0].map(f32::to_bits));
        assert_eq!(spread(Place::Evenly, 50.0, 4).map(f32::to_bits), [10.0, 10.0].map(f32::to_bits));
        assert_eq!(spread(Place::Around, -40.0, 4).map(f32::to_bits), [0.0, 0.0].map(f32::to_bits));
        assert_eq!(spread(Place::Center, -40.0, 4).map(f32::to_bits), [-20.0, 0.0].map(f32::to_bits));
        assert_eq!(spread(Place::End, 40.0, 4).map(f32::to_bits), [40.0, 0.0].map(f32::to_bits));
    }
}
