//! Modules whose code is read from their bitcode when another module takes it: what nobody takes costs neither time nor
//! memory.

use std::ffi::c_uint;
use std::fmt;
use std::mem::ManuallyDrop;
use std::ptr;

use super::{Context, HIDDEN, Linkage, Module, Symbol, text};

/// The index of the attributes of a function itself. Zero is that of its result, and its parameters go from one.
const FUNCTION: c_uint = c_uint::MAX;

/// A module without the code of its functions, which can only be linked into another.
pub struct LazyModule<'c>(Module<'c>);

impl fmt::Debug for LazyModule<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LazyModule").finish_non_exhaustive()
    }
}

impl Context {
    /// The module in `bitcode`, which it reads while it is linked.
    ///
    /// # Errors
    ///
    /// When it is not the bitcode of this LLVM.
    pub fn read_lazily<'c>(&'c self, name: &str, bitcode: &'c [u8]) -> Result<LazyModule<'c>, String> {
        let functions = self.llvm().0;
        let name = text(name);
        let mut module = ptr::null_mut();
        // SAFETY: the bytes live as long as the module, which frees the buffer over them. Without a module nobody else has
        // the buffer.
        unsafe {
            let buffer = (functions.view_memory_buffer)(bitcode.as_ptr().cast(), bitcode.len(), name.as_ptr(), 0);
            if (functions.read_bitcode_lazily)(self.raw, buffer, &raw mut module) != 0 {
                (functions.dispose_memory_buffer)(buffer);
                return Err(self.errors("this is no bitcode".to_owned()));
            }
        }
        Ok(LazyModule(Module { context: self, raw: module }))
    }
}

impl LazyModule<'_> {
    /// Its functions and its variables with a name. None of its functions has blocks yet.
    pub fn symbols(&self) -> Vec<Symbol> {
        self.0.symbols()
    }

    /// As [`Module::set_linkage`].
    pub fn set_linkage(&self, name: &str, linkage: Linkage) -> bool {
        self.0.set_linkage(name, linkage)
    }

    /// As [`Module::strip_debug_info`], also for the code that is not read yet.
    pub fn strip_debug_info(&self) {
        self.0.strip_debug_info();
    }

    /// As [`Module::assembly`].
    pub fn assembly(&self) -> String {
        self.0.assembly()
    }

    /// As [`Module::delete_assembly`].
    pub fn delete_assembly(&self) {
        self.0.delete_assembly();
    }

    /// As [`Module::delete_variable`].
    pub fn delete_variable(&self, name: &str) {
        self.0.delete_variable(name);
    }

    /// Leaves the function `name`, or the other name `name` of a function, as one of another module; whether there is one.
    pub fn only_declare(&self, name: &str) -> bool {
        let functions = self.0.functions();
        let name = text(name);
        // SAFETY: a function of the module, whose place its declaration takes before it is deleted. Both have the same
        // type, and the lists of attributes have the length that LLVM says.
        unsafe {
            let alias = (functions.get_named_alias)(self.0.raw, name.as_ptr(), name.as_bytes().len());
            if !alias.is_null() {
                // Nothing deletes one, but a link leaves one that nobody names.
                let declared = (functions.add_function)(self.0.raw, c"".as_ptr(), (functions.value_type)(alias));
                (functions.set_visibility)(declared, HIDDEN);
                (functions.replace_all_uses)(alias, declared);
                (functions.set_linkage)(alias, Linkage::WhenNamed as u32);
                (functions.set_value_name)(alias, c"".as_ptr(), 0);
                (functions.set_value_name)(declared, name.as_ptr(), name.as_bytes().len());
                return true;
            }
            let defined = (functions.get_named_function)(self.0.raw, name.as_ptr());
            if defined.is_null() || (functions.is_declaration)(defined) != 0 {
                return false;
            }
            let declared = (functions.add_function)(self.0.raw, c"".as_ptr(), (functions.value_type)(defined));
            (functions.set_call_convention)(declared, (functions.get_call_convention)(defined));
            (functions.set_unnamed_address)(declared, (functions.get_unnamed_address)(defined));
            (functions.set_visibility)(declared, HIDDEN);
            for place in (0..=(functions.count_params)(defined)).chain([FUNCTION]) {
                let count = (functions.count_attributes)(defined, place);
                let mut attributes = vec![ptr::null_mut(); count as usize];
                (functions.get_attributes)(defined, place, attributes.as_mut_ptr());
                for attribute in attributes {
                    (functions.add_attribute)(declared, place, attribute);
                }
            }
            (functions.replace_all_uses)(defined, declared);
            (functions.delete_function)(defined);
            (functions.set_value_name)(declared, name.as_ptr(), name.as_bytes().len());
        }
        true
    }
}

impl Module<'_> {
    /// As [`Module::link`]: reads from `other` the code that goes into this module.
    ///
    /// # Errors
    ///
    /// Those of [`Module::link`], and code that cannot be read.
    pub fn link_lazily(&self, other: LazyModule<'_>) -> Result<(), String> {
        let other = ManuallyDrop::new(other.0);
        self.link_raw(other.raw)
    }
}
