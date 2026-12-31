//! The safe layer over the table. Each handle owns what it points to and frees it once. A context and everything made in it
//! stay in one thread, which the raw pointers inside them make sure of.
#![expect(unsafe_code)]

mod lazy;
pub mod table;

pub use lazy::LazyModule;

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fmt;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ptr;
use std::sync::OnceLock;

use table::{
    ContextRef, DiagnosticInfoRef, Functions, MemoryBufferRef, ModuleRef, PassBuilderOptionsRef, TargetMachineRef,
    ValueRef,
};

/// The version that rt is written for: the one that `scripts/fetch-pinned.sh` pins and that the pinned `rustc` has.
pub const VERSION: (u32, u32, u32) = (22, 1, 8);

/// `LLVMDSError`.
const SEVERITY_ERROR: u32 = 0;
/// `LLVMHiddenVisibility`.
const HIDDEN: u32 = 1;
/// `LLVMCodeGenLevelAggressive`.
const AGGRESSIVE: u32 = 3;
/// `LLVMRelocPIC`.
const POSITION_INDEPENDENT: u32 = 2;

/// How others see a function or a variable of a module: the ones of `LLVMLinkage` that rt gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Linkage {
    /// Everybody sees it.
    External = 0,
    /// Another module has it: this copy is only to be read, and gives no code.
    AvailableExternally = 1,
    /// Everybody sees it, and a link takes it only when something names it.
    WhenNamed = 3,
    /// Only this module sees it.
    Internal = 8,
}

/// A function or a variable of a module, or another name of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    /// Its name.
    pub name: String,
    /// Whether it is a function.
    pub is_function: bool,
    /// Whether the module only declares it.
    pub is_declaration: bool,
    /// Whether only its module sees it.
    pub is_local: bool,
    /// How many blocks of code it has.
    pub blocks: u32,
    /// The function or the variable that this is another name of.
    pub alias_of: Option<String>,
}

/// LLVM, ready to compile for both targets.
#[derive(Clone, Copy)]
pub struct Llvm(&'static Functions);

impl fmt::Debug for Llvm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Llvm").field(&self.version()).finish()
    }
}

#[cfg(llvm_static)]
fn functions() -> Result<Functions, String> {
    Ok(Functions::linked())
}

#[cfg(not(llvm_static))]
fn functions() -> Result<Functions, String> {
    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    /// `RTLD_NOW`.
    const NOW: c_int = 2;

    let path = option_env!("RT_LLVM_LIBRARY").ok_or("this `rt` was built without LLVM")?;
    // SAFETY: the library of the `rustc` that built this crate, which stays loaded.
    let library = unsafe { dlopen(text(path).as_ptr(), NOW) };
    if library.is_null() {
        return Err(format!("{path} cannot be loaded"));
    }
    // SAFETY: the name ends in a zero, and the addresses are of the pinned LLVM.
    unsafe {
        Functions::found(|name| {
            let address = dlsym(library, text(name).as_ptr());
            (!address.is_null()).then_some(address)
        })
    }
}

