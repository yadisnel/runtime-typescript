//! The declarations. `tests/headers.rs` compares each one with the headers of the pinned LLVM.

use std::ffi::{c_char, c_int, c_uint, c_void};

/// Declares the types that only LLVM looks inside.
macro_rules! opaque {
    ($($name:ident = $inside:ident,)*) => {
        $(
            #[repr(C)]
            #[derive(Debug)]
            pub struct $inside {
                _opaque: [u8; 0],
            }

            pub type $name = *mut $inside;
        )*
    };
}

opaque! {
    AttributeRef = OpaqueAttribute,
    ComdatRef = OpaqueComdat,
    ContextRef = OpaqueContext,
    DiagnosticInfoRef = OpaqueDiagnosticInfo,
    ErrorRef = OpaqueError,
    MemoryBufferRef = OpaqueMemoryBuffer,
    ModuleRef = OpaqueModule,
    PassBuilderOptionsRef = OpaquePassBuilderOptions,
    TargetDataRef = OpaqueTargetData,
    TargetMachineOptionsRef = OpaqueTargetMachineOptions,
    TargetMachineRef = OpaqueTargetMachine,
    TargetRef = OpaqueTarget,
    TypeRef = OpaqueType,
    ValueRef = OpaqueValue,
}

/// An entry of the list that LLVM makes of the metadata of a value.
#[repr(C)]
#[derive(Debug)]
pub struct ValueMetadataEntry {
    _opaque: [u8; 0],
}

pub type AttributeIndex = c_uint;
pub type Bool = c_int;
pub type CodeGenFileType = c_uint;
pub type CodeGenOptLevel = c_uint;
pub type DiagnosticHandler = Option<unsafe extern "C" fn(DiagnosticInfoRef, *mut c_void)>;
pub type DiagnosticSeverity = c_uint;
pub type Linkage = c_uint;
pub type RelocMode = c_uint;
pub type UnnamedAddr = c_uint;
pub type Visibility = c_uint;

/// A function of LLVM-C: its name, the types of its parameters and its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declaration {
    /// Its name in C.
    pub name: &'static str,
    /// Its parameters, as this crate writes them.
    pub parameters: &'static [&'static str],
    /// Its result, empty for `void`.
    pub result: &'static str,
}

/// Declares the functions once: the table of their addresses, its two origins and the list for the test of the headers.
macro_rules! functions {
    ($($field:ident = $name:literal($($param:ty),*) $(-> $ret:ty)?;)*) => {
        /// The address of each function.
        #[derive(Debug)]
        pub struct Functions {
            $(pub $field: unsafe extern "C" fn($($param),*) $(-> $ret)?,)*
        }

        /// Every function that rt calls.
        pub const DECLARATIONS: &[Declaration] = &[
            $(Declaration {
                name: $name,
                parameters: &[$(stringify!($param)),*],
                result: concat!($(stringify!($ret))?),
            },)*
        ];

        #[cfg(llvm_static)]
        mod linked {
            use super::*;

            unsafe extern "C" {
                $(
                    #[link_name = $name]
                    pub fn $field($(_: $param),*) $(-> $ret)?;
                )*
            }
        }

        impl Functions {
            /// The functions in this executable.
            #[cfg(llvm_static)]
            pub fn linked() -> Self {
                Self { $($field: linked::$field,)* }
            }

            /// The functions that `find` gives by their names.
            ///
            /// # Safety
            ///
            /// Each address is that of the function with that name, of the pinned LLVM.
            #[cfg(not(llvm_static))]
            pub unsafe fn found(find: impl Fn(&str) -> Option<*mut c_void>) -> Result<Self, String> {
                Ok(Self {
                    $($field: {
                        let address = find($name).ok_or_else(|| format!("LLVM has no `{}`", $name))?;
                        // SAFETY: the function of this name has this type, as `tests/headers.rs` checks.
                        unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($param),*) $(-> $ret)?>(address) }
                    },)*
                })
            }
        }
    };
}

