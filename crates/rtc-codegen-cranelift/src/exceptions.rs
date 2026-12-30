//! Calls that may throw to a block of the function (012 FR-002): each one has a landing pad of its own, which takes the
//! error out of the exception and goes to the block of the unwind edge.

use rtc_codegen_common::runtime::Runtime;
use rtc_cranelift::ir;
use rtc_cranelift::ir::{BlockArg, BlockCall, ExceptionTableData, ExceptionTableItem, InstBuilder, types};

use crate::calls::Callee;
use crate::func::{Codegen, FunctionCx, Parts};

impl FunctionCx<'_, '_> {
    /// Calls `callee` and gives what it returns in registers.
    pub fn invoke(&mut self, callee: Callee, args: &[ir::Value]) -> Codegen<Parts> {
        let Some(edge) = self.unwind.take() else {
            let call = match callee {
                Callee::Direct(function) => self.b.ins().call(function, args),
                Callee::Indirect(signature, code) => self.b.ins().call_indirect(signature, code, args),
            };
            return Ok(self.b.inst_results(call).to_vec());
        };
        let signature = match callee {
            Callee::Direct(function) => self.b.func.dfg.ext_funcs[function].signature,
            Callee::Indirect(signature, _) => signature,
        };
        let returns: Vec<ir::Type> =
            self.b.func.dfg.signatures[signature].returns.iter().map(|r| r.value_type).collect();
        let (next, pad) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(pad);
        let results: Parts = returns.iter().map(|ty| self.b.append_block_param(next, *ty)).collect();
        let exception = self.b.append_block_param(pad, types::I64);
        let given = (0..).zip(&results).map(|(at, _)| BlockArg::TryCallRet(at));
        let pool = &mut self.b.func.dfg.value_lists;
        let normal = BlockCall::new(next, given, pool);
        let thrown = BlockCall::new(pad, [BlockArg::TryCallExn(0)], pool);
        let table = ExceptionTableData::new(signature, normal, [ExceptionTableItem::Default(thrown)]);
        let table = self.b.func.dfg.exception_tables.push(table);
        match callee {
            Callee::Direct(function) => self.b.ins().try_call(function, args, table),
            Callee::Indirect(_, code) => self.b.ins().try_call_indirect(code, args, table),
        };
        self.b.switch_to_block(pad);
        let error = self.runtime_value(Runtime::Catch, &[exception])?;
        self.jump(&edge, Some(error));
        self.b.switch_to_block(next);
        self.unwind = Some(edge);
        Ok(results)
    }
}
