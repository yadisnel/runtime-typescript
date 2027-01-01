//! The back end of release builds: each module of the IR becomes the text of LLVM IR, and LLVM joins them with
//! the bitcode of the runtime, optimizes them as one program and gives the machine code.
#![forbid(unsafe_code)]

mod calls;
mod debug;
mod elf;
mod func;
mod insts;
mod lines;
mod link;
mod machine;
mod memory;
mod module;
mod options;
mod program;
mod text;
mod thin;
mod unions;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Once;

use rtc_codegen_common::backend::{Backend, CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::parallel::in_parallel;
use rtc_codegen_common::program::NAME;
use rtc_codegen_common::rt_lines::{self, LineFragment};
use rtc_codegen_common::type_tables::TypeFragment;
use rtc_ir::{Module, Program};
use rtc_llvm_sys::{Form, Llvm};

use crate::debug::Source;
use crate::elf::Object;
use crate::link::{Input, Tools, unit_name};
use crate::machine::Cpu;
use crate::module::{ModuleCx, Places, most_places};

pub use crate::options::{LlvmBackend, Lto, Matches, Profile, Runtime};

/// How the name of an object starts that has code of any module.
pub const UNIT: &str = "@unit";

/// The program `name` of LLVM that comes with the `rustc` whose library a build of rt for development loads.
#[must_use]
pub fn tool(name: &str) -> Option<PathBuf> {
    rtc_llvm_sys::tool(name)
}

/// LLVM and the processor of a build.
fn tools(options: &CodegenOptions) -> Result<(Llvm, Cpu), CodegenError> {
    let llvm = Llvm::load().map_err(|message| CodegenError::new("LLVM", message))?;
    Ok((llvm, Cpu::of(llvm, options)?))
}

impl LlvmBackend {
    /// The text of `module`, whose places have the numbers from `first` on.
    fn text(&self, module: &Module, first: u32, cpu: &Cpu) -> Result<(Input, Places), CodegenError> {
        let mut cx = ModuleCx::new(module, first, self.is_loaded);
        for (number, function) in (0..).zip(&module.functions) {
            func::compile(&mut cx, function, number)?;
        }
        let (text, places) = cx.finish(cpu.attributes());
        Ok((Input { name: module.name.clone(), content: text.into_bytes() }, places))
    }

    /// The text of each module of a program, with the numbers of their places one after another.
    fn texts(&self, modules: &[&Module], cpu: &Cpu, workers: usize) -> Result<(Vec<Input>, Vec<Places>), CodegenError> {
        // The number 0 is for code of no place.
        let starts = modules.iter().scan(1_u32, |next, module| {
            let first = *next;
            *next = next.saturating_add(most_places(module));
            Some((*module, first))
        });
        let starts: Vec<(&Module, u32)> = starts.collect();
        let made = in_parallel(&starts, workers, |(module, first)| self.text(module, *first, cpu));
        Ok(made.into_iter().collect::<Result<Vec<_>, _>>()?.into_iter().unzip())
    }
}

impl LlvmBackend {
    /// The text of LLVM IR of `module`, as rt writes it.
    ///
    /// # Errors
    ///
    /// What the back end refuses.
    pub fn ir(&self, module: &Module, options: &CodegenOptions) -> Result<String, CodegenError> {
        let (_, cpu) = tools(options)?;
        Ok(String::from_utf8_lossy(&self.text(module, 1, &cpu)?.0.content).into_owned())
    }

    /// The assembly of `module`, optimized by itself.
    ///
    /// # Errors
    ///
    /// What the back end refuses.
    pub fn assembly(&self, module: &Module, options: &CodegenOptions) -> Result<String, CodegenError> {
        let (llvm, cpu) = tools(options)?;
        let (input, _) = self.text(module, 1, &cpu)?;
        let tools = Tools { llvm, cpu: &cpu, workers: 1 };
        let text = link::single(tools, &input, "default<O3>", Form::Assembly)?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }

    /// Tells LLVM where the profile is, which is an option of the whole process: a process builds with one profile.
    fn read_profile(&self, llvm: Llvm) {
        static TOLD: Once = Once::new();
        if let Profile::Use { path, .. } = &self.profile {
            TOLD.call_once(|| llvm.options(&[&format!("-pgo-test-profile-file={}", path.display())]));
        }
    }
}

/// What an object of LLVM has for the rest of the build.
struct Parts {
    /// Its functions, with the places of their code.
    codes: Vec<lines::Code>,
    /// The object without those places.
    bytes: Vec<u8>,
    /// The names that it defines.
    defined: Vec<String>,
}

fn separated(name: &str, bytes: &[u8]) -> Result<Parts, CodegenError> {
    let object = Object::read(bytes);
    let codes = lines::read(&object).map_err(|message| CodegenError::new(name, message))?;
    let defined = object.defined.iter().map(|symbol| symbol.name.clone()).collect();
    Ok(Parts { codes, bytes: object.without_places(), defined })
}

fn types_of(module: &Module) -> Result<TypeFragment, CodegenError> {
    TypeFragment::of(module).map_err(|message| CodegenError::new(&*module.name, message))
}

impl Backend for LlvmBackend {
    fn compile_module(&self, module: &Module, options: &CodegenOptions) -> Result<ObjectFile, CodegenError> {
        let (llvm, cpu) = tools(options)?;
        let (input, places) = self.text(module, 1, &cpu)?;
        let tools = Tools { llvm, cpu: &cpu, workers: options.workers.get() };
        let object = link::single(tools, &input, "default<O3>", Form::Object)?;
        let Parts { codes, bytes, .. } = separated(&module.name, &object)?;
        let source = Source { modules: &[module], places: &[places] };
        let lines = debug::fragments(&source, &codes).pop().unwrap_or_default();
        Ok(ObjectFile { name: module.name.clone(), bytes, lines, types: types_of(module)? })
    }

    fn compile_program_object(
        &self,
        types: &[&TypeFragment],
        program: &Program,
        options: &CodegenOptions,
    ) -> Result<ObjectFile, CodegenError> {
        let (llvm, cpu) = tools(options)?;
        let content = program::text(program, types, cpu.attributes())?.into_bytes();
        let tools = Tools { llvm, cpu: &cpu, workers: options.workers.get() };
        let bytes = link::single(tools, &Input { name: NAME.to_owned(), content }, "default<O3>", Form::Object)?;
        Ok(ObjectFile { name: NAME.to_owned(), bytes, lines: LineFragment::default(), types: TypeFragment::default() })
    }

    fn compile_program(&self, program: &Program, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError> {
        let (llvm, cpu) = tools(options)?;
        let tools = Tools { llvm, cpu: &cpu, workers: options.workers.get() };
        let modules: Vec<&Module> = program.modules.iter().collect();
        let (mut texts, places) = self.texts(&modules, &cpu, tools.workers)?;
        let types = modules.iter().map(|module| types_of(module)).collect::<Result<Vec<_>, _>>()?;
        let fragments: Vec<&TypeFragment> = types.iter().collect();
        let content = program::text(program, &fragments, cpu.attributes())?.into_bytes();
        texts.push(Input { name: NAME.to_owned(), content });
        self.read_profile(llvm);
        let prepared = link::prepare(tools, &texts, self)?;
        let units = if self.lto == Lto::Thin {
            thin::emit(tools, &prepared, !self.profile.is_generated())?
        } else {
            let runtime = self.runtime.as_ref().map(|runtime| &*runtime.bitcode);
            link::whole(tools, (&prepared, runtime), &self.roots(program))?.emit(tools)?
        };

        let (mut objects, mut codes, mut names) = (Vec::new(), Vec::new(), HashSet::new());
        for (number, bytes) in units.iter().enumerate() {
            let name = unit_name(number);
            let Parts { codes: found, bytes, defined } = separated(&name, bytes)?;
            codes.extend(found);
            names.extend(defined);
            objects.push(ObjectFile { name, bytes, lines: LineFragment::default(), types: TypeFragment::default() });
        }
        let source = Source { modules: &modules, places: &places };
        let mut lines = Vec::new();
        for (module, fragment) in modules.iter().zip(debug::fragments(&source, &codes)) {
            let object = debug::object(module, fragment, options.target, |name| names.contains(name))?;
            lines.push(object.lines.clone());
            objects.push(object);
        }
        objects.push(rt_lines::object(&lines.iter().collect::<Vec<_>>(), options.target)?);
        Ok(objects)
    }

    fn name(&self) -> &'static str {
        "llvm"
    }

    fn processor(&self, options: &CodegenOptions) -> String {
        Cpu::own(options)
    }

    fn whole(&self) -> Option<Vec<u8>> {
        Some(self.key())
    }
}
