//! The classes that `std/lang/` has for objects of the global scope (019 FR-005, FR-010, FR-012). A program is checked
//! with the interfaces of the library, whose errors are the official ones. Linking makes each interface another name of
//! its class, and each use of the global a use of the class, so what comes after finds only classes of a module.

use std::collections::HashMap;

use rtc_swc::ast::{Expr, Ident};

use crate::intern::{Property, Type, TypeId, well_known};
use crate::ir::{ClassIr, ModuleIr, Program, SymbolId};

/// The name of each interface, that of its class, and the module that declares it.
const CLASSES: [(&str, &str, &str); 8] = [
    ("Map", "Map", "rt:lang/collections.ts"),
    ("Set", "Set", "rt:lang/collections.ts"),
    ("Date", "Date", "rt:lang/date.ts"),
    ("IteratorObject", "Iterator", "rt:lang/iterator.ts"),
    ("ArrayIterator", "Iterator", "rt:lang/iterator.ts"),
    ("MapIterator", "Iterator", "rt:lang/iterator.ts"),
    ("SetIterator", "Iterator", "rt:lang/iterator.ts"),
    ("StringIterator", "Iterator", "rt:lang/iterator.ts"),
];

/// The names that a program writes when it uses one of the classes.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    CLASSES.iter().map(|(_, class, _)| *class)
}

/// The names of the interfaces.
pub(crate) fn interfaces() -> impl Iterator<Item = &'static str> {
    CLASSES.iter().map(|(interface, ..)| *interface)
}

/// The classes of a program by the name of their global: the symbol, the type of its value and the file.
pub(crate) struct Classes(HashMap<&'static str, (SymbolId, TypeId, usize)>);

impl Classes {
    /// Finds the classes in `modules` and makes each interface another name of its class.
    pub(crate) fn of(program: &mut Program, modules: &mut [ModuleIr]) -> Self {
        let (mut out, mut bases) = (HashMap::new(), HashMap::new());
        for (interface, class, module) in CLASSES {
            let Some(module) = modules.iter().find(|m| m.name == module) else { continue };
            let exported = module.export_symbols.iter().find(|(name, _)| name == class);
            let Some((_, symbol)) = exported else { continue };
            let declared = |c: &ClassIr| c.library.is_none() && c.file == module.file && c.name == class;
            let Some(id) = program.classes.iter().position(declared) else { continue };
            let info = &program.classes[id];
            out.insert(class, (program.target_of(*symbol), info.value, module.file));
            bases.insert(class, id);
            let instance = info.instance;
            if let Some(generic) = program.library_generics.get(interface) {
                program.types.rename_as(*generic, instance);
            }
        }
        crate::lang_bases::extend(program, modules, &bases);
        Self(out)
    }

    /// The static members of the class that `expr`, a global that nothing in the module of `file` declares, names.
    pub(crate) fn statics_of(&self, program: &Program, file: usize, expr: &Expr) -> Option<Vec<Property>> {
        let Expr::Ident(name) = expr else { return None };
        let (_, value, _) = self.0.get(&*name.sym).filter(|_| program.symbol_of(file, name).is_none())?;
        program.classes.iter().find(|class| class.value == *value).map(|class| class.statics.clone())
    }

    /// Makes `name`, a global that nothing in the module of `file` declares, the class with that name, and gives the
    /// file of the class.
    pub(crate) fn read(&self, program: &mut Program, file: usize, name: &Ident) -> Option<usize> {
        let (symbol, ty, class_file) = *self.0.get(&*name.sym)?;
        program.set_reference(file, name, (symbol, ty));
        Some(class_file)
    }
}

impl crate::intern::Interner {
    /// Makes the generic type `interface` another name of the class whose instances are `instance`. The class takes the
    /// first type arguments of the interface, and what an iterator of the library has for those that the interface lacks:
    /// `undefined` as the type of its last value and `unknown` as that of what it is sent.
    fn rename_as(&mut self, interface: u32, instance: TypeId) {
        let class = self.generic_with_body(instance).filter(|class| !self.generic_params(*class).is_empty());
        if self.generic_params(interface).is_empty() {
            self.close_body(interface);
        }
        let body = class.map_or(instance, |class| {
            let count = self.generic_params(class).len();
            let params: Vec<u32> = self.generic_params(interface).into_iter().take(count).collect();
            let mut args: Vec<TypeId> = params.into_iter().map(|param| self.intern(Type::Param(param))).collect();
            let given = args.len();
            args.extend(
                [well_known::UNKNOWN, well_known::UNDEFINED, well_known::UNKNOWN].iter().take(count).skip(given),
            );
            self.intern(Type::Instance { generic: class, args })
        });
        self.set_generic_body(interface, body);
        self.close_opened(interface);
    }
}