/// `text` for C; what follows a zero is lost, as C would lose it.
fn text(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

fn version(functions: &Functions) -> (u32, u32, u32) {
    let (mut major, mut minor, mut patch) = (0, 0, 0);
    // SAFETY: three places for the numbers.
    unsafe { (functions.get_version)(&raw mut major, &raw mut minor, &raw mut patch) };
    (major, minor, patch)
}

/// Refuses an LLVM that is not the one rt is written for: its functions may take other parameters, and it may not read
/// the bitcode of the runtime.
fn check(found: (u32, u32, u32)) -> Result<(), String> {
    if found == VERSION {
        return Ok(());
    }
    let [found, expected] = [found, VERSION].map(|(major, minor, patch)| format!("{major}.{minor}.{patch}"));
    Err(format!("this is LLVM {found}, and `rt` needs LLVM {expected}, that of its pinned `rustc`"))
}

impl Llvm {
    /// LLVM: the one inside this executable, or that of the pinned `rustc`.
    ///
    /// # Errors
    ///
    /// Why this `rt` has none, or that it is of another version than [`VERSION`].
    pub fn load() -> Result<Self, String> {
        static LOADED: OnceLock<Result<Functions, String>> = OnceLock::new();
        let loaded = LOADED.get_or_init(|| {
            let functions = functions()?;
            check(version(&functions))?;
            // SAFETY: they take nothing, and this runs once.
            unsafe {
                (functions.initialize_x86_target_info)();
                (functions.initialize_x86_target)();
                (functions.initialize_x86_target_mc)();
                (functions.initialize_x86_asm_printer)();
                (functions.initialize_x86_asm_parser)();
                (functions.initialize_arm64_target_info)();
                (functions.initialize_arm64_target)();
                (functions.initialize_arm64_target_mc)();
                (functions.initialize_arm64_asm_printer)();
                (functions.initialize_arm64_asm_parser)();
            }
            Ok(functions)
        });
        loaded.as_ref().map(Self).map_err(Clone::clone)
    }

    /// Its version: major, minor and patch.
    pub fn version(self) -> (u32, u32, u32) {
        version(self.0)
    }

    /// Gives LLVM options of its own command line, which are of the whole process. A name it does not know ends the process.
    pub fn options(self, options: &[&str]) {
        let options: Vec<CString> = ["rt"].iter().chain(options).map(|option| text(option)).collect();
        let pointers: Vec<*const c_char> = options.iter().map(|option| option.as_ptr()).collect();
        let count = c_int::try_from(pointers.len()).unwrap_or(c_int::MAX);
        // SAFETY: `count` texts, which LLVM copies.
        unsafe { (self.0.parse_command_line)(count, pointers.as_ptr(), ptr::null()) };
    }

    /// The name of the processor of this machine and its features, as [`MachineOptions`] takes them.
    pub fn host(self) -> (String, String) {
        // SAFETY: both give a message.
        unsafe { (self.message((self.0.get_host_cpu_name)()), self.message((self.0.get_host_cpu_features)())) }
    }

    /// The text of a message, which it frees; empty for none.
    ///
    /// # Safety
    ///
    /// `message` is null or one that LLVM gave to be freed with `LLVMDisposeMessage`.
    unsafe fn message(self, message: *mut c_char) -> String {
        if message.is_null() {
            return String::new();
        }
        // SAFETY: a text of LLVM ends in a zero.
        let out = unsafe { CStr::from_ptr(message) }.to_string_lossy().into_owned();
        // SAFETY: the contract of this function.
        unsafe { (self.0.dispose_message)(message) };
        out
    }

    /// The bytes of a buffer, which it frees.
    ///
    /// # Safety
    ///
    /// `buffer` is one that LLVM gave.
    unsafe fn bytes(self, buffer: MemoryBufferRef) -> Vec<u8> {
        // SAFETY: the buffer has these bytes until it is freed.
        unsafe {
            let start = (self.0.get_buffer_start)(buffer).cast::<u8>();
            let out = std::slice::from_raw_parts(start, (self.0.get_buffer_size)(buffer)).to_vec();
            (self.0.dispose_memory_buffer)(buffer);
            out
        }
    }
}

/// Keeps the errors that LLVM tells while it works in a context.
unsafe extern "C" fn told(info: DiagnosticInfoRef, state: *mut c_void) {
    // SAFETY: the state that `Context::new` gave, which lives as long as the context.
    let state = unsafe { &*state.cast::<Told>() };
    // SAFETY: `info` is right during this call, and its description is a message.
    unsafe {
        if (state.llvm.0.get_diag_info_severity)(info) == SEVERITY_ERROR {
            let message = state.llvm.message((state.llvm.0.get_diag_info_description)(info));
            state.errors.borrow_mut().push(message);
        }
    }
}

struct Told {
    llvm: Llvm,
    errors: RefCell<Vec<String>>,
}

/// Where modules live. The modules of two contexts have nothing in common, so each thread has its own.
pub struct Context {
    raw: ContextRef,
    told: Box<Told>,
}

impl fmt::Debug for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}

