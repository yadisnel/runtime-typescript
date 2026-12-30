//! The whole program in LLVM (052 FR-005): each module is optimized by itself, they are joined and optimized as one, and
//! the machine code comes out in units, each one in a thread. How many units there are depends on the program only, so the
//! output is the same with any number of threads.

use std::collections::HashSet;

use rtc_codegen_common::backend::CodegenError;
use rtc_codegen_common::parallel::in_parallel;
use rtc_llvm_sys::{Context, Form, Linkage, Llvm, Module, PassOptions, Symbol};

use crate::machine::Cpu;
use crate::{LlvmBackend, UNIT};

/// The blocks of code of a unit, more or less: enough for a thread to be worth its start.
const BLOCKS: u32 = 4000;
/// The most units of a program. Each thread reads the whole program.
const MOST_UNITS: u32 = 16;
/// Checks the IR first in the debug builds of the compiler.
const VERIFY: &str = if cfg!(debug_assertions) { "verify," } else { "" };
/// How the names start that the runtime of the profiles looks for.
const PROFILE: &str = "__llvm_profile";
const OPTIONS: PassOptions = PassOptions { verifies: false, vectorizes: true };

/// The tools of a build.
#[derive(Clone, Copy)]
pub(crate) struct Tools<'t> {
    pub llvm: Llvm,
    pub cpu: &'t Cpu,
    pub workers: usize,
}

/// A module as text or as bitcode, with its name.
pub(crate) struct Input {
    pub name: String,
    pub content: Vec<u8>,
}

pub(crate) fn at(place: &str) -> impl Fn(String) -> CodegenError + '_ {
    move |message| CodegenError::new(place, message)
}

/// Runs `passes` on `module`.
pub(crate) fn optimize(tools: Tools<'_>, module: &Module<'_>, passes: &str) -> Result<(), String> {
    let machine = tools.cpu.machine(tools.llvm).map_err(|error| error.message)?;
    machine.lay_out(module);
    module.run(&format!("{VERIFY}{passes}"), &machine, OPTIONS)
}

/// The bitcode of each module of text once the first passes of `backend` have run on it.
pub(crate) fn prepare(tools: Tools<'_>, texts: &[Input], backend: &LlvmBackend) -> Result<Vec<Input>, CodegenError> {
    let passes = backend.first_passes();
    let prepared = in_parallel(texts, tools.workers, |input| {
        let context = Context::new(tools.llvm);
        let source = String::from_utf8_lossy(&input.content);
        let module = context.parse(&input.name, &source).map_err(at(&input.name))?;
        if let Some(of_profile) = backend.profile_passes() {
            optimize(tools, &module, of_profile).map_err(at(&input.name))?;
            if !backend.profile.is_generated() {
                backend.matches.add(module.profiled());
            }
        }
        optimize(tools, &module, &passes).map_err(at(&input.name))?;
        Ok(Input { name: input.name.clone(), content: module.bitcode() })
    });
    prepared.into_iter().collect()
}

/// The object or the assembly of a module of text by itself, with `passes` run on it.
pub(crate) fn single(tools: Tools<'_>, input: &Input, passes: &str, form: Form) -> Result<Vec<u8>, CodegenError> {
    let context = Context::new(tools.llvm);
    let source = String::from_utf8_lossy(&input.content);
    let module = context.parse(&input.name, &source).map_err(at(&input.name))?;
    optimize(tools, &module, passes).map_err(at(&input.name))?;
    if form == Form::Assembly {
        module.strip_debug_info();
    }
    tools.cpu.machine(tools.llvm)?.emit(&module, form).map_err(at(&input.name))
}

