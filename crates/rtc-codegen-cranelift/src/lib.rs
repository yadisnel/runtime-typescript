//! The back end of development builds: each module of the IR becomes one ELF object through Cranelift, and
//! the modules of a program compile in parallel.
#![forbid(unsafe_code)]

mod calls;
mod clif;
mod exceptions;
mod func;
mod insts;
mod isa;
mod memory;
mod object;
mod program;
mod unions;
mod variables;

use rtc_codegen_common::backend::{Backend, CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::parallel::in_parallel;
use rtc_codegen_common::rt_lines;
use rtc_codegen_common::type_tables::TypeFragment;
use rtc_ir::{Module, Program};

pub use crate::clif::{Clif, clif, write_clif};
use crate::object::ModuleCx;

/// The back end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cranelift;

impl Backend for Cranelift {
    fn compile_module(&self, module: &Module, options: &CodegenOptions) -> Result<ObjectFile, CodegenError> {
        let mut cx = ModuleCx::new(module, options)?;
        let functions = module.functions.iter().map(|f| func::compile(&mut cx, f)).collect::<Result<Vec<_>, _>>()?;
        cx.finish(functions)
    }

    fn compile_program_object(
        &self,
        types: &[&TypeFragment],
        program: &Program,
        options: &CodegenOptions,
    ) -> Result<ObjectFile, CodegenError> {
        program::compile(types, program, options)
    }

    fn compile_program(&self, program: &Program, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError> {
        let compiled = in_parallel(&program.modules, options.workers.get(), |m| self.compile_module(m, options));
        let mut objects = compiled.into_iter().collect::<Result<Vec<_>, _>>()?;
        let fragments: Vec<_> = objects.iter().map(|object| &object.types).collect();
        let lines: Vec<_> = objects.iter().map(|object| &object.lines).collect();
        let last =
            [self.compile_program_object(&fragments, program, options)?, rt_lines::object(&lines, options.target)?];
        objects.extend(last);
        Ok(objects)
    }

    fn name(&self) -> &'static str {
        "cranelift"
    }

    fn processor(&self, options: &CodegenOptions) -> String {
        isa::processor(options)
    }
}
