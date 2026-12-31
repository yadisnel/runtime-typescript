//! The modules and the functions of the IR (`contracts/ir-types.md`).

use crate::constant::Constant;
use crate::inst::{BlockId, Inst, Op, Region, Value};
use crate::types::{Signature, Type};

/// A place of the source: a file of [`Module::files`], a line and a column, both from 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    /// The index of the file in [`Module::files`].
    pub file: u32,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1.
    pub column: u32,
    /// Which of the calls of [`Function::inlined`] brought the code, from 1; 0 for the code of the function itself.
    pub call: u32,
}

/// The modules of a program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// Its modules.
    pub modules: Vec<Module>,
    /// What initializes the modules, once on each core.
    pub initializers: Initializers,
    /// The function that answers a request, which the server calls, in a program that serves: it takes
    /// nothing and gives a promise.
    pub handler: Option<String>,
    /// What the project sets for the program when it runs, as `contracts/program-object.md` writes it.
    pub settings: String,
}

/// The functions that run the top level of the modules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Initializers {
    /// One per module, in their order, when none waits.
    Each(Vec<String>),
    /// The `async` function that runs them all in their order and waits for each one, when one waits.
    Waiting(String),
}

impl Default for Initializers {
    fn default() -> Self {
        Self::Each(Vec::new())
    }
}

/// One module of the program, with everything a back end needs to compile it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// Its name: the path of its file.
    pub name: String,
    /// The files its spans name; code inlined from another module brings its file.
    pub files: Vec<String>,
    /// The shapes, by the index `struct<N>` names.
    pub shapes: Vec<Shape>,
    /// The types of the members of each union, by the index `union<N>` names.
    pub unions: Vec<Vec<Type>>,
    /// The vtables.
    pub vtables: Vec<Vtable>,
    /// The objects made before the program runs, by the index `load_constant` names.
    pub constants: Vec<Constant>,
    /// The module bindings it reads or writes.
    pub globals: Vec<Global>,
    /// The functions of other modules it names.
    pub declarations: Vec<Declaration>,
    /// The runtime functions it calls.
    pub runtime: Vec<RuntimeFunction>,
    /// Its functions.
    pub functions: Vec<Function>,
    /// Whether a read of an array may throw: some list is shown as one of fewer types, and has elements of others.
    pub reads_throw: bool,
}

/// What the names of the files of the standard library start with.
const LIBRARY: &str = "rt:";

/// Whether the code at `span` is of the standard library; `files` are those of its module.
#[must_use]
pub fn is_of_library(files: &[String], span: Span) -> bool {
    files.get(span.file as usize).is_some_and(|file| file.starts_with(LIBRARY))
}

/// The shape of an object: its fields in layout order, those of the superclass first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// The name of the type, for messages.
    pub name: String,
    /// The shape of the superclass.
    pub extends: Option<u32>,
    /// The vtable of the class, when it has overridden methods.
    pub vtable: Option<u32>,
    /// The fields.
    pub fields: Vec<Field>,
}

/// A field of a shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Its type.
    pub ty: Type,
    /// Whether it has a presence bit (`x?: T`).
    pub optional: bool,
}

/// The vtable of a class: its slots in declaration order, those of the superclass first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vtable {
    /// The vtable of the superclass.
    pub extends: Option<u32>,
    /// The slots.
    pub slots: Vec<Slot>,
}

/// A slot of a vtable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The name of the method.
    pub name: String,
    /// The signature of its function, the receiver first.
    pub signature: Signature,
    /// The function, absent for an abstract method.
    pub function: Option<String>,
}

/// A module binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Global {
    /// Its name, unique in the program.
    pub name: String,
    /// Its type.
    pub ty: Type,
    /// Whether another module defines it.
    pub external: bool,
}

/// The signature of a function of another module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    /// Its name, unique in the program.
    pub name: String,
    /// Its signature.
    pub signature: Signature,
}

