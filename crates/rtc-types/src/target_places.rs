//! Where a program may write `new.target`: in a constructor and in a function that is no method, with their parameters and
//! the arrows inside (TS17013). Outside of every function and class it is an error of the syntax.

use rtc_swc::ast::{Class, ClassMember, Constructor, Decl, DefaultDecl, Expr, Function, MetaPropKind, Module};
use rtc_swc::ast::{Decorator, ModuleDecl, ModuleItem, PropName};
use rtc_swc::common::Span;

use crate::walk::{Visit, walk_constructor, walk_decl, walk_expr, walk_function, walk_item, walk_module};

/// What is around the walk.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Around {
    Module,
    /// A function or a constructor.
    Function,
    /// A method, a field or a static block.
    Member,
}

struct Places {
    around: Around,
    /// Whether the next function is no method.
    is_plain: bool,
    found: Vec<Span>,
}

/// Each `new.target` of `module` in a method, in a field or in a static block.
pub(crate) fn misplaced(module: &Module) -> Vec<Span> {
    let mut places = Places { around: Around::Module, is_plain: false, found: Vec::new() };
    walk_module(&mut places, module);
    places.found
}

impl Places {
    fn inside(&mut self, around: Around, walk: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.around, around);
        walk(self);
        self.around = before;
    }

    /// The value of a field.
    fn field(&mut self, value: Option<&Expr>) {
        self.inside(Around::Member, |places| value.iter().for_each(|value| places.expr(value)));
    }

    /// The decorators and the computed name of a member, which are of the code around the class.
    fn beside(&mut self, decorators: &[Decorator], name: Option<&PropName>) {
        let around = if self.around == Around::Module { Around::Member } else { self.around };
        self.inside(around, |places| {
            for decorator in decorators {
                places.expr(&decorator.expr);
            }
            if let Some(PropName::Computed(name)) = name {
                places.expr(&name.expr);
            }
        });
        self.is_plain = false;
    }
}

impl<'a> Visit<'a> for Places {
    fn item(&mut self, item: &'a ModuleItem) {
        self.is_plain = matches!(item, ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export))
            if matches!(export.decl, DefaultDecl::Fn(_)));
        walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        self.is_plain = matches!(decl, Decl::Fn(_));
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::MetaProp(meta) = expr
            && meta.kind == MetaPropKind::NewTarget
            && self.around == Around::Member
        {
            self.found.push(meta.span);
        }
        self.is_plain = matches!(expr, Expr::Fn(_));
        walk_expr(self, expr);
    }

    fn function(&mut self, function: &'a Function) {
        let around = if std::mem::take(&mut self.is_plain) { Around::Function } else { Around::Member };
        self.inside(around, |places| walk_function(places, function));
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        self.inside(Around::Function, |places| walk_constructor(places, constructor));
    }

    fn class(&mut self, class: &'a Class) {
        self.beside(&class.decorators, None);
        class.super_class.iter().for_each(|parent| self.expr(parent));
        for member in &class.body {
            self.is_plain = false;
            match member {
                ClassMember::Constructor(constructor) => self.constructor(constructor),
                ClassMember::Method(method) => {
                    self.beside(&method.function.decorators, Some(&method.key));
                    self.function(&method.function);
                }
                ClassMember::PrivateMethod(method) => {
                    self.beside(&method.function.decorators, None);
                    self.function(&method.function);
                }
                ClassMember::StaticBlock(block) => {
                    self.inside(Around::Member, |places| places.statements(&block.body.stmts));
                }
                ClassMember::ClassProp(field) => {
                    self.beside(&field.decorators, Some(&field.key));
                    self.field(field.value.as_deref());
                }
                ClassMember::PrivateProp(field) => {
                    self.beside(&field.decorators, None);
                    self.field(field.value.as_deref());
                }
                ClassMember::AutoAccessor(field) => self.field(field.value.as_deref()),
                ClassMember::TsIndexSignature(_) | ClassMember::Empty(_) => {}
            }
        }
    }
}
