//! The classes that `std/lang/` has for objects of the global scope (019 FR-005, FR-010, FR-012). A program is checked
//! with the interfaces of the library, whose errors are the official ones. Linking makes each interface another name of
//! its class, and each use of the global a use of the class, so what comes after finds only classes of a module.

use std::collections::HashMap;

use rtc_swc::ast::{Expr, Ident, MemberExpr, MemberProp};
use rtc_swc::common::Span;

use crate::intern::{Property, Type, TypeId, well_known};
use crate::ir::{ModuleIr, Program, SymbolId};

/// The module of the twelve classes of typed arrays.
const TYPED_ARRAYS: &str = "rt:lang/typed_arrays.ts";

/// The name of each interface, that of its class, and the module that declares it.
const CLASSES: [(&str, &str, &str); 17] = [
    ("Map", "Map", "rt:lang/collections.ts"),
    ("Set", "Set", "rt:lang/collections.ts"),
    ("IteratorObject", "Iterator", "rt:lang/iterator.ts"),
    ("ArrayBuffer", "ArrayBuffer", "rt:lang/array_buffer.ts"),
    ("DataView", "DataView", "rt:lang/data_view.ts"),
    ("Int8Array", "Int8Array", TYPED_ARRAYS),
    ("Uint8Array", "Uint8Array", TYPED_ARRAYS),
    ("Uint8ClampedArray", "Uint8ClampedArray", TYPED_ARRAYS),
    ("Int16Array", "Int16Array", TYPED_ARRAYS),
    ("Uint16Array", "Uint16Array", TYPED_ARRAYS),
    ("Int32Array", "Int32Array", TYPED_ARRAYS),
    ("Uint32Array", "Uint32Array", TYPED_ARRAYS),
    ("Float16Array", "Float16Array", TYPED_ARRAYS),
    ("Float32Array", "Float32Array", TYPED_ARRAYS),
    ("Float64Array", "Float64Array", TYPED_ARRAYS),
    ("BigInt64Array", "BigInt64Array", TYPED_ARRAYS),
    ("BigUint64Array", "BigUint64Array", TYPED_ARRAYS),
];

/// The names that a program writes when it uses one of the classes.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    CLASSES.iter().map(|(_, class, _)| *class)
}

/// The names of the interfaces.
pub(crate) fn interfaces() -> impl Iterator<Item = &'static str> {
    CLASSES.iter().map(|(interface, ..)| *interface)
}

/// The classes that a program may use.
#[derive(Default)]
pub(crate) struct Classes {
    /// By the name of their global: the symbol, the type of its value and the file.
    by_name: HashMap<&'static str, (SymbolId, TypeId, usize)>,
    /// The generic types of the interfaces, each of them another name of its class.
    interfaces: Vec<u32>,
}

impl Classes {
    /// Finds the classes in `modules` and makes each interface another name of its class.
    pub(crate) fn of(program: &mut Program, modules: &[ModuleIr]) -> Self {
        let mut out = Self::default();
        for (interface, class, module) in CLASSES {
            let Some(module) = modules.iter().find(|m| m.name == module) else { continue };
            let exported = module.export_symbols.iter().find(|(name, _)| name == class);
            let Some((_, symbol)) = exported else { continue };
            let Some(info) = program.classes.iter().find(|c| c.file == module.file && c.name == class) else {
                continue;
            };
            out.by_name.insert(class, (program.target_of(*symbol), info.value, module.file));
            let instance = info.instance;
            if let Some(generic) = program.library_generics.get(interface) {
                program.types.rename_as(*generic, instance);
                out.interfaces.push(*generic);
            }
        }
        out
    }

    /// Makes `name`, a global that nothing in the module of `file` declares, the class with that name, and gives the
    /// file of the class.
    pub(crate) fn read(&self, program: &mut Program, file: usize, name: &Ident) -> Option<usize> {
        let (symbol, ty, class_file) = *self.by_name.get(&*name.sym)?;
        program.set_reference(file, name, (symbol, ty));
        Some(class_file)
    }

    /// Gives the call at `span` of `member`, a member of one of the classes, the type of the method of the class and its
    /// type arguments: those of the interface may have other type parameters, and more than one signature.
    pub(crate) fn call(&self, program: &mut Program, file: usize, (member, span): (&MemberExpr, Span)) {
        let Some(method) = self.method(program, file, member) else { return };
        let Type::Object { calls, .. } = program.types.get(method) else { return };
        let [signature] = calls.as_slice() else { return };
        let params = signature.type_params.clone();
        let given = program.type_arguments_at(file, span).map(|given| given.arguments.clone());
        let given = given.filter(|given| given.len() == params.len());
        let arguments = given.unwrap_or_else(|| {
            let default = |param: &u32| program.types.type_default(*param).unwrap_or(well_known::UNKNOWN);
            params.iter().map(default).collect()
        });
        program.set_type(file, &Expr::Member(member.clone()), method);
        program.set_arguments(file, span, arguments);
    }

    /// The type of the method that `member` names, when what it is read of is one of the classes or an object of one.
    fn method(&self, program: &mut Program, file: usize, member: &MemberExpr) -> Option<TypeId> {
        let MemberProp::Ident(name) = &member.prop else { return None };
        let is_it = |property: &&Property| property.name == *name.sym;
        if let Expr::Ident(object) = &*member.obj
            && let Some((_, value, class_file)) = self.by_name.get(&*object.sym)
            && program.symbol_of(file, object).is_none()
        {
            let class = program.classes.iter().find(|class| class.file == *class_file && class.value == *value)?;
            return class.statics.iter().find(is_it).map(|property| property.ty);
        }
        let object = program.type_of(file, &member.obj)?;
        let object = program.types.without_undefined(object);
        let Type::Instance { generic, .. } = program.types.get(object) else { return None };
        if !self.interfaces.contains(generic) {
            return None;
        }
        let object = program.types.expand(object);
        let Type::Object { properties, .. } = program.types.get(object) else { return None };
        properties.iter().find(is_it).map(|property| property.ty)
    }
}

impl crate::intern::Interner {
    /// Makes the generic type `interface` another name of the class whose instances are `instance`, which takes the
    /// first type arguments of the interface.
    fn rename_as(&mut self, interface: u32, instance: TypeId) {
        let class = self.generic_with_body(instance);
        let body = class.map_or(instance, |class| {
            let count = self.generic_params(class).len();
            let params: Vec<u32> = self.generic_params(interface).into_iter().take(count).collect();
            let args = params.into_iter().map(|param| self.intern(Type::Param(param))).collect();
            self.intern(Type::Instance { generic: class, args })
        });
        self.close_body(interface);
        self.set_generic_body(interface, body);
        self.close_opened(interface);
    }
}