impl Context {
    /// An empty context.
    #[must_use]
    pub fn new(llvm: Llvm) -> Self {
        let told_here = Box::new(Told { llvm, errors: RefCell::default() });
        // SAFETY: the state is in a box that the context keeps until it is freed.
        let raw = unsafe {
            let raw = (llvm.0.context_create)();
            let state = ptr::from_ref::<Told>(&told_here).cast_mut().cast::<c_void>();
            (llvm.0.context_set_diagnostic_handler)(raw, Some(told), state);
            raw
        };
        Self { raw, told: told_here }
    }

    fn llvm(&self) -> Llvm {
        self.told.llvm
    }

    /// What LLVM has told since the last time, or `otherwise`.
    fn errors(&self, otherwise: String) -> String {
        let errors = self.told.errors.take();
        if errors.is_empty() { otherwise } else { errors.join("\n") }
    }

    /// Calls `read` with a buffer with a copy of `bytes` and a zero after them, which a text needs.
    fn read(
        &self,
        name: &str,
        bytes: &[u8],
        read: impl FnOnce(MemoryBufferRef, &mut ModuleRef, &mut *mut c_char) -> i32,
    ) -> Result<Module<'_>, String> {
        let functions = self.llvm().0;
        let name = text(name);
        let (mut module, mut message) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: LLVM copies the bytes; the buffer is freed after its only reader.
        let failed = unsafe {
            let buffer = (functions.create_memory_buffer)(bytes.as_ptr().cast(), bytes.len(), name.as_ptr());
            let failed = read(buffer, &mut module, &mut message);
            (functions.dispose_memory_buffer)(buffer);
            failed != 0
        };
        // SAFETY: null, or the message of the reader.
        let message = unsafe { self.llvm().message(message) };
        if failed {
            return Err(self.errors(message));
        }
        let module = Module { context: self, raw: module };
        // SAFETY: LLVM copies the name.
        unsafe { (functions.set_module_identifier)(module.raw, name.as_ptr(), name.as_bytes().len()) };
        Ok(module)
    }

    /// The module that the text of LLVM IR `source` writes.
    ///
    /// # Errors
    ///
    /// What is wrong with the text, with its line.
    pub fn parse(&self, name: &str, source: &str) -> Result<Module<'_>, String> {
        let functions = self.llvm().0;
        self.read(name, source.as_bytes(), |buffer, module, message| {
            // SAFETY: a buffer with a zero after its bytes, and places for the results.
            unsafe { (functions.parse_ir)(self.raw, buffer, module, message) }
        })
    }

    /// The module in `bitcode`.
    ///
    /// # Errors
    ///
    /// When it is not the bitcode of this LLVM.
    pub fn read_bitcode(&self, name: &str, bitcode: &[u8]) -> Result<Module<'_>, String> {
        let functions = self.llvm().0;
        self.read(name, bitcode, |buffer, module, _| {
            // SAFETY: a buffer, and a place for the module.
            unsafe { (functions.parse_bitcode)(self.raw, buffer, module) }
        })
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: its modules borrow it, so none is left.
        unsafe { (self.llvm().0.context_dispose)(self.raw) };
    }
}

/// How the machine code is given: `LLVMCodeGenFileType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// As text.
    Assembly = 0,
    /// As an object of ELF.
    Object = 1,
}

/// A module of LLVM IR.
pub struct Module<'c> {
    context: &'c Context,
    raw: ModuleRef,
}

impl fmt::Debug for Module<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Module").finish_non_exhaustive()
    }
}

impl Drop for Module<'_> {
    fn drop(&mut self) {
        // SAFETY: the module is of this handle only.
        unsafe { (self.functions().dispose_module)(self.raw) };
    }
}

