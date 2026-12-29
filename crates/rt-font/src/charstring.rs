//! The programs of the glyphs of PostScript (Type 2), read only for the subroutines that they call.

use std::collections::BTreeSet;

use crate::cff::Index;
use crate::data::Data;

/// The deepest call that the format allows.
const DEEPEST: usize = 10;
/// The most operators that are read: a font made to waste time stops here, and is not cut.
const MOST: usize = 50_000_000;

/// The subroutines that a program may call.
pub(crate) struct Subroutines<'a> {
    pub global: &'a Index,
    pub local: &'a Index,
}

/// What the kept glyphs call.
#[derive(Default)]
pub(crate) struct Calls {
    pub global: BTreeSet<usize>,
    /// By the place of the list of subroutines.
    pub local: BTreeSet<(usize, usize)>,
    read: usize,
}

/// The state of a program: how many values wait, the last one when it is a whole number, and the hints so far.
#[derive(Default)]
struct State {
    depth: usize,
    top: Option<i32>,
    hints: usize,
    is_done: bool,
}

impl State {
    fn push(&mut self, value: Option<i32>) {
        self.depth += 1;
        self.top = value;
    }

    fn clear(&mut self) {
        (self.depth, self.top) = (0, None);
    }

    fn hint(&mut self) {
        self.hints += self.depth / 2;
        self.clear();
    }
}

/// The number that is added to the one of a call.
const fn bias(count: usize) -> i32 {
    match count {
        0..1240 => 107,
        1240..33_900 => 1131,
        _ => 32_768,
    }
}

/// A program, read from its start.
struct Reader<'p> {
    code: Data<'p>,
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        self.at += 1;
        self.code.u8(self.at - 1)
    }

    /// Puts in `state` the number that starts with `first`.
    fn number(&mut self, first: u8, state: &mut State) -> Option<()> {
        let lead = i32::from(first);
        let number = match first {
            28 => {
                self.at += 2;
                i32::from(self.code.i16(self.at - 2)?)
            }
            255 => {
                // It has a fraction, so it names no subroutine.
                self.at += 4;
                state.push(None);
                return Some(());
            }
            32..=246 => lead - 139,
            247..=250 => (lead - 247) * 256 + i32::from(self.byte()?) + 108,
            _ => -(lead - 251) * 256 - i32::from(self.byte()?) - 108,
        };
        state.push(Some(number));
        Some(())
    }
}

impl Calls {
    /// Reads the program of a glyph. Nothing when it has something that is not read, and then no subroutine is cut.
    pub fn glyph(&mut self, table: Data<'_>, program: &[u8], subroutines: &Subroutines<'_>) -> Option<()> {
        self.run((table, subroutines), program, &mut State::default(), 0)
    }

    fn run(
        &mut self,
        font: (Data<'_>, &Subroutines<'_>),
        program: &[u8],
        state: &mut State,
        level: usize,
    ) -> Option<()> {
        let mut reader = Reader { code: Data(program), at: 0 };
        while reader.at < program.len() && !state.is_done {
            self.read += 1;
            if self.read > MOST {
                return None;
            }
            match reader.byte()? {
                1 | 3 | 18 | 23 => state.hint(),
                19 | 20 => {
                    state.hint();
                    reader.at += state.hints.div_ceil(8);
                }
                byte @ (10 | 29) => self.call(font, byte == 29, state, level)?,
                11 => return Some(()),
                // With four values it is a letter with its accent, which are named and not numbered.
                14 if state.depth >= 4 => return None,
                14 => state.is_done = true,
                // The curves of a flex. The others are the arithmetic that no font uses any more.
                12 if !matches!(reader.byte()?, 34..=37) => return None,
                // The blends of a variable font need its regions to know how many values are left.
                15 | 16 => return None,
                byte @ (28 | 32..=255) => reader.number(byte, state)?,
                _ => state.clear(),
            }
        }
        Some(())
    }

    /// Goes on in the subroutine that the last value names.
    fn call(
        &mut self,
        (table, subroutines): (Data<'_>, &Subroutines<'_>),
        is_global: bool,
        state: &mut State,
        level: usize,
    ) -> Option<()> {
        let list = if is_global { subroutines.global } else { subroutines.local };
        let number = usize::try_from(state.top?.checked_add(bias(list.count))?).ok()?;
        (state.depth, state.top) = (state.depth.checked_sub(1)?, None);
        let called = list.get(table, number).filter(|_| level < DEEPEST)?;
        if is_global {
            self.global.insert(number);
        } else {
            self.local.insert((list.start, number));
        }
        self.run((table, subroutines), called, state, level + 1)
    }
}
