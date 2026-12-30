//! The functions that several modules make alike, of which the program keeps one. Each module that takes a function of
//! another as a value makes the code of the closure, `module#owner#f.@value`. A closure is told from another by the
//! address of its code, so the program keeps one of each: the others are taken out, and their modules name the one that
//! stays. The function that finds a property of any object by its name has the code of every shape of the program, and
//! the program keeps one too.

use std::collections::HashMap;

use rtc_ir::{Declaration, Module, Op, Signature};

/// The ends of the names of the code that a module makes for a function read as a value.
const ENDS: [&str; 2] = [".@value", ".@bound"];

/// The function that finds a property of any object by its name.
const PROPERTY: &str = "@property";

/// The name of the closure or of the finder of properties `name`, which `module` makes, without the module; none for any
/// other function.
fn shared_name<'n>(module: &str, name: &'n str) -> Option<&'n str> {
    let own = name.strip_prefix(module)?.strip_prefix('#')?;
    if own == PROPERTY {
        return Some(own);
    }
    ENDS.iter().any(|end| name.ends_with(end)).then_some(())?;
    Some(if own.contains('#') { own } else { name })
}

/// Leaves in `modules` one function of each of those names: that of the first module that makes it.
pub(crate) fn share(modules: &mut [Module]) {
    let mut makers: HashMap<String, usize> = HashMap::new();
    for (position, module) in modules.iter().enumerate() {
        for function in &module.functions {
            if let Some(name) = shared_name(&module.name, &function.name) {
                makers.entry(name.to_owned()).or_insert(position);
            }
        }
    }
    for (position, module) in modules.iter_mut().enumerate() {
        let mut renamed: HashMap<String, String> = HashMap::new();
        let (own, functions) = (module.name.clone(), std::mem::take(&mut module.functions));
        for mut function in functions {
            let Some(name) = shared_name(&own, &function.name).map(str::to_owned) else {
                module.functions.push(function);
                continue;
            };
            renamed.insert(function.name.clone(), name.clone());
            if makers[&name] == position {
                function.name = name;
                module.functions.push(function);
            } else {
                let params = function.params.iter().map(|param| param.ty.clone()).collect();
                let signature = Signature::new(params, function.ret);
                module.declarations.push(Declaration { name, signature });
            }
        }
        let insts = module.functions.iter_mut().flat_map(|f| &mut f.blocks).flat_map(|block| &mut block.insts);
        for inst in insts {
            if let Op::MakeClosure { function, .. } | Op::Call { function, .. } = &mut inst.op
                && let Some(name) = renamed.get(function)
            {
                function.clone_from(name);
            }
        }
    }
}