impl Module<'_> {
    fn functions(&self) -> &'static Functions {
        self.context.llvm().0
    }

    /// Its text.
    pub fn text(&self) -> String {
        // SAFETY: a module, whose text is a message.
        unsafe { self.context.llvm().message((self.functions().print_module_to_string)(self.raw)) }
    }

    /// Its bitcode.
    pub fn bitcode(&self) -> Vec<u8> {
        // SAFETY: a module, whose bitcode is a new buffer.
        unsafe { self.context.llvm().bytes((self.functions().write_bitcode)(self.raw)) }
    }

    /// Adds the functions and the variables of `other`.
    ///
    /// # Errors
    ///
    /// When both define the same one, or do not agree on it.
    pub fn link(&self, other: Self) -> Result<(), String> {
        let other = ManuallyDrop::new(other);
        self.link_raw(other.raw)
    }

    /// Links a module of this context, whose owner has let it go.
    fn link_raw(&self, other: ModuleRef) -> Result<(), String> {
        // SAFETY: both are of one context, whose handle they share, and LLVM frees `other` whatever happens.
        let failed = unsafe { (self.functions().link_modules)(self.raw, other) } != 0;
        if failed { Err(self.context.errors("the modules do not go together".to_owned())) } else { Ok(()) }
    }

    /// Takes out what says where its code was written.
    pub fn strip_debug_info(&self) {
        // SAFETY: a module.
        unsafe { (self.functions().strip_debug_info)(self.raw) };
    }

    /// How many of its functions with code have the counts of a profile, and how many there are.
    pub fn profiled(&self) -> (usize, usize) {
        /// The metadata with the counts.
        const COUNTS: &CStr = c"prof";
        /// The length of its name.
        const LENGTH: u32 = 4;
        let functions = self.functions();
        let (mut found, mut all) = (0, 0);
        // SAFETY: the functions of the module, which nothing changes meanwhile, and a list that is freed once.
        unsafe {
            let kind = (functions.get_md_kind_id)(self.context.raw, COUNTS.as_ptr(), LENGTH);
            let mut value = (functions.get_first_function)(self.raw);
            while !value.is_null() {
                if (functions.is_declaration)(value) == 0 {
                    let mut size = 0;
                    let entries = (functions.global_copy_all_metadata)(value, &raw mut size);
                    let has_counts =
                        (0..).zip(0..size).any(|(at, _)| (functions.value_metadata_kind)(entries, at) == kind);
                    (functions.dispose_value_metadata)(entries);
                    found += usize::from(has_counts);
                    all += 1;
                }
                value = (functions.get_next_function)(value);
            }
        }
        (found, all)
    }

    /// Its functions, its variables and the other names of them.
    pub fn symbols(&self) -> Vec<Symbol> {
        let functions = self.functions();
        let mut out = Vec::new();
        let kinds = [
            (functions.get_first_function, functions.get_next_function),
            (functions.get_first_global, functions.get_next_global),
            (functions.get_first_alias, functions.get_next_alias),
        ];
        for (kind, (first, next)) in kinds.into_iter().enumerate() {
            // SAFETY: the values of the module, which nothing changes meanwhile.
            unsafe {
                let mut value = first(self.raw);
                while !value.is_null() {
                    let alias_of = (kind == 2).then(|| self.name_of((functions.get_aliasee)(value)));
                    let is_function = alias_of.as_ref().map_or(kind == 0, |name| {
                        !(functions.get_named_function)(self.raw, text(name).as_ptr()).is_null()
                    });
                    out.push(Symbol {
                        name: self.name_of(value),
                        is_function,
                        is_declaration: (functions.is_declaration)(value) != 0,
                        // `internal` and `private`.
                        is_local: matches!((functions.get_linkage)(value), 8 | 9),
                        blocks: if kind == 0 { (functions.count_basic_blocks)(value) } else { 0 },
                        alias_of,
                    });
                    value = next(value);
                }
            }
        }
        out
    }

    /// The name of `value`, empty when it has none.
    ///
    /// # Safety
    ///
    /// It is a value of this module.
    unsafe fn name_of(&self, value: ValueRef) -> String {
        let mut size = 0;
        // SAFETY: a value of the module, whose name stays while nothing changes it.
        unsafe {
            let name = (self.functions().get_value_name)(value, &raw mut size).cast::<u8>();
            String::from_utf8_lossy(std::slice::from_raw_parts(name, size)).into_owned()
        }
    }

    fn named(&self, name: &str) -> Option<ValueRef> {
        let (functions, name) = (self.functions(), text(name));
        // SAFETY: a name that ends in a zero, with its length.
        let found = unsafe {
            [
                (functions.get_named_function)(self.raw, name.as_ptr()),
                (functions.get_named_global)(self.raw, name.as_ptr()),
                (functions.get_named_alias)(self.raw, name.as_ptr(), name.as_bytes().len()),
            ]
        };
        found.into_iter().find(|value| !value.is_null())
    }

    /// Says who sees the function or the variable `name`, which the module defines; whether there is one.
    pub fn set_linkage(&self, name: &str, linkage: Linkage) -> bool {
        let Some(value) = self.named(name) else { return false };
        // SAFETY: a value of the module.
        unsafe {
            if (self.functions().is_declaration)(value) != 0 {
                return false;
            }
            (self.functions().set_linkage)(value, linkage as u32);
            if linkage == Linkage::AvailableExternally {
                // The linker picks one of the copies of a group, and this is no copy.
                (self.functions().set_comdat)(value, ptr::null_mut());
            }
            if linkage != Linkage::Internal {
                (self.functions().set_visibility)(value, HIDDEN);
            }
        }
        true
    }

    /// The assembly outside its functions, which defines the functions that are written in it.
    pub fn assembly(&self) -> String {
        let mut size = 0;
        // SAFETY: a module, whose assembly stays while nothing changes it.
        unsafe {
            let start = (self.functions().get_module_inline_asm)(self.raw, &raw mut size).cast::<u8>();
            String::from_utf8_lossy(std::slice::from_raw_parts(start, size)).into_owned()
        }
    }

    /// Takes out what [`Self::assembly`] gives.
    pub fn delete_assembly(&self) {
        // SAFETY: a module, and no text.
        unsafe { (self.functions().set_module_inline_asm)(self.raw, c"".as_ptr(), 0) };
    }

    /// Takes out the variable `name`, which nothing uses.
    pub fn delete_variable(&self, name: &str) {
        let (functions, name) = (self.functions(), text(name));
        // SAFETY: a name that ends in a zero, and a variable of the module.
        unsafe {
            let value = (functions.get_named_global)(self.raw, name.as_ptr());
            if !value.is_null() {
                (functions.delete_global)(value);
            }
        }
    }

    /// Runs `passes`, written as `opt -passes` takes them, for the machine `machine`.
    ///
    /// # Errors
    ///
    /// When there is no such pass, or what a pass finds.
    pub fn run(&self, passes: &str, machine: &Machine, options: PassOptions) -> Result<(), String> {
        let functions = self.functions();
        let passes = text(passes);
        // SAFETY: a module and a machine, and options that are freed after their only use.
        let error = unsafe {
            let made: PassBuilderOptionsRef = (functions.create_pass_options)();
            (functions.pass_options_set_verify)(made, c_int::from(options.verifies));
            (functions.pass_options_set_interleaving)(made, c_int::from(options.vectorizes));
            (functions.pass_options_set_vectorization)(made, c_int::from(options.vectorizes));
            (functions.pass_options_set_slp)(made, c_int::from(options.vectorizes));
            (functions.pass_options_set_unrolling)(made, c_int::from(options.vectorizes));
            let error = (functions.run_passes)(self.raw, passes.as_ptr(), machine.raw, made);
            (functions.dispose_pass_options)(made);
            error
        };
        if error.is_null() {
            let told = self.context.told.errors.take();
            return if told.is_empty() { Ok(()) } else { Err(told.join("\n")) };
        }
        // SAFETY: the error of the passes, whose message is freed with its own function.
        Err(unsafe {
            let message = (functions.get_error_message)(error);
            let out = CStr::from_ptr(message).to_string_lossy().into_owned();
            (functions.dispose_error_message)(message);
            out
        })
    }
}

