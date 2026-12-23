//! Exceptions (009 FR-011): `throw`, and `try` with its `catch` and its `finally`.
//!
//! A `finally` is lowered once for each way out of its `try`: the end of the code, an error, a `return` and each jump.
//! So the path that throws nothing goes from the `try` to its `finally` without a test of how it got there (005 FR-006).

use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{BlockStmt, CatchClause, Expr, TryStmt};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::well_known;

use crate::body::Var;
use crate::captures::names;
use crate::context::{FunctionCx, Lower};
use crate::destructure::Mode;
use crate::exprs::bare;

/// A way out of a statement that is not its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exit {
    /// To a block of the statement at this place among the ones a jump can name.
    Jump { block: BlockId, target: usize },
    /// Out of the function.
    Return,
    /// Out of a generator that its caller ends.
    Ended,
    /// Out of an `async` function, whose promise follows another one, of this type of [`FunctionCx::followed`].
    Follow(usize),
}

/// A `try` with a `finally`, while the code that the `finally` follows is lowered.
#[derive(Debug)]
pub(crate) struct Cleanup {
    /// How many statements that a jump can name are around it.
    depth: usize,
    /// The ways out that something takes, each with the block that runs the `finally` for it.
    exits: Vec<(Exit, BlockId)>,
    /// What each `return` gives, kept while the `finally` runs.
    results: Vec<(Exit, Var)>,
}

impl FunctionCx<'_, '_> {
    pub fn throw(&mut self, error: &Expr) -> Lower<()> {
        let value = self.expr(error)?;
        if self.ty(value) == Type::Undefined && self.checked(error)? == well_known::NEVER {
            self.body.end(Op::Unreachable);
            return Ok(());
        }
        if matches!(bare(error), Expr::New(_)) {
            let object = self.pointer_in(value)?;
            self.body.end(Op::Throw(object));
            return Ok(());
        }
        self.raise(value, error.span())
    }

    /// Throws `value`, which may be of any type: that of a caught value says nothing, and an object type does not say the
    /// class of its objects.
    pub fn raise(&mut self, value: Value, span: Span) -> Lower<()> {
        let object = self.pointer_in(value)?;
        let shape = self.error_shape(span)?;
        let checked = self.body.emit(Op::CheckedCast { value: object, shape }, Type::Struct(shape));
        let checked = self.cast(checked, &Type::Ptr);
        self.body.end(Op::Throw(checked));
        Ok(())
    }

