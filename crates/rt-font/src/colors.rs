//! The table `COLR`: the glyphs that a glyph with colours is made of.

use std::collections::BTreeSet;

use crate::closure::Rule;
use crate::data::{Data, Work};

pub(crate) fn layers(table: Data<'_>) -> Option<Vec<Rule>> {
    let (mut rules, mut work) = (Vec::new(), Work::new());
    let (bases, layers) = (table.long(4)?, table.long(8)?);
    for place in 0..table.index(2)? {
        let at = bases + 6 * place;
        let (first, count) = (table.index(at + 2)?, table.index(at + 4)?);
        work.take(4 * count)?;
        let gives = (first..first + count).map(|layer| table.u16(layers + 4 * layer)).collect::<Option<_>>()?;
        rules.push(Rule { needs: vec![table.u16(at)?], gives });
    }
    if table.u16(0)? == 0 {
        return Some(rules);
    }
    let list = table.long(14)?;
    if list != 0 {
        for place in 0..table.long(list)? {
            let at = list + 4 + 6 * place;
            let mut paints = Paints { table, seen: BTreeSet::new(), gives: Vec::new() };
            paints.visit(list + table.long(at + 2)?, &mut work)?;
            rules.push(Rule { needs: vec![table.u16(at)?], gives: paints.gives });
        }
    }
    Some(rules)
}

/// The paints of a glyph, which are a graph.
struct Paints<'a> {
    table: Data<'a>,
    seen: BTreeSet<usize>,
    gives: Vec<u16>,
}

impl Paints<'_> {
    fn visit(&mut self, first: usize, work: &mut Work) -> Option<()> {
        let mut waiting = vec![first];
        while let Some(at) = waiting.pop() {
            work.take(0)?;
            if !self.seen.insert(at) {
                continue;
            }
            let table = self.table;
            let further = |place: usize| Some(at + usize::try_from(table.u24(at + place)?).ok()?);
            match table.u8(at)? {
                // Several layers of the list.
                1 => {
                    let list = table.long(18)?;
                    let from = table.long(at + 2)?;
                    for layer in from..from + usize::from(table.u8(at + 1)?) {
                        waiting.push(list + table.long(list + 4 + 4 * layer)?);
                    }
                }
                // The outline of a glyph, filled with another paint.
                10 => {
                    self.gives.push(table.u16(at + 4)?);
                    waiting.push(further(1)?);
                }
                // Another glyph with its colours.
                11 => self.gives.push(table.u16(at + 1)?),
                12..=31 => waiting.push(further(1)?),
                32 => waiting.extend([further(1)?, further(5)?]),
                _ => {}
            }
        }
        Some(())
    }
}