/// What the passes do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassOptions {
    /// Checks the module after each pass.
    pub verifies: bool,
    /// Turns loops into vectors, and unrolls them.
    pub vectorizes: bool,
}

/// The machine that the code is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MachineOptions<'a> {
    /// The architecture and its system.
    pub triple: &'a str,
    /// The name of the processor.
    pub cpu: &'a str,
    /// Its features, as in `+avx2,-fma`.
    pub features: &'a str,
}

/// A machine to compile for. The code it gives works at any address.
pub struct Machine {
    llvm: Llvm,
    raw: TargetMachineRef,
    /// It stays in its thread.
    _here: PhantomData<*const ()>,
}

impl fmt::Debug for Machine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Machine").finish_non_exhaustive()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        // SAFETY: the machine is of this handle only.
        unsafe { (self.llvm.0.dispose_machine)(self.raw) };
    }
}

impl Machine {
    /// The machine of `options`.
    ///
    /// # Errors
    ///
    /// When LLVM has no such architecture.
    pub fn new(llvm: Llvm, options: MachineOptions<'_>) -> Result<Self, String> {
        let functions = llvm.0;
        let [triple, cpu, features] = [options.triple, options.cpu, options.features].map(text);
        let (mut target, mut message) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: texts that end in a zero, places for the results, and options that are freed after their only use.
        let raw = unsafe {
            if (functions.get_target_from_triple)(triple.as_ptr(), &raw mut target, &raw mut message) != 0 {
                return Err(llvm.message(message));
            }
            let made = (functions.create_machine_options)();
            (functions.machine_options_set_cpu)(made, cpu.as_ptr());
            (functions.machine_options_set_features)(made, features.as_ptr());
            (functions.machine_options_set_level)(made, AGGRESSIVE);
            (functions.machine_options_set_reloc)(made, POSITION_INDEPENDENT);
            let raw = (functions.create_machine)(target, triple.as_ptr(), made);
            (functions.dispose_machine_options)(made);
            raw
        };
        if raw.is_null() {
            return Err(format!("LLVM does not compile for {}", options.triple));
        }
        Ok(Self { llvm, raw, _here: PhantomData })
    }