    /// The pointer that `value` is or holds.
    fn pointer_in(&mut self, value: Value) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) => self.per_member(value, &Type::Ptr, |f, inner, _| Ok(Some(f.pointer(inner)))),
            _ => Ok(self.pointer(value)),
        }
    }

    /// `value` as a pointer; a value that is held in another way is of no class, like `undefined`.
    fn pointer(&mut self, value: Value) -> Value {
        let ty = self.ty(value);
        let held = ty.is_object() || matches!(ty, Type::Str | Type::Null);
        let value = if held { value } else { self.undefined() };
        self.cast(value, &Type::Ptr)
    }

    /// The shape of the class `Error`.
    fn error_shape(&mut self, span: Span) -> Lower<u32> {
        let shared = self.cx.shared;
        let of = |class: usize| {
            let class = &shared.program.classes[class];
            class.name == "Error" && shared.program.declares_errors(class.file)
        };
        if let Some(key) = shared.instances.classes.iter().position(|instance| of(instance.class))
            && let Type::Struct(shape) = self.cx.class_type(key, span)?
        {
            return Ok(shape);
        }
        // In a program without the class only the runtime makes errors.
        match self.cx.shape("@error.Error", Vec::new()) {
            Type::Struct(shape) => Ok(shape),
            _ => self.fail(span, "a `throw` here"),
        }
    }

    pub fn try_statement(&mut self, stmt: &TryStmt) -> Lower<()> {
        let next = self.body.block();
        let Some(finalizer) = &stmt.finalizer else {
            self.attempt(stmt, next)?;
            self.body.go_to(next);
            return Ok(());
        };
        let ended = self.body.block();
        self.with_cleanup(|f| f.attempt(stmt, ended), |f, _| f.block(&finalizer.stmts))?;
        self.body.go_to(ended);
        self.block(&finalizer.stmts)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Lowers `run`, which ends in blocks of its own, and `finish` once for each other way out of it: an error, which it
    /// gets, a `return` and each jump.
    pub fn with_cleanup(
        &mut self,
        run: impl FnOnce(&mut Self) -> Lower<()>,
        finish: impl Fn(&mut Self, Option<Value>) -> Lower<()>,
    ) -> Lower<()> {
        let (failed, error) = self.join(Type::Ptr);
        self.cleanups.push(Cleanup { depth: self.targets.len(), exits: Vec::new(), results: Vec::new() });
        let outer = self.body.handler.replace(failed);
        run(self)?;
        self.body.handler = outer;
        let cleanup = self.cleanups.pop();
        self.body.go_to(failed);
        finish(self, Some(error))?;
        self.body.end(Op::Throw(error));
        if let Some(Cleanup { exits, results, .. }) = cleanup {
            for (exit, block) in exits {
                self.body.go_to(block);
                finish(self, None)?;
                let result = results.iter().find(|(of, _)| *of == exit);
                let value = result.map(|(_, result)| self.body.get(*result));
                self.leave_by(exit, value)?;
            }
        }
        Ok(())
    }

    /// The block of a `try` and its `catch`, which end in `next`.
    fn attempt(&mut self, stmt: &TryStmt, next: BlockId) -> Lower<()> {
        let Some(clause) = &stmt.handler else { return self.block_to(&stmt.block, next) };
        let (caught, error) = self.join(Type::Ptr);
        let outer = self.body.handler.replace(caught);
        self.block_to(&stmt.block, next)?;
        self.body.handler = outer;
        self.body.go_to(caught);
        self.caught(clause, error)?;
        self.block_to(&clause.body, next)
    }

    fn block_to(&mut self, block: &BlockStmt, next: BlockId) -> Lower<()> {
        self.block(&block.stmts)?;
        self.body.jump(next);
        Ok(())
    }

    /// Gives the binding of a `catch` the error.
    fn caught(&mut self, clause: &CatchClause, error: Value) -> Lower<()> {
        let Some(param) = &clause.param else { return Ok(()) };
        for ident in names(param) {
            self.open(ident)?;
        }
        self.at(param.span(), |f| f.bind(param, error, &[], Mode::Declare))
    }

    /// Leaves by `exit`, with the result of the function `value` when it returns one, through the `finally` blocks on
    /// the way.
    pub fn leave_by(&mut self, exit: Exit, value: Option<Value>) -> Lower<()> {
        let crosses = |cleanup: &Cleanup| match exit {
            Exit::Jump { target, .. } => target < cleanup.depth,
            Exit::Return | Exit::Ended | Exit::Follow(_) => true,
        };
        let Some(mut cleanup) = self.cleanups.pop_if(|cleanup| crosses(cleanup)) else {
            match exit {
                Exit::Jump { block, .. } => self.body.jump(block),
                Exit::Return | Exit::Ended => self.end_code(value)?,
                Exit::Follow(_) => self.follow(value)?,
            }
            return Ok(());
        };
        if let Some(value) = value {
            let known = cleanup.results.iter().find(|(of, _)| *of == exit).map(|(_, var)| *var);
            let result = known.unwrap_or_else(|| {
                let var = self.body.var(self.body.type_of(value).clone());
                cleanup.results.push((exit, var));
                var
            });
            self.body.set(result, value);
        }
        let known = cleanup.exits.iter().find(|(known, _)| *known == exit).map(|(_, block)| *block);
        let block = known.unwrap_or_else(|| {
            let block = self.body.block();
            cleanup.exits.push((exit, block));
            block
        });
        self.cleanups.push(cleanup);
        self.body.jump(block);
        Ok(())
    }
}
