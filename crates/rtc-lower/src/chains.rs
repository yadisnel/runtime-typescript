//! Optional chains: `a?.b.c(d)` gives `undefined` at the first `?.` whose left side is `null` or
//! `undefined`, without evaluating the rest.

use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::{Expr, OptChainBase, OptChainExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::ir::SymbolId;

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower};
use crate::stack_places::place_in_stack;
use crate::types::is_unit;

impl FunctionCx<'_, '_> {
    pub fn chain(&mut self, expr: &Expr) -> Lower<Value> {
        let ty = self.type_at(expr)?;
        let (join, out) = self.join(ty.clone());
        let exit = self.body.block();
        let value = self.link(expr, exit)?;
        self.keep(value, &ty, join, expr.span())?;
        self.body.go_to(exit);
        let undefined = self.undefined();
        self.keep(undefined, &ty, join, expr.span())?;
        self.body.go_to(join);
        Ok(out)
    }

    /// The value of a link of a chain, whose missing values go to `exit`.
    fn link(&mut self, expr: &Expr, exit: BlockId) -> Lower<Value> {
        match expr {
            Expr::OptChain(chain) => self.at(chain.span, |f| {
                f.body.span = f.cx.span(place_in_stack(expr));
                f.optional_link(chain, exit)
            }),
            Expr::TsNonNull(inner) => {
                let value = self.link(&inner.expr, exit)?;
                self.assert_present(value, inner.span)
            }
            _ => self.expr(expr),
        }
    }

    fn optional_link(&mut self, chain: &OptChainExpr, exit: BlockId) -> Lower<Value> {
        match &*chain.base {
            OptChainBase::Member(member) => {
                let object = self.link(&member.obj, exit)?;
                let object = self.go_on(object, chain.optional, exit, member.obj.span())?;
                let reference = self.member_reference(member, object)?;
                let value = self.load(&reference, member.span)?;
                self.only_as_read(value, member.span)?;
                Ok(value)
            }
            OptChainBase::Call(call) => {
                let arguments = Arguments { args: &call.args, span: call.span, by_native: false, texts: None };
                let method = match &*call.callee {
                    Expr::OptChain(callee) => match &*callee.base {
                        OptChainBase::Member(member) => Some((member, callee.optional)),
                        OptChainBase::Call(_) => None,
                    },
                    Expr::Member(member) => Some((member, false)),
                    _ => None,
                };
                if let Some((member, optional)) = method {
                    let object = self.link(&member.obj, exit)?;
                    let object = self.go_on(object, optional, exit, member.obj.span())?;
                    return self.call_member(member, object, &call.callee, &arguments, |f, callee| {
                        f.go_on(callee, chain.optional, exit, call.span)
                    });
                }
                if let Some(symbol) = self.core_member(&call.callee)
                    && let [receiver, args @ ..] = call.args.as_slice()
                {
                    let object = self.link(&receiver.expr, exit)?;
                    let object = self.go_on(object, chain.optional, exit, receiver.expr.span())?;
                    let arguments = Arguments { args, span: call.span, by_native: false, texts: None };
                    return self.call_declared(symbol, Some(object), &call.callee, &arguments);
                }
                let callee = self.link(&call.callee, exit)?;
                let callee = self.go_on(callee, chain.optional, exit, call.callee.span())?;
                self.call_value(callee, &call.callee, &arguments)
            }
        }
    }

    /// The function of the language core that `callee` names. In a chain it is a member, whose receiver is its first
    /// argument.
    pub fn core_member(&self, callee: &Expr) -> Option<SymbolId> {
        let symbol = self.cx.named(callee).filter(|symbol| self.cx.is_function(*symbol))?;
        let program = self.cx.program();
        program.declares_natives(program.symbols[symbol].file).then_some(symbol)
    }

    /// `value` without `null` and `undefined`: at a `?.` they go to `exit`, and elsewhere the checker saw that it is
    /// neither.
    fn go_on(&mut self, value: Value, optional: bool, exit: BlockId, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        if optional && self.cx.members(&ty).iter().any(is_unit) {
            let next = self.body.block();
            let absent = self.holds(value, is_unit);
            self.body.branch(absent, exit, next);
            self.body.go_to(next);
            if is_unit(&ty) {
                return Ok(self.never(Type::Undefined));
            }
        }
        self.present(value, span)
    }
}
