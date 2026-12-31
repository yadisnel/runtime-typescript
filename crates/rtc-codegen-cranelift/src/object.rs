//! The object of a module: its symbols, its read-only data and the tables of its functions.

use std::collections::HashMap;

use rtc_codegen_common::backend::{CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::data;
use rtc_codegen_common::dwarf::{self, FunctionDebug};
use rtc_codegen_common::layout::{Scalar, ShapeLayout, ValueLayout};
use rtc_codegen_common::names::symbol;
use rtc_codegen_common::rt_lines::LineFragment;
use rtc_codegen_common::type_tables::TypeFragment;
use rtc_cranelift::ir::{AbiParam, Signature, Type, types};
use rtc_cranelift::isa::CallConv;
use rtc_cranelift::module::{
    DataDescription, DataId, FuncId, Linkage, Module as _, ModuleError, default_libcall_names,
};
use rtc_cranelift::object::{ObjectBuilder, ObjectModule};
use rtc_ir::{Module, Span};

use crate::func::Compiled;
use crate::isa::isa;

/// The words of a result that travel in registers; a larger one goes through a buffer of the caller.
pub(crate) const RESULT_REGISTERS: usize = 2;

/// Says where an error of Cranelift happened.
pub(crate) trait At<T> {
    /// The result, whose error is one of `place`.
    fn at(self, place: &str) -> Result<T, CodegenError>;
}

impl<T> At<T> for Result<T, ModuleError> {
    fn at(self, place: &str) -> Result<T, CodegenError> {
        // Its `Debug` text has what the verifier found, and its `Display` one does not.
        self.map_err(|error| CodegenError::new(place, format!("{error:?}")))
    }
}

/// A module on its way to an object.
pub(crate) struct ModuleCx<'m> {
    pub ir: &'m Module,
    pub options: &'m CodegenOptions,
    pub object: ObjectModule,
    /// The layout of each shape.
    pub shapes: Vec<ShapeLayout>,
    /// The places the source locations of Cranelift number.
    pub spans: Vec<Span>,
    /// The constants of the module, by their bytes.
    constants: HashMap<Vec<u8>, DataId>,
}

/// The Cranelift type of a scalar.
pub(crate) fn clif(scalar: Scalar) -> Type {
    match scalar {
        Scalar::I8 => types::I8,
        Scalar::I16 => types::I16,
        Scalar::I32 => types::I32,
        Scalar::I64 => types::I64,
        Scalar::F32 => types::F32,
        Scalar::F64 => types::F64,
    }
}

/// An argument; the caller extends the small ones with zeros.
pub(crate) fn param(ty: Type) -> AbiParam {
    let param = AbiParam::new(ty);
    if ty.is_int() && ty.bits() < 32 { param.uext() } else { param }
}

impl<'m> ModuleCx<'m> {
    pub fn new(ir: &'m Module, options: &'m CodegenOptions) -> Result<Self, CodegenError> {
        let object = object_module(&ir.name, options)?;
        let shapes = (0..).zip(&ir.shapes).map(|(id, _)| ShapeLayout::of(ir, id)).collect();
        Ok(Self { ir, options, object, shapes, spans: Vec::new(), constants: HashMap::new() })
    }

    /// Whether a result of type `ty` goes through a buffer.
    pub fn returns_in_memory(&self, ty: &rtc_ir::Type) -> bool {
        ValueLayout::of(self.ir, ty).parts.len() > RESULT_REGISTERS
    }

    /// The machine signature of `signature`; `env` adds the environment of a closure before the parameters.
    pub fn signature(&self, signature: &rtc_ir::Signature, env: bool) -> Signature {
        let mut out = Signature::new(CallConv::SystemV);
        let result = ValueLayout::of(self.ir, &signature.ret);
        if result.parts.len() > RESULT_REGISTERS {
            out.params.push(AbiParam::new(types::I64));
        } else {
            out.returns.extend(result.parts.iter().map(|p| AbiParam::new(clif(p.scalar))));
        }
        if env {
            out.params.push(AbiParam::new(types::I64));
        }
        for ty in &signature.params {
            let layout = ValueLayout::of(self.ir, ty);
            out.params.extend(layout.parts.iter().map(|p| param(clif(p.scalar))));
        }
        out
    }

    /// The symbol of the function `name` of the module or of another one.
    pub fn function(&mut self, name: &str) -> Result<FuncId, CodegenError> {
        let signature = self.ir.signature_of(name);
        let signature = signature.ok_or_else(|| CodegenError::new(name, "the function is not declared"))?;
        let own = self.ir.functions.iter().any(|f| f.name == name);
        let signature = self.signature(&signature, false);
        self.declare(name, if own { Linkage::Hidden } else { Linkage::Import }, &signature)
    }

