//! The Cranelift IR of a module as text, for `rt build --emit clif` (012 FR-007).

use std::path::{Path, PathBuf};
use std::{fs, io};

use rtc_codegen_common::backend::{CodegenError, CodegenOptions};
use rtc_ir::Module;

use crate::func;
use crate::object::ModuleCx;

/// The Cranelift IR of a function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clif {
    /// The name of the function in the IR.
    pub function: String,
    /// The text of its Cranelift IR, before the optimizer.
    pub text: String,
}

/// The Cranelift IR of the functions of `module`, in its order.
///
/// # Errors
///
/// The first function the back end cannot compile.
pub fn clif(module: &Module, options: &CodegenOptions) -> Result<Vec<Clif>, CodegenError> {
    let mut cx = ModuleCx::new(module, options)?;
    let texts = module.functions.iter().map(|function| {
        let id = cx.function(&function.name)?;
        let text = func::translate(&mut cx, function, id)?.code.display().to_string();
        Ok(Clif { function: function.name.clone(), text })
    });
    texts.collect()
}

/// Writes the functions of the module `name` to one file of `dir`, which it creates, and gives its path. Each function
/// has its name in a comment before it. A `/` of the name of the module is `%2F` in the name of the file.
///
/// # Errors
///
/// When the folder or the file cannot be written.
pub fn write_clif(dir: &Path, name: &str, functions: &[Clif]) -> io::Result<PathBuf> {
    let path = dir.join(format!("{}.clif", name.replace('%', "%25").replace('/', "%2F")));
    let texts: Vec<String> = functions.iter().map(|f| format!("; @{}\n{}", f.function, f.text)).collect();
    fs::create_dir_all(dir)?;
    fs::write(&path, texts.join("\n"))?;
    Ok(path)
}
