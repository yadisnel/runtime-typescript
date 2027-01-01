//! What each function of the model uses: the names, the members, the calls, the functions and classes written in it,
//! its literals and its loops.

use rtc_swc::ast::{CallExpr, Callee, Expr, ExprOrSpread, NewExpr, ObjectLit, OptCall, RestPat, Stmt, TaggedTpl};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::model::{ClassId, FunctionId, Node};

/// A call, in any of its forms.
#[derive(Clone, Copy, Debug)]
pub enum CallForm<'p> {
    /// `f(…)`.
    Call(&'p CallExpr),
    /// `f?.(…)` or `o?.m(…)`.
    Optional(&'p OptCall),
    /// `new C(…)`.
    New(&'p NewExpr),
    /// ``tag`…` ``.
    Tagged(&'p TaggedTpl),
}

/// A call of a function.
#[derive(Clone, Copy, Debug)]
pub struct CallSite<'p> {
    /// The call's node.
    pub node: Node,
    /// The call.
    pub form: CallForm<'p>,
    /// How many loops of its function are around it.
    pub loops: u32,
}

impl<'p> CallSite<'p> {
    /// What it calls; none for `super(…)` and `import(…)`.
    #[must_use]
    pub fn callee(&self) -> Option<&'p Expr> {
        match self.form {
            CallForm::Call(call) => match &call.callee {
                Callee::Expr(callee) => Some(callee),
                Callee::Super(_) | Callee::Import(_) => None,
            },
            CallForm::Optional(call) => Some(&call.callee),
            CallForm::New(new) => Some(&new.callee),
            CallForm::Tagged(tagged) => Some(&tagged.tag),
        }
    }

    /// Where it is written.
    #[must_use]
    pub fn span(&self) -> Span {
        self.node.span()
    }

    /// Whether it is `super(…)`.
    #[must_use]
    pub fn is_super(&self) -> bool {
        matches!(self.form, CallForm::Call(call) if matches!(call.callee, Callee::Super(_)))
    }

    /// Whether it is a `new`.
    #[must_use]
    pub fn is_new(&self) -> bool {
        matches!(self.form, CallForm::New(_))
    }

    /// Its arguments; those of a tagged template are its expressions.
    #[must_use]
    pub fn arguments(&self) -> Vec<&'p Expr> {
        let plain = |args: &'p [ExprOrSpread]| args.iter().map(|a| a.expr.as_ref()).collect();
        match self.form {
            CallForm::Call(call) => plain(&call.args),
            CallForm::Optional(call) => plain(&call.args),
            CallForm::New(new) => plain(new.args.as_deref().unwrap_or_default()),
            CallForm::Tagged(tagged) => tagged.tpl.exprs.iter().map(Box::as_ref).collect(),
        }
    }
}

/// How a name is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameUse {
    /// As a value: read, passed, stored.
    Value,
    /// Called, or made an instance of with `new`.
    Called,
    /// As the object of a member access.
    Object,
    /// As the right side of `instanceof`, or the base of a class.
    Class,
    /// Assigned to.
    Written,
}

/// How a member is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberUseKind {
    /// Read.
    Read,
    /// Called.
    Called,
    /// Assigned to.
    Written,
}

/// A use of a member of an object.
#[derive(Clone, Debug)]
pub struct MemberUse {
    /// The access's node.
    pub node: Node,
    /// The member's name.
    pub name: String,
    /// The type of the object, if the checker gave it one.
    pub receiver: Option<TypeId>,
    /// The binding that holds the object, when the object is written as its name.
    pub binding: Option<SymbolId>,
    /// How it is used.
    pub kind: MemberUseKind,
    /// Whether it is read from `super`.
    pub on_super: bool,
    /// Whether the object is the `this` of a member of a class.
    pub on_instance: bool,
    /// Whether the object is written `this`, or it is read from `super`.
    pub on_this: bool,
    /// The export it is, when the object is a module's (`import * as ns`).
    pub export: Option<SymbolId>,
}

/// A loop of a function.
#[derive(Clone, Copy, Debug)]
pub struct LoopSite<'p> {
    /// The loop's node.
    pub node: Node,
    /// The loop.
    pub stmt: &'p Stmt,
}

/// What a function uses, nested functions apart.
#[derive(Clone, Debug, Default)]
pub struct Uses<'p> {
    /// The bindings it names; the names of the standard library are left out.
    pub names: Vec<(SymbolId, NameUse)>,
    /// The bindings it reads as values, each with where, for the type arguments that the place gives a generic function.
    pub values: Vec<(SymbolId, Span)>,
    /// The bindings that it gives to another one as they are, as `const old = current;` and the statement
    /// `current = old;` do: the one that is read and the one that gets its value.
    pub copies: Vec<(SymbolId, SymbolId)>,
    /// The members it uses.
    pub members: Vec<MemberUse>,
    /// Its calls.
    pub calls: Vec<CallSite<'p>>,
    /// The components its JSX elements name, which the element calls.
    pub components: Vec<SymbolId>,
    /// The functions written in it as values: arrows, function expressions, members of object literals.
    pub functions: Vec<FunctionId>,
    /// The classes declared in it.
    pub classes: Vec<ClassId>,
    /// Its object literals, each with its file.
    pub objects: Vec<(usize, &'p Expr, &'p ObjectLit)>,
    /// The rests of its object patterns, each with its file: a rest makes an object.
    pub rests: Vec<(usize, &'p RestPat)>,
    /// Its string literals.
    pub strings: Vec<(Node, String)>,
    /// Its loops, outer ones first.
    pub loops: Vec<LoopSite<'p>>,
    /// Whether it uses `this` or `super`.
    pub uses_this: bool,
    /// Whether it writes a property by a key whose names are not known, as one of a generic type.
    pub writes_any: bool,
}
