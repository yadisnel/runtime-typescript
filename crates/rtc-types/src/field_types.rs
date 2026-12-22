//! Fields without a type or a value (007 FR-001): the official compiler takes their type from what the constructor
//! assigns them, or a static block for a static one. One nothing assigns is TS7008. An `accessor` counts as the field
//! it stands for.

use rtc_swc::ast::{AssignTarget, Class, ClassMember, Expr, Function, Lit, MemberExpr, MemberProp, SimpleAssignTarget};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::codes;
use crate::walk::{Visit, walk_expr};

/// The names `this.name = …` assigns in the statements visited, outside the functions inside them.
struct Assigned(Vec<String>);

impl<'a> Visit<'a> for Assigned {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(_) => return,
            Expr::Assign(assign) => {
                if let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left {
                    self.0.extend(own_member(member));
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn function(&mut self, _function: &'a Function) {}

    fn class(&mut self, _class: &'a Class) {}
}

/// The member of `this` an expression names: `this.name`, `this["name"]`, `this[0]` or `this.#name`.
fn own_member(member: &MemberExpr) -> Option<String> {
    if !matches!(member.obj.as_ref(), Expr::This(_)) {
        return None;
    }
    match &member.prop {
        MemberProp::Ident(name) => Some(name.sym.to_string()),
        MemberProp::PrivateName(name) => Some(format!("#{}", name.name)),
        MemberProp::Computed(computed) => match computed.expr.as_ref() {
            Expr::Lit(Lit::Str(text)) => Some(text.value.to_string_lossy().into_owned()),
            Expr::Lit(Lit::Num(number)) => Some(number.value.to_string()),
            _ => None,
        },
    }
}

/// The members of a class with each `accessor` as its field.
pub(crate) fn with_accessors_as_fields(body: &[ClassMember]) -> Vec<ClassMember> {
    body.iter()
        .map(|member| match member {
            ClassMember::AutoAccessor(accessor) => crate::classes::accessor_field(accessor),
            other => other.clone(),
        })
        .collect()
}

/// Whether the constructor of the class assigns `name`, or one of its static blocks for a static field.
fn assigned_in_class(body: &[ClassMember], name: &str, is_static: bool) -> bool {
    let mut assigned = Assigned(Vec::new());
    for member in body {
        match member {
            ClassMember::Constructor(constructor) if !is_static => {
                constructor.body.iter().flat_map(|b| &b.stmts).for_each(|s| assigned.stmt(s));
            }
            ClassMember::StaticBlock(block) if is_static => block.body.stmts.iter().for_each(|s| assigned.stmt(s)),
            _ => {}
        }
    }
    assigned.0.iter().any(|assigned| assigned == name)
}

impl Checker {
    /// TS7008 at `at` for field `name`, which has neither a type nor a value, when nothing of its class gives it one.
    pub(crate) fn check_untyped_field(&mut self, body: &[ClassMember], name: &str, is_static: bool, at: Span) {
        if assigned_in_class(body, name, is_static) {
            return;
        }
        let message = format!("Member '{name}' implicitly has an 'any' type.");
        self.report_numbered(codes::IMPLICIT_ANY, 7008, at, message);
    }
}
