//! What a function does with its values, in the terms of the connection graph. The syntax tree is read once into this
//! list; the graph is built from it each time the summary of a function it calls changes.

use std::collections::BTreeMap;

use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::escape::graph::{Label, Level, Reason, Var};
use crate::model::{FunctionId, Node};
use crate::natives::Native;

/// What an allocation makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AllocationKind {
    /// An object literal, or a tuple.
    Object,
    /// An array.
    Array,
    /// An instance of a class.
    Instance,
    /// The environment of a function that captures variables.
    Closure,
    /// The cell of a captured variable that is assigned.
    Cell,
    /// The state of an `async` function, which lives as long as its task, or of a generator, with its generator object.
    State,
    /// The promise of an `async` function, which lives as long as what holds the result of the call.
    Promise,
    /// A string made by a concatenation, a template or a conversion.
    String,
    /// What a native function makes.
    Native,
    /// A JSX element.
    Element,
}

impl AllocationKind {
    /// Whether its size is known when the function is compiled, so it can be in the frame.
    #[must_use]
    pub fn has_fixed_size(self) -> bool {
        matches!(self, Self::Object | Self::Instance | Self::Closure | Self::Cell)
    }
}

/// How long the promise a call returns is waited for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// `await` waits for it where it is made.
    Awaited,
    /// The function returns it, so its caller decides.
    Returned,
    /// Nothing says when it ends.
    Floating,
}

/// What a call calls.
#[derive(Clone, Debug)]
pub enum CalleeOp {
    /// Functions of the program: one, or the methods a receiver may have.
    Functions(Vec<FunctionId>),
    /// The value of a node.
    Value(Var),
    /// Native code.
    Native(Native),
}

/// A call.
#[derive(Clone, Debug)]
pub struct CallOp {
    /// What it calls; all of them may run.
    pub callees: Vec<CalleeOp>,
    /// The receiver.
    pub this: Option<Var>,
    /// The value of the function when its name says which one it is and it has an environment.
    pub named: Option<Var>,
    /// The arguments; a spread one stands for all from its position on.
    pub arguments: Vec<Argument>,
    /// The position of the array the caller makes of the arguments a rest parameter takes, the last argument; it is
    /// passed as if it were spread, except to a function whose rest parameter is there.
    pub rest: Option<usize>,
    /// The result.
    pub result: Var,
    /// Where what it throws goes.
    pub thrown: Var,
    /// How its promise is waited for.
    pub join: Join,
}

/// An argument of a call.
#[derive(Clone, Copy, Debug)]
pub struct Argument {
    /// Its value; for a spread one, the array.
    pub value: Var,
    /// Whether it is spread.
    pub spread: bool,
    /// Its type.
    pub ty: Option<TypeId>,
}

/// One thing a function does.
#[derive(Clone, Debug)]
pub enum Op {
    /// The value of the first goes to the second.
    Flow(Var, Var),
    /// The value is stored in the object.
    Store {
        /// The value.
        value: Var,
        /// The object.
        object: Var,
    },
    /// What the object holds is read.
    Load {
        /// The object.
        object: Var,
        /// Where it goes.
        into: Var,
    },
    /// The first lives as long as the second.
    Hold(Var, Var),
    /// The value lives at least so long; with `true`, what it holds too.
    Raise(Var, Level, Reason, bool),
    /// The value is this function.
    Function(Var, FunctionId),
    /// The value may be any function.
    Unknown(Var),
    /// The value holds nothing: it is a text or a number.
    Bare(Var),
    /// A call.
    Call(CallOp),
}

/// An allocation of a function.
#[derive(Clone, Copy, Debug)]
pub struct SiteOp {
    /// The node that holds what it makes.
    pub var: Var,
    /// Its node in the typed IR.
    pub node: Node,
    /// What it makes.
    pub kind: AllocationKind,
    /// Whether a loop of the function is around it.
    pub in_loop: bool,
}

/// What a function does with its values.
#[derive(Clone, Debug, Default)]
pub struct Flow {
    /// The number of nodes the operations name.
    pub vars: usize,
    /// The nodes its callers see.
    pub labels: Vec<(Label, Var)>,
    /// The operations.
    pub ops: Vec<Op>,
    /// The allocations.
    pub sites: Vec<SiteOp>,
    /// The node every value of a function that suspends must outlive: its task, or its generator object.
    pub frame: Option<Var>,
    /// Those of its variables that the functions inside it capture.
    pub captured: Vec<SymbolId>,
    /// The nodes of its own variables.
    pub variables: BTreeMap<SymbolId, Var>,
}
