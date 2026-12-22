//! The back end of development builds (012): each module of the IR of 009 becomes one ELF object through Cranelift, and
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

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use rtc_codegen_common::backend::{Backend, CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::rt_lines;
use rtc_codegen_common::type_tables::TypeFragment;
use rtc_ir::{Initializers, Module, Program};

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
        initializers: &Initializers,
        options: &CodegenOptions,
    ) -> Result<ObjectFile, CodegenError> {
        program::compile(types, initializers, options)
    }

    fn compile_program(&self, program: &Program, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError> {
        let compiled = in_parallel(&program.modules, options.workers.get(), |m| self.compile_module(m, options));
        let mut objects = compiled.into_iter().collect::<Result<Vec<_>, _>>()?;
        let fragments: Vec<_> = objects.iter().map(|object| &object.types).collect();
        let lines: Vec<_> = objects.iter().map(|object| &object.lines).collect();
        let last = [
            self.compile_program_object(&fragments, &program.initializers, options)?,
            rt_lines::object(&lines, options.target)?,
        ];
        objects.extend(last);
        Ok(objects)
    }

    fn name(&self) -> &'static str {
        "cranelift"
    }
}

/// What `work` gives for each item, in their order, with up to `workers` threads.
fn in_parallel<T: Sync, R: Send>(items: &[T], workers: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    thread::scope(|scope| {
        for _ in 0..workers.min(items.len()) {
            scope.spawn(|| {
                while let Some((at, item)) = {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    items.get(at).map(|item| (at, item))
                } {
                    let result = work(item);
                    done.lock().unwrap_or_else(PoisonError::into_inner).push((at, result));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}
