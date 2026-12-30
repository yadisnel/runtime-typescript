//! The text of the program object (012 `contracts/program-object.md`). It is one more module of the program, so LLVM sees
//! the numbers of the types and the functions of the vtables.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rtc_codegen_common::backend::CodegenError;
use rtc_codegen_common::names::symbol;
use rtc_codegen_common::program::{Image, NAME, images};
use rtc_codegen_common::type_tables::{GlobalEntry, TypeFragment, TypeTable};
use rtc_ir::{Initializers, Program};

use crate::module::attributes;
use crate::text::{data, global};

/// The names that the start of the program and the runtime look for.
pub(crate) const ROOTS: [&str; 5] =
    ["rt_program_types", "rt_program_handler", "rt_program_settings", "rt_program_init", "rt_program_roots"];

/// The functions and the bindings of other modules, each one declared once.
#[derive(Default)]
struct Declared(BTreeMap<String, String>);

impl Declared {
    fn function(&mut self, symbol: &str, result: &str) -> String {
        let name = global(symbol);
        self.0.entry(symbol.to_owned()).or_insert_with(|| format!("declare dso_local {result} {name}()\n"));
        name
    }

    fn binding(&mut self, symbol: &str) -> String {
        let name = global(symbol);
        let text = || format!("{name} = external thread_local global i64, align 8\n");
        self.0.entry(symbol.to_owned()).or_insert_with(text);
        name
    }
}

/// The text of the program object of `program`, whose modules have these fragments, for the processor `cpu` with
/// `features`.
pub(crate) fn text(
    program: &Program,
    fragments: &[&TypeFragment],
    (cpu, features): (&str, &str),
) -> Result<String, CodegenError> {
    let table = TypeTable::join(fragments.iter().copied()).map_err(|message| CodegenError::new(NAME, message))?;
    let mut declared = Declared::default();
    let mut out = initializers(&mut declared, &program.initializers);
    out.push_str(&roots(&mut declared, fragments.iter().flat_map(|fragment| &fragment.globals)));
    for image in images(&table, program, fragments)? {
        out.push_str(&constant(&mut declared, image));
    }
    let declared: String = declared.0.into_values().collect();
    Ok(format!("{declared}{out}{}", attributes(cpu, features)))
}

fn constant(declared: &mut Declared, image: Image) -> String {
    for address in image.addresses.iter().filter(|address| address.is_function) {
        // Only its address is used, so its signature does not matter.
        declared.function(&address.symbol, "void");
    }
    let section = image.section.map(|name| format!(", section \"{name}\"")).unwrap_or_default();
    let (name, align) = (global(&image.name), image.align);
    let contents = data(&image.bytes, image.addresses);
    format!("{name} = hidden constant {contents}{section}, align {align}\n")
}

/// `rt_program_init()`: runs the initializers and gives the promise of the one that waits, or null.
fn initializers(declared: &mut Declared, initializers: &Initializers) -> String {
    let mut out = "define hidden i64 @\"rt_program_init\"() #0 {\n".to_owned();
    // The module that starts keeps its frame in a trace: this code has no places.
    match initializers {
        Initializers::Each(names) => {
            for name in names {
                let _ = writeln!(out, "  call void {}() noinline", declared.function(&symbol(name), "void"));
            }
            out.push_str("  ret i64 0\n}\n");
        }
        Initializers::Waiting(name) => {
            let function = declared.function(&symbol(name), "i64");
            let _ = write!(out, "  %promise = call i64 {function}() noinline\n  ret i64 %promise\n}}\n");
        }
    }
    out
}

/// `rt_program_roots(visit, context)`: calls `visit` for each pointer of the bindings.
fn roots<'g>(declared: &mut Declared, globals: impl Iterator<Item = &'g GlobalEntry>) -> String {
    let mut out = "declare ptr @llvm.threadlocal.address.p0(ptr)\n\
        define hidden void @\"rt_program_roots\"(i64 %visit, i64 %context) #0 {\n  \
        %code = inttoptr i64 %visit to ptr\n"
        .to_owned();
    for (id, binding) in globals.filter(|binding| !binding.pointers.is_empty()).enumerate() {
        let name = declared.binding(&binding.name);
        let _ = writeln!(out, "  %b{id} = call ptr @llvm.threadlocal.address.p0(ptr {name})");
        for (at, pointer) in binding.pointers.iter().enumerate() {
            let (offset, ambiguous) = (pointer & !1, pointer & 1);
            let _ = write!(
                out,
                "  %p{id}.{at} = getelementptr i8, ptr %b{id}, i64 {offset}\n  \
                 %w{id}.{at} = ptrtoint ptr %p{id}.{at} to i64\n  \
                 call void %code(i64 %context, i64 %w{id}.{at}, i8 zeroext {ambiguous})\n"
            );
        }
    }
    out.push_str("  ret void\n}\n");
    out
}
