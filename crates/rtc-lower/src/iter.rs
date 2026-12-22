//! `for…of` (009 FR-007): over an array it is an index loop that reads the length again at each step, as the iterator
//! of an array does, and over a string a loop over its code points.

use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::{ForHead, ForOfStmt, Pat};
use rtc_swc::common::Spanned;
use rtc_types::intern::{TypeId, well_known};

use crate::captures::names;
use crate::context::{FunctionCx, Lower};
use crate::destructure::Mode;

impl FunctionCx<'_, '_> {
    pub fn for_of(&mut self, labels: Vec<String>, stmt: &ForOfStmt) -> Lower<()> {
        if stmt.is_await {
            return self.fail(stmt.span, "a `for await`");
        }
        let (pat, mode): (&Pat, Mode) = match &stmt.left {
            ForHead::VarDecl(vars) => (&vars.decls[0].name, Mode::Declare),
            ForHead::Pat(pat) => (pat, Mode::Assign),
            ForHead::UsingDecl(using) => return self.fail(using.span, "a `using` in a loop"),
        };
        let types = [self.checked(&stmt.right)?];
        let source = self.expr(&stmt.right)?;
        let step = |f: &mut Self, value: Value, types: &[TypeId], next: BlockId, exit: BlockId| {
            if mode == Mode::Declare {
                // The names of each step are new variables, which the closures of that step keep.
                names(pat).into_iter().try_for_each(|ident| f.open(ident).map(|_| ()))?;
            }
            f.bind(pat, value, types, mode)?;
            f.loop_body(labels, &stmt.body, next, exit)
        };
        match self.ty(source) {
            Type::Array(element) => self.each_index(source, 0, |f, at, next, exit| {
                let value = f.element(source, at, &element);
                let types = f.cx.element_types(&types, 0);
                step(f, value, &types, next, exit)
            }),
            Type::Str => {
                self.each_symbol(source, |f, value, next, exit| step(f, value, &[well_known::STRING], next, exit))
            }
            _ => self.fail(stmt.right.span(), "a `for…of` over this value"),
        }
    }
}