    /// The symbol of a function with this machine signature.
    pub fn declare(&mut self, name: &str, linkage: Linkage, signature: &Signature) -> Result<FuncId, CodegenError> {
        self.object.declare_function(&symbol(name), linkage, signature).at(name)
    }

    /// The symbol of data of another object.
    pub fn import(&mut self, name: &str) -> Result<DataId, CodegenError> {
        self.object.declare_data(name, Linkage::Import, false, false).at(name)
    }

    /// The symbol of a module binding.
    pub fn global(&mut self, global: u32) -> Result<DataId, CodegenError> {
        let global = &self.ir.globals[global as usize];
        let linkage = if global.external { Linkage::Import } else { Linkage::Hidden };
        self.object.declare_data(&global.name, linkage, true, true).at(&global.name)
    }

    /// The symbol of a constant object with these bytes.
    pub fn constant(&mut self, image: Vec<u8>) -> Result<DataId, CodegenError> {
        if let Some(id) = self.constants.get(&image) {
            return Ok(*id);
        }
        let mut description = DataDescription::new();
        description.define(image.clone().into_boxed_slice());
        description.set_align(data::ALIGN);
        let id = self.local(&description)?;
        self.constants.insert(image, id);
        Ok(id)
    }

    /// Defines data that only this object names.
    fn local(&mut self, description: &DataDescription) -> Result<DataId, CodegenError> {
        let id = self.object.declare_anonymous_data(false, false).at(&self.ir.name)?;
        self.object.define_data(id, description).at(&self.ir.name)?;
        Ok(id)
    }

    /// Gives `function` its exception table.
    pub fn exception_table(&mut self, function: FuncId, table: Vec<u8>) -> Result<(), CodegenError> {
        let mut description = DataDescription::new();
        description.define(table.into_boxed_slice());
        description.set_custom_section(".gcc_except_table");
        let id = self.local(&description)?;
        self.object.set_function_lsda(function, id);
        Ok(())
    }

    /// The number of a place of the source.
    pub fn span(&mut self, span: Span) -> u32 {
        if self.spans.last() != Some(&span) {
            self.spans.push(span);
        }
        u32::try_from(self.spans.len() - 1).unwrap_or(u32::MAX >> 1)
    }

    /// Two numbers more for the place of the source of the last one: the first is of one instruction only, whose code
    /// is known by it, and the second of those that follow.
    pub fn mark(&mut self) -> (u32, u32) {
        let last = self.spans.last().copied().unwrap_or_default();
        self.spans.extend([last, last]);
        let after = u32::try_from(self.spans.len() - 1).unwrap_or(u32::MAX >> 1);
        (after - 1, after)
    }

    /// Defines the bindings of the module and writes its object.
    pub fn finish(mut self, functions: Vec<Compiled<'_>>) -> Result<ObjectFile, CodegenError> {
        let mut globals = Vec::new();
        for (id, global) in (0..).zip(&self.ir.globals) {
            if global.external {
                continue;
            }
            let symbol = self.global(id)?;
            let layout = ValueLayout::of(self.ir, &global.ty);
            let mut description = DataDescription::new();
            description.define_zeroinit(layout.size as usize);
            description.set_align(u64::from(layout.align));
            self.object.define_data(symbol, &description).at(&global.name)?;
            globals.push((id, symbol));
        }
        let types = TypeFragment::of(self.ir).map_err(|message| CodegenError::new(&*self.ir.name, message))?;
        let mut product = self.object.finish();
        let globals: Vec<_> = globals.into_iter().map(|(id, symbol)| (id, product.data_symbol(symbol))).collect();
        let described = functions.iter().map(|done| FunctionDebug {
            symbol: product.function_symbol(done.id),
            span: done.function.span,
            ret: &done.function.ret,
            lines: &done.lines,
            variables: done.variables.clone(),
        });
        let described: Vec<FunctionDebug<'_>> = described.collect();
        dwarf::add(&mut product.object, (self.ir, &self.ir.files), &described, &globals, &dwarf::made(self.ir))?;
        let functions = functions.into_iter().map(|done| done.lines).collect();
        let bytes = product.emit();
        Ok(ObjectFile {
            name: self.ir.name.clone(),
            bytes: bytes.map_err(|error| CodegenError::new(&*self.ir.name, error.to_string()))?,
            lines: LineFragment { files: self.ir.files.clone(), functions },
            types,
        })
    }
}

/// An empty object called `name`.
pub(crate) fn object_module(name: &str, options: &CodegenOptions) -> Result<ObjectModule, CodegenError> {
    let builder = ObjectBuilder::new(isa(options)?, name, default_libcall_names());
    let mut builder = builder.at(name)?;
    builder.per_function_section(true).per_data_object_section(true).unwind_info(true).personality("rt_personality");
    Ok(ObjectModule::new(builder))
}