functions! {
    // Core.h
    get_version = "LLVMGetVersion"(*mut c_uint, *mut c_uint, *mut c_uint);
    context_create = "LLVMContextCreate"() -> ContextRef;
    context_dispose = "LLVMContextDispose"(ContextRef);
    context_set_diagnostic_handler = "LLVMContextSetDiagnosticHandler"(ContextRef, DiagnosticHandler, *mut c_void);
    get_diag_info_description = "LLVMGetDiagInfoDescription"(DiagnosticInfoRef) -> *mut c_char;
    get_diag_info_severity = "LLVMGetDiagInfoSeverity"(DiagnosticInfoRef) -> DiagnosticSeverity;
    dispose_message = "LLVMDisposeMessage"(*mut c_char);
    dispose_module = "LLVMDisposeModule"(ModuleRef);
    set_module_identifier = "LLVMSetModuleIdentifier"(ModuleRef, *const c_char, usize);
    print_module_to_string = "LLVMPrintModuleToString"(ModuleRef) -> *mut c_char;
    get_first_function = "LLVMGetFirstFunction"(ModuleRef) -> ValueRef;
    get_next_function = "LLVMGetNextFunction"(ValueRef) -> ValueRef;
    get_first_global = "LLVMGetFirstGlobal"(ModuleRef) -> ValueRef;
    get_next_global = "LLVMGetNextGlobal"(ValueRef) -> ValueRef;
    get_named_function = "LLVMGetNamedFunction"(ModuleRef, *const c_char) -> ValueRef;
    get_named_global = "LLVMGetNamedGlobal"(ModuleRef, *const c_char) -> ValueRef;
    get_named_alias = "LLVMGetNamedGlobalAlias"(ModuleRef, *const c_char, usize) -> ValueRef;
    get_first_alias = "LLVMGetFirstGlobalAlias"(ModuleRef) -> ValueRef;
    get_next_alias = "LLVMGetNextGlobalAlias"(ValueRef) -> ValueRef;
    get_aliasee = "LLVMAliasGetAliasee"(ValueRef) -> ValueRef;
    get_value_name = "LLVMGetValueName2"(ValueRef, *mut usize) -> *const c_char;
    set_value_name = "LLVMSetValueName2"(ValueRef, *const c_char, usize);
    add_function = "LLVMAddFunction"(ModuleRef, *const c_char, TypeRef) -> ValueRef;
    delete_function = "LLVMDeleteFunction"(ValueRef);
    replace_all_uses = "LLVMReplaceAllUsesWith"(ValueRef, ValueRef);
    value_type = "LLVMGlobalGetValueType"(ValueRef) -> TypeRef;
    count_params = "LLVMCountParams"(ValueRef) -> c_uint;
    get_call_convention = "LLVMGetFunctionCallConv"(ValueRef) -> c_uint;
    set_call_convention = "LLVMSetFunctionCallConv"(ValueRef, c_uint);
    count_attributes = "LLVMGetAttributeCountAtIndex"(ValueRef, AttributeIndex) -> c_uint;
    get_attributes = "LLVMGetAttributesAtIndex"(ValueRef, AttributeIndex, *mut AttributeRef);
    add_attribute = "LLVMAddAttributeAtIndex"(ValueRef, AttributeIndex, AttributeRef);
    get_unnamed_address = "LLVMGetUnnamedAddress"(ValueRef) -> UnnamedAddr;
    set_unnamed_address = "LLVMSetUnnamedAddress"(ValueRef, UnnamedAddr);
    get_md_kind_id = "LLVMGetMDKindIDInContext"(ContextRef, *const c_char, c_uint) -> c_uint;
    global_copy_all_metadata = "LLVMGlobalCopyAllMetadata"(ValueRef, *mut usize) -> *mut ValueMetadataEntry;
    value_metadata_kind = "LLVMValueMetadataEntriesGetKind"(*mut ValueMetadataEntry, c_uint) -> c_uint;
    dispose_value_metadata = "LLVMDisposeValueMetadataEntries"(*mut ValueMetadataEntry);
    count_basic_blocks = "LLVMCountBasicBlocks"(ValueRef) -> c_uint;
    delete_global = "LLVMDeleteGlobal"(ValueRef);
    set_comdat = "LLVMSetComdat"(ValueRef, ComdatRef);
    get_module_inline_asm = "LLVMGetModuleInlineAsm"(ModuleRef, *mut usize) -> *const c_char;
    set_module_inline_asm = "LLVMSetModuleInlineAsm2"(ModuleRef, *const c_char, usize);
    is_declaration = "LLVMIsDeclaration"(ValueRef) -> Bool;
    get_linkage = "LLVMGetLinkage"(ValueRef) -> Linkage;
    set_linkage = "LLVMSetLinkage"(ValueRef, Linkage);
    set_visibility = "LLVMSetVisibility"(ValueRef, Visibility);
    create_memory_buffer = "LLVMCreateMemoryBufferWithMemoryRangeCopy"(*const c_char, usize, *const c_char)
        -> MemoryBufferRef;
    view_memory_buffer = "LLVMCreateMemoryBufferWithMemoryRange"(*const c_char, usize, *const c_char, Bool)
        -> MemoryBufferRef;
    get_buffer_start = "LLVMGetBufferStart"(MemoryBufferRef) -> *const c_char;
    get_buffer_size = "LLVMGetBufferSize"(MemoryBufferRef) -> usize;
    dispose_memory_buffer = "LLVMDisposeMemoryBuffer"(MemoryBufferRef);
    // Error.h
    get_error_message = "LLVMGetErrorMessage"(ErrorRef) -> *mut c_char;
    dispose_error_message = "LLVMDisposeErrorMessage"(*mut c_char);
    // IRReader.h, BitReader.h and BitWriter.h
    parse_ir = "LLVMParseIRInContext2"(ContextRef, MemoryBufferRef, *mut ModuleRef, *mut *mut c_char) -> Bool;
    parse_bitcode = "LLVMParseBitcodeInContext2"(ContextRef, MemoryBufferRef, *mut ModuleRef) -> Bool;
    read_bitcode_lazily = "LLVMGetBitcodeModuleInContext2"(ContextRef, MemoryBufferRef, *mut ModuleRef) -> Bool;
    write_bitcode = "LLVMWriteBitcodeToMemoryBuffer"(ModuleRef) -> MemoryBufferRef;
    // Linker.h and DebugInfo.h
    link_modules = "LLVMLinkModules2"(ModuleRef, ModuleRef) -> Bool;
    strip_debug_info = "LLVMStripModuleDebugInfo"(ModuleRef) -> Bool;
    // Support.h
    parse_command_line = "LLVMParseCommandLineOptions"(c_int, *const *const c_char, *const c_char);
    // Target.h
    initialize_x86_target_info = "LLVMInitializeX86TargetInfo"();
    initialize_x86_target = "LLVMInitializeX86Target"();
    initialize_x86_target_mc = "LLVMInitializeX86TargetMC"();
    initialize_x86_asm_printer = "LLVMInitializeX86AsmPrinter"();
    initialize_x86_asm_parser = "LLVMInitializeX86AsmParser"();
    initialize_arm64_target_info = "LLVMInitializeAArch64TargetInfo"();
    initialize_arm64_target = "LLVMInitializeAArch64Target"();
    initialize_arm64_target_mc = "LLVMInitializeAArch64TargetMC"();
    initialize_arm64_asm_printer = "LLVMInitializeAArch64AsmPrinter"();
    initialize_arm64_asm_parser = "LLVMInitializeAArch64AsmParser"();
    set_module_data_layout = "LLVMSetModuleDataLayout"(ModuleRef, TargetDataRef);
    dispose_target_data = "LLVMDisposeTargetData"(TargetDataRef);
    // TargetMachine.h
    get_target_from_triple = "LLVMGetTargetFromTriple"(*const c_char, *mut TargetRef, *mut *mut c_char) -> Bool;
    create_machine_options = "LLVMCreateTargetMachineOptions"() -> TargetMachineOptionsRef;
    dispose_machine_options = "LLVMDisposeTargetMachineOptions"(TargetMachineOptionsRef);
    machine_options_set_cpu = "LLVMTargetMachineOptionsSetCPU"(TargetMachineOptionsRef, *const c_char);
    machine_options_set_features = "LLVMTargetMachineOptionsSetFeatures"(TargetMachineOptionsRef, *const c_char);
    machine_options_set_level = "LLVMTargetMachineOptionsSetCodeGenOptLevel"(TargetMachineOptionsRef, CodeGenOptLevel);
    machine_options_set_reloc = "LLVMTargetMachineOptionsSetRelocMode"(TargetMachineOptionsRef, RelocMode);
    create_machine = "LLVMCreateTargetMachineWithOptions"(TargetRef, *const c_char, TargetMachineOptionsRef)
        -> TargetMachineRef;
    dispose_machine = "LLVMDisposeTargetMachine"(TargetMachineRef);
    create_data_layout = "LLVMCreateTargetDataLayout"(TargetMachineRef) -> TargetDataRef;
    get_host_cpu_name = "LLVMGetHostCPUName"() -> *mut c_char;
    get_host_cpu_features = "LLVMGetHostCPUFeatures"() -> *mut c_char;
    emit_to_memory_buffer = "LLVMTargetMachineEmitToMemoryBuffer"(
        TargetMachineRef, ModuleRef, CodeGenFileType, *mut *mut c_char, *mut MemoryBufferRef
    ) -> Bool;
    // Transforms/PassBuilder.h
    run_passes = "LLVMRunPasses"(ModuleRef, *const c_char, TargetMachineRef, PassBuilderOptionsRef) -> ErrorRef;
    create_pass_options = "LLVMCreatePassBuilderOptions"() -> PassBuilderOptionsRef;
    dispose_pass_options = "LLVMDisposePassBuilderOptions"(PassBuilderOptionsRef);
    pass_options_set_verify = "LLVMPassBuilderOptionsSetVerifyEach"(PassBuilderOptionsRef, Bool);
    pass_options_set_interleaving = "LLVMPassBuilderOptionsSetLoopInterleaving"(PassBuilderOptionsRef, Bool);
    pass_options_set_vectorization = "LLVMPassBuilderOptionsSetLoopVectorization"(PassBuilderOptionsRef, Bool);
    pass_options_set_slp = "LLVMPassBuilderOptionsSetSLPVectorization"(PassBuilderOptionsRef, Bool);
    pass_options_set_unrolling = "LLVMPassBuilderOptionsSetLoopUnrolling"(PassBuilderOptionsRef, Bool);
}