/// The signature of a runtime function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeFunction {
    /// Its symbol.
    pub name: String,
    /// Its signature.
    pub signature: Signature,
    /// Whether it may allocate, which makes a call to it a safepoint.
    pub safepoint: bool,
    /// Whether it never throws.
    pub nothrow: bool,
}

/// A value with its type: a parameter of a function or of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    /// The value.
    pub value: Value,
    /// Its type.
    pub ty: Type,
}

/// A basic block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// Its parameters.
    pub params: Vec<Param>,
    /// Its instructions, the terminator last.
    pub insts: Vec<Inst>,
}

/// A variable of the source, for the debugger. A variable that takes several values has one of these for each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    /// Its name.
    pub name: String,
    /// The value that holds it, or the object that leads to it.
    pub value: Value,
    /// The fields that lead from the object to the variable: one for the environment of a closure or for the cell of a
    /// variable that a closure writes, and two for a cell in an environment.
    pub path: Vec<u32>,
    /// Which of the calls of [`Function::inlined`] it is a variable of, from 1; 0 for one of the function itself.
    pub call: u32,
}

/// A call whose function runs where the call was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlinedCall {
    /// The name of the function.
    pub function: String,
    /// Where the function is declared.
    pub span: Span,
    /// The place of the call. Its own [`Span::call`] is that of a call before this one.
    pub at: Span,
}

/// Where a function that stops and goes on later puts what lives longer than its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suspends {
    /// The region of the promise of an `async` function, which lives as long as what holds it. The body of a generator
    /// has none: it gives a function that runs it up to its next `yield`.
    pub promise: Option<Region>,
    /// The region of its state, which lives as long as its task or as that function.
    pub state: Region,
}

/// A function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// Its name, unique in the program.
    pub name: String,
    /// Its parameters, which are the values of its entry block.
    pub params: Vec<Param>,
    /// The type of its result; for an `async` function, the promise it returns.
    pub ret: Type,
    /// For an `async` function that still has its `suspend` points, where its promise and its state go.
    pub suspends: Option<Suspends>,
    /// Where it is declared.
    pub span: Span,
    /// The calls whose functions it has the code of, each after the one that brought it.
    pub inlined: Vec<InlinedCall>,
    /// The variables of the source that its values hold. They give no code, so a pass that removes a value removes its
    /// variables with it.
    pub locals: Vec<Local>,
    /// Its blocks; the first one is the entry.
    pub blocks: Vec<Block>,
}

impl Function {
    /// Its signature.
    #[must_use]
    pub fn signature(&self) -> Signature {
        Signature::new(self.params.iter().map(|p| p.ty.clone()).collect(), self.ret.clone())
    }

    /// Its blocks with their numbers.
    pub fn numbered_blocks(&self) -> impl Iterator<Item = (BlockId, &Block)> {
        (0..).map(BlockId).zip(&self.blocks)
    }
}

/// The start of the name of the shape of an `Iterable`. A value of the type is an object of the shape, which stands for a
/// list, or any other object that has an iterator.
pub const ITERABLE: &str = "@iterable.";

/// The [`Module::identity`] of an array of values whose type is not known.
pub const UNKNOWN_ARRAY: &str = "array<(bigint|closure<(rawptr)->void>|f64|i1|i64|ptr|str|symbol|u64|null|undefined)>";

impl Module {
    /// Whether `ty` is the type of an `Iterable`, whose shape does not tell what object a value is.
    #[must_use]
    pub fn is_iterable(&self, ty: &Type) -> bool {
        matches!(ty, Type::Struct(shape) if self.shapes[*shape as usize].name.starts_with(ITERABLE))
    }

    /// The type of what `path` leads to from an object of type `ty`; none when a step is not a field of a shape.
    #[must_use]
    pub fn type_at<'a>(&'a self, ty: &'a Type, path: &[u32]) -> Option<&'a Type> {
        path.iter().try_fold(ty, |ty, field| {
            let Type::Struct(shape) = ty else { return None };
            self.shapes.get(*shape as usize)?.fields.get(*field as usize).map(|field| &field.ty)
        })
    }

