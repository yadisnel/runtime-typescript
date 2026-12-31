//! The program object (`contracts/program-object.md`): the ids of the types, their table and their vtables, the
//! initializers and the roots of the module bindings.

use rtc_codegen_common::backend::{CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::dwarf;
use rtc_codegen_common::names::symbol;
use rtc_codegen_common::program::{Image, NAME, images};
use rtc_codegen_common::rt_lines::LineFragment;
use rtc_codegen_common::type_tables::{GlobalEntry, TypeFragment, TypeTable};
use rtc_cranelift::Context;
use rtc_cranelift::frontend::{FunctionBuilder, FunctionBuilderContext};
use rtc_cranelift::ir::{self, GlobalValueData, InstBuilder, Signature, UserFuncName, types};
use rtc_cranelift::isa::CallConv;
use rtc_cranelift::module::{DataDescription, Linkage, Module as _};
use rtc_cranelift::object::ObjectModule;
use rtc_ir::{Initializers, Program as Compiled};

use crate::object::{At as _, object_module, param};

struct Program {
    object: ObjectModule,
}

/// The program object of the modules with these fragments, which are those of `compiled`.
pub(crate) fn compile(
    fragments: &[&TypeFragment],
    compiled: &Compiled,
    options: &CodegenOptions,
) -> Result<ObjectFile, CodegenError> {
    let table = TypeTable::join(fragments.iter().copied()).map_err(|message| CodegenError::new(NAME, message))?;
    let mut program = Program { object: object_module(NAME, options)? };
    let globals: Vec<&GlobalEntry> = fragments.iter().flat_map(|fragment| &fragment.globals).collect();
    for image in images(&table, compiled, fragments)? {
        program.data(image)?;
    }
    program.initializers(&compiled.initializers)?;
    program.roots(&globals)?;
    let mut product = program.object.finish();
    dwarf::add_scripts(&mut product.object);
    dwarf::add_numbers(&mut product.object, &table)?;
    let bytes = product.emit().map_err(|error| CodegenError::new(NAME, error.to_string()))?;
    Ok(ObjectFile { name: NAME.to_owned(), bytes, lines: LineFragment::default(), types: TypeFragment::default() })
}

impl Program {
    fn data(&mut self, image: Image) -> Result<(), CodegenError> {
        let declare =
            |object: &mut ObjectModule, name: &str| object.declare_data(name, Linkage::Hidden, false, false).at(name);
        let id = declare(&mut self.object, &image.name)?;
        let mut description = DataDescription::new();
        description.define(image.bytes.into_boxed_slice());
        description.set_align(image.align);
        if let Some(section) = image.section {
            description.set_custom_section(section);
        }
        for address in &image.addresses {
            if address.is_function {
                // The data holds the address, so the signature does not matter.
                let none = Signature::new(CallConv::SystemV);
                let function = self.object.declare_function(&address.symbol, Linkage::Import, &none);
                let function = self.object.declare_func_in_data(function.at(&address.symbol)?, &mut description);
                description.write_function_addr(address.at, function);
            } else {
                let target = declare(&mut self.object, &address.symbol)?;
                let target = self.object.declare_data_in_data(target, &mut description);
                description.write_data_addr(address.at, target, address.offset);
            }
        }
        self.object.define_data(id, &description).at(&image.name)
    }

    /// Defines the function `name` with the body that `build` gives, which returns the values it gives.
    fn function(
        &mut self,
        name: &str,
        signature: Signature,
        build: impl FnOnce(&mut ObjectModule, &mut FunctionBuilder<'_>) -> Result<Vec<ir::Value>, CodegenError>,
    ) -> Result<(), CodegenError> {
        let id = self.object.declare_function(name, Linkage::Hidden, &signature).at(name)?;
        let function = ir::Function::with_name_signature(UserFuncName::user(0, id.as_u32()), signature);
        let mut context = Context::for_function(function);
        let mut shared = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut context.func, &mut shared);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let results = build(&mut self.object, &mut builder)?;
        builder.ins().return_(&results);
        builder.seal_all_blocks();
        builder.finalize(self.object.target_config());
        self.object.define_function(id, &mut context).at(name)
    }

    /// `rt_program_init()`: runs the initializers and gives the promise of the one that waits, or null.
    fn initializers(&mut self, initializers: &Initializers) -> Result<(), CodegenError> {
        let mut signature = Signature::new(CallConv::SystemV);
        signature.returns.push(param(types::I64));
        let (functions, shape) = match initializers {
            Initializers::Each(names) => (names.as_slice(), Signature::new(CallConv::SystemV)),
            Initializers::Waiting(name) => (std::slice::from_ref(name), signature.clone()),
        };
        let import = |name: &String| self.object.declare_function(&symbol(name), Linkage::Import, &shape).at(name);
        let functions = functions.iter().map(import).collect::<Result<Vec<_>, _>>()?;
        self.function("rt_program_init", signature, |object, b| {
            let mut promise = None;
            for function in functions {
                let callee = object.declare_func_in_func(function, b.func);
                b.func.dfg.ext_funcs[callee].colocated = true;
                let call = b.ins().call(callee, &[]);
                promise = b.inst_results(call).first().copied();
            }
            Ok(vec![promise.unwrap_or_else(|| b.ins().iconst(types::I64, 0))])
        })
    }

    /// `rt_program_roots(visit, context)`: calls `visit` for each pointer of the bindings.
    fn roots(&mut self, globals: &[&GlobalEntry]) -> Result<(), CodegenError> {
        let words = |count: usize| vec![param(types::I64); count];
        let signature = Signature { params: words(2), returns: Vec::new(), call_conv: CallConv::SystemV };
        let mut visit = Signature { params: words(2), returns: Vec::new(), call_conv: CallConv::SystemV };
        visit.params.push(param(types::I8));
        self.function("rt_program_roots", signature, |object, b| {
            let entry = b.current_block().map(|block| b.block_params(block).to_vec()).unwrap_or_default();
            let visit = b.import_signature(visit);
            for global in globals.iter().filter(|global| !global.pointers.is_empty()) {
                let id = object.declare_data(&global.name, Linkage::Import, true, true).at(&global.name)?;
                let symbol = object.declare_data_in_func(id, b.func);
                if let GlobalValueData::Symbol { colocated, .. } = &mut b.func.global_values[symbol] {
                    *colocated = true;
                }
                let start = b.ins().tls_value(types::I64, symbol);
                for pointer in &global.pointers {
                    let address = b.ins().iadd_imm_s(start, i64::from(pointer & !1));
                    let ambiguous = b.ins().iconst(types::I8, i64::from(pointer & 1));
                    b.ins().call_indirect(visit, entry[0], &[entry[1], address, ambiguous]);
                }
            }
            Ok(Vec::new())
        })
    }
}
