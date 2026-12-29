//! The program object (012 `contracts/program-object.md`): the ids of the types, their table and their vtables, the
//! initializers and the roots of the module bindings.

use rtc_codegen_common::backend::{CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::constants::ConstantEntry;
use rtc_codegen_common::data;
use rtc_codegen_common::dwarf;
use rtc_codegen_common::names::symbol;
use rtc_codegen_common::rt_lines::LineFragment;
use rtc_codegen_common::type_tables::{GlobalEntry, NumberedType, TypeFragment, TypeTable};
use rtc_cranelift::Context;
use rtc_cranelift::frontend::{FunctionBuilder, FunctionBuilderContext};
use rtc_cranelift::ir::{self, GlobalValueData, InstBuilder, Signature, UserFuncName, types};
use rtc_cranelift::isa::CallConv;
use rtc_cranelift::module::{DataDescription, DataId, FuncId, Linkage, Module as _};
use rtc_cranelift::object::ObjectModule;
use rtc_ir::{Initializers, Program as Compiled};

use crate::object::{At as _, object_module, param, type_entry};
use crate::unions::ANY_PROMISE;

/// The name of the program object.
const NAME: &str = "@program";
/// The offsets of the superclass and of the slots of a vtable.
const SUPERCLASS: u32 = 8;
const FIRST_SLOT: u32 = 16;
const SLOT_SIZE: u32 = 8;
/// The alignment of the tables.
const TABLE_ALIGN: u64 = 8;

/// The setting of a program that shows its heap, which needs the names of its types (053 FR-013).
const PROFILES: &str = "observability.profiling=true";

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
    program.define(&table, compiled, &globals)?;
    for constant in fragments.iter().flat_map(|fragment| &fragment.constants) {
        program.constant(&table, constant)?;
    }
    let mut product = program.object.finish();
    dwarf::add_scripts(&mut product.object);
    let bytes = product.emit().map_err(|error| CodegenError::new(NAME, error.to_string()))?;
    Ok(ObjectFile { name: NAME.to_owned(), bytes, lines: LineFragment::default(), types: TypeFragment::default() })
}

impl Program {
    fn define(&mut self, table: &TypeTable, compiled: &Compiled, globals: &[&GlobalEntry]) -> Result<(), CodegenError> {
        for ty in table.types() {
            self.data(&format!("rt.type.{}", ty.entry.key), &constant(&type_entry(ty.id, ty.span)))?;
            self.vtable(ty)?;
        }
        let (first, count) = table.promises();
        self.data(&format!("rt.type.{ANY_PROMISE}"), &constant(&type_entry(first, count)))?;
        let mut types = constant(&table.encode());
        types.set_custom_section(".rt_types");
        // Nothing in the program object names the table: the runtime does.
        self.data("rt_program_types", &types)?;
        self.initializers(&compiled.initializers)?;
        self.handler(compiled.handler.as_deref())?;
        // The runtime reads it as a C string, empty when the project says nothing.
        let mut settings = compiled.settings.clone();
        if settings.lines().any(|line| line == PROFILES) {
            settings.extend(table.types().map(|ty| format!("type.{}={}\n", ty.id, ty.entry.key)));
        }
        settings.push('\0');
        self.data("rt_program_settings", &constant(settings.as_bytes()))?;
        self.roots(globals)
    }

    fn data(&mut self, name: &str, description: &DataDescription) -> Result<DataId, CodegenError> {
        let id = self.object.declare_data(name, Linkage::Hidden, false, false).at(name)?;
        self.object.define_data(id, description).at(name)?;
        Ok(id)
    }

    /// The objects of a constant of a module, with their type ids and their addresses.
    fn constant(&mut self, table: &TypeTable, constant: &ConstantEntry) -> Result<(), CodegenError> {
        let mut bytes = constant.bytes.clone();
        for (at, key) in &constant.types {
            let id = table.id(key).ok_or_else(|| CodegenError::new(NAME, format!("no module has the type {key}")))?;
            // The type id is the low half of a header.
            let at = *at as usize;
            bytes[at..at + size_of::<u32>()].copy_from_slice(&id.to_le_bytes());
        }
        let own = self.object.declare_data(&constant.name, Linkage::Hidden, false, false).at(&constant.name)?;
        let mut description = DataDescription::new();
        description.define(bytes.into_boxed_slice());
        description.set_align(data::ALIGN);
        if !constant.addresses.is_empty() {
            let start = self.object.declare_data_in_data(own, &mut description);
            for (at, target) in &constant.addresses {
                description.write_data_addr(*at, start, i64::from(*target));
            }
        }
        for (at, class) in &constant.vtables {
            let name = format!("rt.vtable.{class}");
            let id = self.object.declare_data(&name, Linkage::Hidden, false, false).at(&name)?;
            let vtable = self.object.declare_data_in_data(id, &mut description);
            description.write_data_addr(*at, vtable, 0);
        }
        self.object.define_data(own, &description).at(&constant.name)
    }

    /// The vtable of a class: its id, the vtable of the superclass and its functions.
    fn vtable(&mut self, ty: &NumberedType) -> Result<(), CodegenError> {
        let Some(slots) = &ty.entry.vtable else { return Ok(()) };
        let size = FIRST_SLOT as usize + slots.len() * SLOT_SIZE as usize;
        let mut bytes = vec![0; size];
        bytes[..4].copy_from_slice(&ty.id.to_le_bytes());
        let mut description = constant(&bytes);
        if let Some(superclass) = &ty.entry.extends {
            let name = format!("rt.vtable.{superclass}");
            let id = self.object.declare_data(&name, Linkage::Hidden, false, false).at(&name)?;
            let superclass = self.object.declare_data_in_data(id, &mut description);
            description.write_data_addr(SUPERCLASS, superclass, 0);
        }
        for (at, function) in (FIRST_SLOT..).step_by(SLOT_SIZE as usize).zip(slots) {
            let Some(function) = function else { continue };
            // The table holds the address, so the signature does not matter.
            let id = self.import(function)?;
            let function = self.object.declare_func_in_data(id, &mut description);
            description.write_function_addr(at, function);
        }
        self.data(&format!("rt.vtable.{}", ty.entry.key), &description).map(drop)
    }

    /// A function of a module that takes nothing.
    fn import(&mut self, name: &str) -> Result<FuncId, CodegenError> {
        self.object.declare_function(&symbol(name), Linkage::Import, &Signature::new(CallConv::SystemV)).at(name)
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

    /// `rt_program_handler`: the address of the function that answers a request, or zero.
    fn handler(&mut self, handler: Option<&str>) -> Result<(), CodegenError> {
        let mut description = constant(&[0; SLOT_SIZE as usize]);
        if let Some(handler) = handler {
            let id = self.import(handler)?;
            let function = self.object.declare_func_in_data(id, &mut description);
            description.write_function_addr(0, function);
        }
        self.data("rt_program_handler", &description).map(drop)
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

/// Read-only data with these bytes.
fn constant(bytes: &[u8]) -> DataDescription {
    let mut description = DataDescription::new();
    description.define(bytes.to_vec().into_boxed_slice());
    description.set_align(TABLE_ALIGN);
    description
}