    /// The text of `ty`, the same one in every module: the number of a shape or of a union is of this module only.
    #[must_use]
    pub fn identity(&self, ty: &Type) -> String {
        let all = |types: &[Type], between| types.iter().map(|ty| self.identity(ty)).collect::<Vec<_>>().join(between);
        match ty {
            Type::Struct(shape) => self.shapes[*shape as usize].name.clone(),
            Type::Union(id) => format!("({})", all(&self.unions[*id as usize], "|")),
            Type::Array(element) => format!("array<{}>", self.identity(element)),
            Type::Promise(value) => format!("promise<{}>", self.identity(value)),
            Type::Closure(signature) => {
                let rest = if signature.rest { "rest" } else { "" };
                let this = if signature.receiver { "this" } else { "" };
                format!("closure<{this}{rest}({})->{}>", all(&signature.params, ","), self.identity(&signature.ret))
            }
            ty => ty.to_string(),
        }
    }

    /// The signature of the function `name`, of this module or declared in it.
    #[must_use]
    pub fn signature_of(&self, name: &str) -> Option<Signature> {
        let own = self.functions.iter().find(|f| f.name == name).map(Function::signature);
        own.or_else(|| self.declarations.iter().find(|d| d.name == name).map(|d| d.signature.clone()))
    }

    /// How many instructions its functions have.
    #[must_use]
    pub fn size(&self) -> usize {
        self.functions.iter().flat_map(|function| &function.blocks).map(|block| block.insts.len()).sum()
    }

    /// The runtime function `name`.
    #[must_use]
    pub fn runtime_function(&self, name: &str) -> Option<&RuntimeFunction> {
        self.runtime.iter().find(|r| r.name == name)
    }

    /// Whether a value of type `ty` holds pointers the collector follows.
    #[must_use]
    pub fn is_collected(&self, ty: &Type) -> bool {
        match ty {
            Type::Str | Type::BigInt | Type::Symbol | Type::Closure(_) => true,
            Type::Union(id) => self.unions.get(*id as usize).is_some_and(|m| m.iter().any(|t| self.is_collected(t))),
            _ => ty.is_object(),
        }
    }

    /// Whether the collector may run at `inst`: a preemption point, an allocation, or a call that can reach
    /// one.
    #[must_use]
    pub fn is_safepoint(&self, inst: &Inst) -> bool {
        match &inst.op {
            Op::CallRuntime { function, .. } => self.runtime_function(function).is_none_or(|r| r.safepoint),
            Op::Alloc { region, .. } => !matches!(region, Region::Stack | Region::Place),
            Op::PreemptCheck
            | Op::Safepoint
            | Op::Call { .. }
            | Op::CallIndirect { .. }
            | Op::CallVirtual { .. }
            | Op::ArrayPush { .. }
            | Op::PromiseNew { .. }
            | Op::PromiseWait { .. }
            | Op::Begin { .. }
            | Op::Yield { .. }
            | Op::Suspend { .. } => true,
            _ => false,
        }
    }

    /// Whether the runtime makes arrays of the type `ty`: those of strings, and those of values whose type is not known.
    #[must_use]
    pub fn is_made_by_runtime(&self, ty: &Type) -> bool {
        matches!(ty, Type::Array(element) if **element == Type::Str || self.identity(ty) == UNKNOWN_ARRAY)
    }

    /// Whether `inst` can throw, and so may carry an unwind edge.
    #[must_use]
    pub fn can_throw(&self, inst: &Inst) -> bool {
        match &inst.op {
            Op::CallRuntime { function, .. } => !self.runtime_function(function).is_some_and(|r| r.nothrow),
            Op::LoadElem { .. } => self.reads_throw,
            op => op.may_throw(),
        }
    }
}
