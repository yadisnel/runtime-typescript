//! The chains of `map` and `filter` that the analysis fuses (`contracts/inlining.md`): one loop over the first array,
//! which runs every function of the chain for an element before the next one and makes the last array only.

use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::{Body, Node, peel};
use rtc_ir::inst::IntCond;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{CallExpr, Callee, Decl, Expr, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_types::ir::SymbolId;

use crate::body::Var;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;

/// A call of a chain, before its function has a value.
struct Link<'s> {
    /// The function written as its argument.
    function: &'s Expr,
    /// The type of the array it takes.
    takes: Type,
    /// The type of the elements it gives.
    gives: Type,
    is_filter: bool,
    span: Span,
}

/// A call of a chain inside the loop.
struct Stage {
    closure: Value,
    gives: Type,
    /// For what comes after a filter, the position of the last element that the filter let through.
    position: Option<Var>,
    is_filter: bool,
    span: Span,
}

impl FunctionCx<'_, '_> {
    /// The value of `call` when it ends a chain that runs as one loop.
    pub fn fused(&mut self, call: &CallExpr) -> Lower<Option<Value>> {
        let node = Node::new(self.cx.file, call.span);
        let Some(length) = self.cx.shared.analysis.chains.get(&node).copied() else { return Ok(None) };
        let mut links = Vec::new();
        let (mut call, mut region) = (call, None);
        let source = loop {
            let Some((symbol, link)) = self.fusible(call)? else { return Ok(None) };
            region = region.or(self.result_region(symbol, call.span));
            links.push(link);
            let list = &*call.args[0].expr;
            match peel(list) {
                Expr::Call(before) if links.len() < length => call = before,
                _ => break list,
            }
        };
        let Some(region) = region else { return Ok(None) };
        links.reverse();
        let span = source.span();
        let list = self.expr(source)?;
        let list = self.convert(list, &links[0].takes, span)?;
        self.one_loop(list, &links, region).map(Some)
    }

    /// What `call`, of `map` or `filter`, is, with the function it calls; none when it may call more than one.
    fn fusible<'s>(&mut self, call: &'s CallExpr) -> Lower<Option<(SymbolId, Link<'s>)>> {
        let Callee::Expr(callee) = &call.callee else { return Ok(None) };
        let callee = bare(callee);
        let (Some(symbol), [_, function]) = (self.cx.named(callee), &call.args[..]) else { return Ok(None) };
        let lists = self.cx.given_each(call.span);
        let [given] = lists.as_slice() else { return Ok(None) };
        let through = self.cx.chosen(callee, call.span);
        let (name, ty) = self.function_named(symbol, (given, through.as_ref()), callee.span())?;
        self.may_go(&name);
        let signature = self.cx.signature_of(ty, callee.span())?;
        let (Some(takes), Type::Array(result)) = (signature.params.into_iter().next(), signature.ret) else {
            return Ok(None);
        };
        if !matches!(takes, Type::Array(_)) {
            return Ok(None);
        }
        let is_filter = self.cx.program().symbols[symbol].name == "filter";
        let link = Link { function: &function.expr, takes, gives: *result, is_filter, span: call.span };
        Ok(Some((symbol, link)))
    }

    /// Where the function `symbol` of the library makes the array it gives.
    fn result_region(&self, symbol: SymbolId, call: Span) -> Option<Region> {
        let shared = self.cx.shared;
        let id = *shared.functions.get(&symbol)?;
        let info = &shared.model.functions[id];
        let Body::Block(stmts) = info.body else { return None };
        let made = stmts.iter().find_map(|stmt| match stmt {
            Stmt::Decl(Decl::Var(var)) => var.decls.iter().find_map(|decl| match decl.init.as_deref().map(peel) {
                Some(Expr::Array(array)) => Some(array.span),
                _ => None,
            }),
            _ => None,
        })?;
        let node = Node::new(info.node.file, made);
        let escape = &shared.analysis.escape;
        let is_for_requests = self.cx.is_for_requests(id, call);
        let made = if is_for_requests { &escape.for_requests.allocations } else { &escape.allocations };
        made.get(&(node, AllocationKind::Array)).map(|found| found.region)
    }

    fn one_loop(&mut self, list: Value, links: &[Link<'_>], region: Region) -> Lower<Value> {
        let mut stages = Vec::with_capacity(links.len());
        let mut position = None;
        for link in links {
            let closure = self.expr(link.function)?;
            stages.push(Stage {
                closure,
                gives: link.gives.clone(),
                position,
                is_filter: link.is_filter,
                span: link.span,
            });
            if link.is_filter {
                let count = self.body.var(Type::I64);
                let start = self.int(Type::I64, -1);
                self.body.set(count, start);
                position = Some(count);
            }
        }
        let (Some(first), Some(end)) = (links.first(), links.last()) else {
            return self.fail(Span::default(), "a chain without calls");
        };
        let Type::Array(element) = &first.takes else { return self.fail(first.span, "a chain over this value") };
        let none = self.int(Type::I64, 0);
        let made = self.new_array(&end.gives, none, region);
        let length = self.length(list);
        self.each_index(list, 0, |f, at, next, exit| {
            // An array that grows gives no more elements.
            let (inside, more) = (f.body.block(), f.compare(IntCond::Slt, at, length));
            f.body.branch(more, inside, exit);
            f.body.go_to(inside);
            let mut value = f.element(list, at, element);
            for (index, stage) in stages.iter().enumerate() {
                let counts = stages.get(index + 1).and_then(|following| following.position);
                value = f.stage(stage, (value, at), counts, next)?;
            }
            f.push(made, value);
            Ok(())
        })?;
        Ok(made)
    }

    /// What `stage` gives for `value`, the element at `at` of the first array; a filter that refuses it goes on at
    /// `next` and one that takes it adds one to `count`.
    fn stage(&mut self, stage: &Stage, (value, at): (Value, Value), count: Option<Var>, next: BlockId) -> Lower<Value> {
        let Type::Closure(signature) = self.ty(stage.closure) else {
            return self.fail(stage.span, "a chain with this function");
        };
        let at = stage.position.map_or(at, |position| self.body.get(position));
        let mut args = Vec::new();
        for (param, position) in signature.params.iter().zip([false, true]) {
            let given = if position { self.as_number(at) } else { value };
            args.push(self.convert(given, param, stage.span)?);
        }
        let result = self.call_op(Op::CallIndirect { closure: stage.closure, args }, signature.ret.clone());
        if !stage.is_filter {
            return self.convert(result, &stage.gives, stage.span);
        }
        let taken = self.truthy(result, stage.span)?;
        let kept = self.body.block();
        self.body.branch(taken, kept, next);
        self.body.go_to(kept);
        if let Some(count) = count {
            let before = self.body.get(count);
            let after = self.following(before);
            self.body.set(count, after);
        }
        // The function may be a type guard, as for `filter` itself.
        let value = self.accepted_by_guard(value, stage.span)?;
        self.convert(value, &stage.gives, stage.span)
    }
}
