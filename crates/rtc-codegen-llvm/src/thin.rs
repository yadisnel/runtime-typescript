//! `--lto thin`: each module is optimized by itself with the small functions of the modules it names, so all of
//! them go in parallel and none waits for the whole program.

use std::collections::{HashMap, HashSet};

use rtc_codegen_common::backend::CodegenError;
use rtc_codegen_common::parallel::in_parallel;
use rtc_llvm_sys::{Context, Form, Linkage, Module};

use crate::link::{Input, Tools, at, is_of_llvm, optimize};

/// The most blocks of a function that other modules take: more than the inliner would put in a caller.
const SMALL: u32 = 8;
/// How far a call goes to find functions to take: those that a module names, and those that these name.
const STEPS: usize = 2;

/// What a module has for the others.
struct Offer {
    name: String,
    /// The names that others can use.
    defined: Vec<String>,
    /// Its small functions, which are only to be inlined, and its data without the values.
    bitcode: Vec<u8>,
}

/// The offer of a module that is ready to be linked.
fn offer(tools: Tools<'_>, input: &Input) -> Result<Offer, CodegenError> {
    let context = Context::new(tools.llvm);
    let module = context.read_bitcode(&input.name, &input.content).map_err(at(&input.name))?;
    let seen = |module: &Module<'_>| {
        let symbols = module.symbols().into_iter();
        symbols
            .filter(|symbol| !symbol.is_declaration && !symbol.is_local && symbol.alias_of.is_none())
            .collect::<Vec<_>>()
    };
    let all = seen(&module);
    for symbol in all.iter().filter(|symbol| !is_of_llvm(symbol)) {
        // The value of a constant is worth as much as the code of a function.
        if symbol.is_function && symbol.blocks > SMALL {
            module.set_linkage(&symbol.name, Linkage::AvailableExternally);
        }
    }
    optimize(tools, &module, "elim-avail-extern,globaldce").map_err(at(&input.name))?;
    for symbol in seen(&module) {
        if is_of_llvm(&symbol) {
            module.delete_variable(&symbol.name);
        } else {
            module.set_linkage(&symbol.name, Linkage::AvailableExternally);
        }
    }
    let defined = all.into_iter().map(|symbol| symbol.name).collect();
    Ok(Offer { name: input.name.clone(), defined, bitcode: module.bitcode() })
}

/// The names that `module` uses and does not have.
fn missing(module: &Module<'_>) -> Vec<String> {
    let symbols = module.symbols().into_iter().filter(|symbol| symbol.is_declaration);
    symbols.map(|symbol| symbol.name).collect()
}

/// The object of each module, in their order. They take functions of one another when `shares`: a copy of a function that
/// counts its runs would count them apart, where nobody reads them.
pub(crate) fn emit(tools: Tools<'_>, modules: &[Input], shares: bool) -> Result<Vec<Vec<u8>>, CodegenError> {
    let steps = if shares { STEPS } else { 0 };
    let offers = in_parallel(modules, tools.workers, |input| offer(tools, input));
    let offers = offers.into_iter().collect::<Result<Vec<_>, _>>()?;
    let owners: HashMap<&str, usize> =
        (0..).zip(&offers).flat_map(|(at, offer)| offer.defined.iter().map(move |name| (&**name, at))).collect();
    let numbered: Vec<(usize, &Input)> = modules.iter().enumerate().collect();
    let objects = in_parallel(&numbered, tools.workers, |(own, input)| {
        let context = Context::new(tools.llvm);
        let module = context.read_bitcode(&input.name, &input.content).map_err(at(&input.name))?;
        let mut taken = HashSet::from([*own]);
        for _ in 0..steps {
            let mut wanted: Vec<usize> =
                missing(&module).iter().filter_map(|name| owners.get(&**name)).copied().collect();
            wanted.sort_unstable();
            for from in wanted.into_iter().filter(|from| taken.insert(*from)) {
                let Offer { name, bitcode, .. } = &offers[from];
                let offered = context.read_bitcode(name, bitcode).map_err(at(name))?;
                module.link(offered).map_err(at(&input.name))?;
            }
        }
        optimize(tools, &module, "thinlto<O3>").map_err(at(&input.name))?;
        tools.cpu.machine(tools.llvm)?.emit(&module, Form::Object).map_err(at(&input.name))
    });
    objects.into_iter().collect()
}
