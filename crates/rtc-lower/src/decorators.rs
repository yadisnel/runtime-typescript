//! The checker gives the compiler each decorated class written without decorators (003 T008, `rtc_types::decorated`). A
//! program that still has them is one whose classes cannot be written so: it is refused, since without its decorators it
//! would be another.

use rtc_swc::ast::{Class, ClassMember, Decorator, Module};
use rtc_syntax::walk::{Visit, walk_class, walk_module};

use crate::Unsupported;

/// Each decorator of the module `ast` of `file`; `why` says what stops it, when it is known.
pub(crate) fn unsupported(file: usize, ast: &Module, why: Option<&str>) -> Vec<Unsupported> {
    let what = why.map_or_else(|| "a decorator".to_owned(), |why| format!("a decorator of this member ({why})"));
    let mut finder = Finder { file, what, found: Vec::new() };
    walk_module(&mut finder, ast);
    finder.found
}

struct Finder {
    file: usize,
    what: String,
    found: Vec<Unsupported>,
}

impl<'a> Visit<'a> for Finder {
    fn class(&mut self, class: &'a Class) {
        let all = class.decorators.iter().chain(class.body.iter().flat_map(of_member));
        let (file, what) = (self.file, &self.what);
        self.found.extend(all.map(|one| Unsupported { file, span: one.span, what: what.clone() }));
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
