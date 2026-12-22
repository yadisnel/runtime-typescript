//! The control of the stack (005 FR-018): each call of a recursion looks at the stack that is left before it does
//! anything else, and the last one that fits throws. The stack of the other functions has a bound.

use rtc_ir::{Inst, Op, Program};

use crate::preempt::recursive_functions;
use crate::runtime::declare;

/// The runtime function that looks at the stack.
const CHECK: &str = "rt_stack_check";

/// Adds the check to the entry of every function of `program` that can be called again before it returns.
pub fn add(program: &mut Program) {
    let mut recursive = recursive_functions(program).into_iter();
    for module in &mut program.modules {
        let mut checks = false;
        for function in &mut module.functions {
            if !recursive.next().unwrap_or_default() {
                continue;
            }
            checks = true;
            let op = Op::CallRuntime { function: CHECK.to_owned(), args: Vec::new() };
            let check = Inst { result: None, op, unwind: None, js: None, span: function.span };
            function.blocks[0].insts.insert(0, check);
        }
        if checks {
            declare(module, CHECK);
        }
    }
}
