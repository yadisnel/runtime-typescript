//! Where the variables of a function are while it runs.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

use rt_dwarf::Register as DwarfRegister;
use rt_dwarf::constants as dw;
use rt_dwarf::write::{Address, Expression, Location, LocationList};
use rtc_ir::{Module, Type};

use crate::layout::{Scalar, ShapeLayout, ValueLayout};

/// The number of a register in DWARF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Register(pub u16);

/// Where a scalar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whereabouts {
    /// In a register.
    Register(Register),
    /// In the frame, at this distance from its canonical address.
    Frame(i64),
    /// Nowhere: it is the address of the place of the frame at this distance from its canonical address.
    FrameAddress(i64),
}

/// Where a scalar is over a part of the code of its function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The offset of the start of the part from the one of the function.
    pub start: u32,
    /// The offset of its end.
    pub end: u32,
    /// Where the scalar is.
    pub at: Whereabouts,
}

/// A value that holds a variable, or that leads to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// The type of the value.
    pub ty: Type,
    /// The fields that lead from the value to the variable.
    pub path: Vec<u32>,
    /// The places of each scalar of the value.
    pub scalars: Vec<Vec<Place>>,
}

/// A part of the code with the place of a variable in it.
struct Known {
    start: u32,
    end: u32,
    expression: Expression,
}

/// The places of a variable with these holders in the function at `function`. When two holders have it, it is in the
/// one that got it last.
pub(super) fn list(module: &Module, shapes: &[ShapeLayout], holders: &[Holder], function: Address) -> LocationList {
    let mut known: Vec<Known> = holders.iter().flat_map(|holder| places(module, shapes, holder)).collect();
    known.sort_by_key(|part| part.start);
    let ends: Vec<u32> = known.iter().skip(1).map(|next| next.start).chain([u32::MAX]).collect();
    let locations = known.into_iter().zip(ends).filter_map(|(part, next)| {
        let end = part.end.min(next);
        let Address::Symbol { symbol, addend } = function else { return None };
        (end > part.start).then(|| Location::StartLength {
            begin: Address::Symbol { symbol, addend: addend + i64::from(part.start) },
            length: u64::from(end - part.start),
            data: part.expression,
        })
    });
    LocationList(locations.collect())
}

/// The parts of the code where `holder` has the variable, or some of its scalars.
fn places(module: &Module, shapes: &[ShapeLayout], holder: &Holder) -> Vec<Known> {
    let all = holder.scalars.iter().flatten();
    let bounds: BTreeSet<u32> = all.flat_map(|place| [place.start, place.end]).collect();
    let bounds: Vec<u32> = bounds.into_iter().collect();
    let mut scalars: Vec<Walk<'_>> = holder.scalars.iter().map(|places| Walk::of(places)).collect();
    let parts = bounds.windows(2).filter_map(|part| {
        let (start, end) = (part[0], part[1]);
        let here: Vec<Option<Whereabouts>> = scalars.iter_mut().map(|scalar| scalar.at(start)).collect();
        let expression = expression(module, shapes, holder, &here)?;
        Some(Known { start, end, expression })
    });
    parts.collect()
}

/// The places of a scalar, read from the start of its function to the end. A large function has tens of thousands, so
/// each one is looked at once.
struct Walk<'a> {
    places: &'a [Place],
    /// The indices in `places` of those that begin further on, the nearest at the end.
    ahead: Vec<usize>,
    /// The indices of those that have begun. The ones that have ended go away when they are the largest.
    begun: BinaryHeap<usize>,
}

impl<'a> Walk<'a> {
    fn of(places: &'a [Place]) -> Self {
        let mut ahead: Vec<usize> = (0..places.len()).collect();
        ahead.sort_by_key(|index| Reverse(places[*index].start));
        Self { places, ahead, begun: BinaryHeap::new() }
    }

    /// Where the scalar is at `offset`, which is never before the one of the last call. It is the last place of the list
    /// when several have it.
    fn at(&mut self, offset: u32) -> Option<Whereabouts> {
        while let Some(next) = self.ahead.pop_if(|next| self.places[*next].start <= offset) {
            self.begun.push(next);
        }
        while let Some(last) = self.begun.peek() {
            let place = self.places[*last];
            if place.end > offset {
                return Some(place.at);
            }
            self.begun.pop();
        }
        None
    }
}

fn dwarf(register: Register) -> DwarfRegister {
    DwarfRegister(register.0)
}