    /// Gives `module` the sizes and the alignments of this machine, which the passes read.
    pub fn lay_out(&self, module: &Module<'_>) {
        let functions = self.llvm.0;
        // SAFETY: a machine and a module, which copies the layout.
        unsafe {
            let layout = (functions.create_data_layout)(self.raw);
            (functions.set_module_data_layout)(module.raw, layout);
            (functions.dispose_target_data)(layout);
        }
    }

    /// The machine code of `module`.
    ///
    /// # Errors
    ///
    /// When the machine cannot do something of the module.
    pub fn emit(&self, module: &Module<'_>, form: Form) -> Result<Vec<u8>, String> {
        let (mut message, mut buffer) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: a machine and a module, with places for the results. The message, when there is one, is of LLVM.
        unsafe {
            let failed = (self.llvm.0.emit_to_memory_buffer)(
                self.raw,
                module.raw,
                form as u32,
                &raw mut message,
                &raw mut buffer,
            );
            let message = self.llvm.message(message);
            if failed != 0 {
                return Err(module.context.errors(message));
            }
            let bytes = self.llvm.bytes(buffer);
            let told = module.context.told.errors.take();
            if told.is_empty() { Ok(bytes) } else { Err(told.join("\n")) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VERSION, check};

    #[test]
    fn another_version_is_refused() {
        assert_eq!(check(VERSION), Ok(()));
        for found in [(21, 1, 8), (22, 2, 0), (22, 1, 7)] {
            let message = check(found).expect_err("another version");
            assert!(message.starts_with(&format!("this is LLVM {}.{}.{},", found.0, found.1, found.2)), "{message}");
            assert!(message.contains("needs LLVM 22.1.8"), "{message}");
        }
    }
}
