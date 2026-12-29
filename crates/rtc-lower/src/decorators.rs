//! Decorators have no lowering yet (003 T008): a class that has them is refused, since without them it would be another.

use rtc_swc::ast::{Class, ClassMember, Decorator, Module};
use rtc_syntax::walk::{Visit, walk_class, walk_module};

use crate::Unsupported;

/// Each decorator of the module `ast` of `file`.
pub(crate) fn unsupported(file: usize, ast: &Module) -> Vec<Unsupported> {
    let mut finder = Finder { file, found: Vec::new() };
    walk_module(&mut finder, ast);
    finder.found
}

struct Finder {
    file: usize,
    found: Vec<Unsupported>,
}

impl<'a> Visit<'a> for Finder {
    fn class(&mut self, class: &'a Class) {
        let all = class.decorators.iter().chain(class.body.iter().flat_map(of_member));
        let file = self.file;
        self.found.extend(all.map(|one| Unsupported { file, span: one.span, what: "a decorator".to_owned() }));
        walk_class(self, class);
    }
}

fn of_member(member: &ClassMember) -> &[Decorator] {
    match member {
        ClassMember::Method(method) => &method.function.decorators,
        ClassMember::PrivateMethod(method) => &method.function.decorators,
        ClassMember::ClassProp(prop) => &prop.decorators,
        ClassMember::PrivateProp(prop) => &prop.decorators,
        ClassMember::AutoAccessor(accessor) => &accessor.decorators,
        _ => &[],
    }
}