fn add_place(out: &mut Expression, at: Whereabouts) {
    match at {
        Whereabouts::Register(register) => out.op_reg(dwarf(register)),
        Whereabouts::Frame(offset) => out.op_fbreg(offset),
        Whereabouts::FrameAddress(offset) => {
            out.op_fbreg(offset);
            out.op(dw::DW_OP_stack_value);
        }
    }
}

/// The place of the variable when the scalars of `holder` are at `scalars`; none when no scalar is anywhere.
fn expression(
    module: &Module,
    shapes: &[ShapeLayout],
    holder: &Holder,
    scalars: &[Option<Whereabouts>],
) -> Option<Expression> {
    let mut out = Expression::new();
    if !holder.path.is_empty() {
        follow(&mut out, module, shapes, holder, (*scalars.first()?)?)?;
        return Some(out);
    }
    if let [one] = scalars {
        add_place(&mut out, (*one)?);
        return Some(out);
    }
    scalars.iter().any(Option::is_some).then_some(())?;
    let layout = ValueLayout::of(module, &holder.ty);
    let mut done = 0;
    for (part, at) in layout.parts.iter().zip(scalars) {
        // What is between two scalars is nowhere.
        if part.offset > done {
            out.op_piece(u64::from(part.offset - done));
        }
        if let Some(at) = at {
            add_place(&mut out, *at);
        }
        out.op_piece(u64::from(size(part.scalar)));
        done = part.offset + size(part.scalar);
    }
    if layout.size > done {
        out.op_piece(u64::from(layout.size - done));
    }
    Some(out)
}

/// The address of the field that the path of `holder` leads to, from the object that `at` points to.
fn follow(
    out: &mut Expression,
    module: &Module,
    shapes: &[ShapeLayout],
    holder: &Holder,
    at: Whereabouts,
) -> Option<()> {
    let mut offsets = Vec::new();
    for step in 0..holder.path.len() {
        let Type::Struct(shape) = module.type_at(&holder.ty, &holder.path[..step])? else { return None };
        offsets.push(shapes.get(*shape as usize)?.fields.get(holder.path[step] as usize)?.offset);
    }
    let (first, rest) = offsets.split_first()?;
    match at {
        Whereabouts::Register(register) => out.op_breg(dwarf(register), i64::from(*first)),
        Whereabouts::Frame(offset) => {
            out.op_fbreg(offset);
            out.op_deref();
            out.op_plus_uconst(u64::from(*first));
        }
        Whereabouts::FrameAddress(offset) => out.op_fbreg(offset + i64::from(*first)),
    }
    for offset in rest {
        out.op_deref();
        out.op_plus_uconst(u64::from(*offset));
    }
    Some(())
}

fn size(scalar: Scalar) -> u32 {
    match scalar {
        Scalar::I8 => 1,
        Scalar::I16 => 2,
        Scalar::I32 | Scalar::F32 => 4,
        Scalar::I64 | Scalar::F64 => 8,
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, Register, Walk, Whereabouts};

    fn place(start: u32, end: u32, register: u16) -> Place {
        Place { start, end, at: Whereabouts::Register(Register(register)) }
    }

    /// The registers where a scalar with these places is, at each offset up to 10.
    fn registers(places: &[Place]) -> Vec<Option<u16>> {
        let mut walk = Walk::of(places);
        let register = |at| match at {
            Whereabouts::Register(register) => Some(register.0),
            Whereabouts::Frame(_) | Whereabouts::FrameAddress(_) => None,
        };
        (0..10).map(|offset| walk.at(offset).and_then(register)).collect()
    }

    #[test]
    fn the_last_place_of_the_list_counts_where_several_have_the_scalar() {
        let none = None;
        // The places come in any order, one is inside another, and one has no code.
        let places = [place(2, 8, 1), place(4, 6, 2), place(0, 3, 3), place(5, 5, 4)];
        let found = registers(&places);
        let wanted = [Some(3), Some(3), Some(3), Some(1), Some(2), Some(2), Some(1), Some(1), none, none];
        assert_eq!(found, wanted);
        assert_eq!(registers(&[]), [none; 10]);
    }

    #[test]
    fn the_places_of_a_large_function_are_read_in_one_go() {
        const COUNT: u32 = 400_000;
        let places: Vec<Place> = (0..COUNT).map(|index| place(index, index + 1, (index % 7) as u16)).collect();
        let mut walk = Walk::of(&places);
        for index in 0..COUNT {
            assert_eq!(walk.at(index), Some(places[index as usize].at));
        }
        assert_eq!(walk.at(COUNT), None);
    }
}