/// The program that `modules` make with the `runtime`, in bitcode, optimized as one. Only the names in `roots` are seen
/// from outside.
pub(crate) fn whole(
    tools: Tools<'_>,
    (modules, runtime): (&[Input], Option<&[u8]>),
    roots: &HashSet<String>,
) -> Result<Whole, CodegenError> {
    /// The name of the module with all of them.
    const NAME: &str = "@whole";
    /// The name of that of the runtime.
    const RUNTIME: &str = "@runtime";
    let context = Context::new(tools.llvm);
    let whole = context.parse(NAME, "").map_err(at(NAME))?;
    for input in modules {
        let module = context.read_bitcode(&input.name, &input.content).map_err(at(&input.name))?;
        whole.link(module).map_err(at(&input.name))?;
    }
    if let Some(bitcode) = runtime {
        let module = context.read_bitcode(RUNTIME, bitcode).map_err(at(RUNTIME))?;
        // The line of a location is the number of a place of the program, and those of Rust are lines.
        module.strip_debug_info();
        whole.link(module).map_err(at(RUNTIME))?;
    }
    // What the assembly names is only seen from it.
    let assembly = whole.assembly();
    let is_name = |c: char| c.is_ascii_alphanumeric() || "_.$@".contains(c);
    let named: HashSet<&str> = assembly.split(|c| !is_name(c)).collect();
    let is_seen = |name: &str| roots.contains(name) || named.contains(name) || name.starts_with(PROFILE);
    for symbol in whole.symbols() {
        if !symbol.is_declaration && !symbol.is_local && !is_seen(&symbol.name) && !is_of_llvm(&symbol) {
            whole.set_linkage(&symbol.name, Linkage::Internal);
        }
    }
    optimize(tools, &whole, "lto<O3>").map_err(at(NAME))?;
    Ok(Whole { symbols: whole.symbols(), bitcode: whole.bitcode() })
}

/// An optimized program.
pub(crate) struct Whole {
    symbols: Vec<Symbol>,
    bitcode: Vec<u8>,
}

/// Whether a variable is one that LLVM reads, as `llvm.used`, and no part of the program.
pub(crate) fn is_of_llvm(symbol: &Symbol) -> bool {
    symbol.name.starts_with("llvm.")
}

impl Whole {
    /// The functions of each unit, one after another in the order of the program, with about as many blocks in each.
    fn units(&self) -> Vec<HashSet<&str>> {
        let defined = || self.symbols.iter().filter(|symbol| symbol.is_function && !symbol.is_declaration);
        let blocks: u32 = defined().map(|symbol| symbol.blocks).sum();
        let count = (blocks / BLOCKS + 1).min(MOST_UNITS);
        let size = blocks / count + 1;
        let mut out = vec![HashSet::new()];
        let mut held = 0;
        for symbol in defined() {
            if held >= size {
                out.push(HashSet::new());
                held = 0;
            }
            held += symbol.blocks;
            if let Some(unit) = out.last_mut() {
                unit.insert(&*symbol.name);
            }
        }
        out
    }

    /// The object of each unit. The first one has the data.
    pub fn emit(&self, tools: Tools<'_>) -> Result<Vec<Vec<u8>>, CodegenError> {
        let units: Vec<(usize, HashSet<&str>)> = self.units().into_iter().enumerate().collect();
        let objects = in_parallel(&units, tools.workers, |(number, functions)| {
            let name = unit_name(*number);
            let context = Context::new(tools.llvm);
            let module = context.read_bitcode(&name, &self.bitcode).map_err(at(&name))?;
            // The tables of the lines name the functions from another object, also when there is one unit.
            self.keep(&module, functions, *number == 0);
            // The bodies of the others, which the back end of LLVM would go through again.
            optimize(tools, &module, "elim-avail-extern").map_err(at(&name))?;
            tools.cpu.machine(tools.llvm)?.emit(&module, Form::Object).map_err(at(&name))
        });
        objects.into_iter().collect()
    }

    /// Leaves in `module` the code of `functions` only, and the data when it `has_data`: the rest is in other units.
    fn keep(&self, module: &Module<'_>, functions: &HashSet<&str>, has_data: bool) {
        if !has_data {
            module.delete_assembly();
        }
        for symbol in self.symbols.iter().filter(|symbol| !symbol.is_declaration && !symbol.name.is_empty()) {
            if is_of_llvm(symbol) {
                if !has_data {
                    module.delete_variable(&symbol.name);
                }
                continue;
            }
            let is_here = if symbol.is_function { functions.contains(&*symbol.name) } else { has_data };
            let linkage = if is_here { Linkage::External } else { Linkage::AvailableExternally };
            module.set_linkage(&symbol.name, linkage);
        }
    }
}

/// The name of the object of a unit.
pub(crate) fn unit_name(number: usize) -> String {
    format!("{UNIT}.{number}")
}
