//! The variables of the source that the values of a function hold, for the debugger (017 FR-002).

use rtc_ir::Value;

use crate::body::Var;
use crate::context::{FunctionCx, Receiver};
use crate::places::{CELL_VALUE, Place};

/// What a variable is found from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Origin {
    /// A variable of the body, which takes a value each time it is written.
    Var(Var),
    /// The environment, or `this`.
    Value(Value),
}

/// A variable of the source.
#[derive(Clone, Debug)]
pub(crate) struct Named {
    pub name: String,
    pub origin: Origin,
    /// The fields that lead to it from the object at its origin.
    pub path: Vec<u32>,
    /// The inlined call it is a variable of, as in [`rtc_ir::Local::call`].
    pub call: u32,
}

impl FunctionCx<'_, '_> {
    /// The variables of the function in the order in which the source declares them, and then `this`.
    pub fn named(&self) -> Vec<Named> {
        let mut places: Vec<_> = self.places.iter().collect();
        places.sort_by_key(|(symbol, _)| **symbol);
        let variables = places.into_iter().filter_map(|(symbol, place)| {
            let (origin, path) = match *place {
                Place::Value(var) => (Origin::Var(var), Vec::new()),
                Place::Cell { cell, .. } => (Origin::Var(cell), vec![CELL_VALUE]),
                Place::Captured(field) => (Origin::Value(self.env?), vec![field]),
                Place::CapturedCell { field, .. } => (Origin::Value(self.env?), vec![field, CELL_VALUE]),
                Place::Environment => return None,
            };
            Some(Named { name: self.cx.symbol_name(*symbol), origin, path, call: 0 })
        });
        let this = self.this.and_then(|this| {
            let (origin, path) = match this {
                Receiver::Value(value) => (Origin::Value(value), Vec::new()),
                Receiver::Captured(field) => (Origin::Value(self.env?), vec![field]),
            };
            Some(Named { name: "this".to_owned(), origin, path, call: 0 })
        });
        variables.chain(this).collect()
    }
}
