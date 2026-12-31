//! `import.meta`, whose members are constants of the build, and `new.target`, the class that a constructor
//! makes an object of.

use rtc_swc::ast::{MetaPropExpr, MetaPropKind, Module};

use crate::binder::{Checker, ThisContext};
use crate::intern::{Property, Type, TypeId, well_known};

/// The type of `import.meta` in the declarations of the environment.
const IMPORT_META: &str = "ImportMeta";
/// Its members, for a program without those declarations.
const MEMBERS: [&str; 3] = ["url", "filename", "dirname"];

impl Checker {
    pub(crate) fn meta_property(&mut self, meta: &MetaPropExpr) -> TypeId {
        match meta.kind {
            MetaPropKind::ImportMeta => self.lookup_type(IMPORT_META).unwrap_or_else(|| self.import_meta()),
            MetaPropKind::NewTarget if self.declared.misplaced_targets.contains(&(self.file, meta.span.lo)) => {
                well_known::ERROR
            }
            MetaPropKind::NewTarget => self.new_target(),
        }
    }

    /// Reports each `new.target` of `module` where no `new` gives it a class.
    pub(crate) fn check_target_places(&mut self, module: &Module) {
        for span in crate::target_places::misplaced(module) {
            self.declared.misplaced_targets.insert((self.file, span.lo));
            let message = "Meta-property 'new.target' is only allowed in the body of a function declaration, function \
                           expression, or constructor.";
            self.report_official(17013, span, message.to_owned());
        }
    }

    fn import_meta(&mut self) -> TypeId {
        let member = |name: &str| Property { readonly: true, ..Property::new(name, well_known::STRING) };
        self.types.intern(Type::Object { properties: MEMBERS.map(member).to_vec(), calls: Vec::new() })
    }

    /// The class of the constructor that this code is in, itself or in an arrow. A function in a constructor has a
    /// `new.target` of its own.
    fn new_target(&self) -> TypeId {
        let Some(class) = self.constructors.last().map(|id| &self.classes[*id as usize]) else {
            return well_known::ERROR;
        };
        match self.this_types.last() {
            Some(ThisContext::Typed(this)) if *this == class.instance => class.value,
            _ => well_known::ERROR,
        }
    }
}
