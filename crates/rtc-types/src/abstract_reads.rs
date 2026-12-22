//! The reads of an abstract property while its object is built (TS2715): the class that gives it a value has not run
//! yet. A function written there runs later, so what it reads is there.

use rtc_swc::ast::{Expr, ObjectPatProp, Pat};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, ThisContext};
use crate::classes::prop_name;

impl Checker {
    /// Checks with `check` what runs while an instance of the class is built: the value of a field, or the parameters
    /// of its constructor.
    pub(crate) fn while_building<T>(&mut self, check: impl FnOnce(&mut Self) -> T) -> T {
        let outer = self.declared.members.building.replace(self.returns.len());
        let given = check(self);
        self.declared.members.building = outer;
        given
    }

    /// TS2715 for `object.name` when `object` is a `this` still being built and `name` an abstract property of it.
    pub(crate) fn check_abstract_read(&mut self, object: &Expr, name: &str, at: Span) {
        if !matches!(object, Expr::This(_)) || !self.is_building() {
            return;
        }
        let Some(owner) = self.class_stack.last().and_then(|class| self.abstract_owner(*class, name)) else { return };
        let class = &self.classes[owner as usize].name;
        let message = format!("Abstract property '{name}' in class '{class}' cannot be accessed in the constructor.");
        self.report_official(2715, at, message);
    }

    /// [`Self::check_abstract_read`] for each property that `pattern` takes from `value`.
    pub(crate) fn check_abstract_parts(&mut self, pattern: &Pat, value: &Expr) {
        let Pat::Object(object) = pattern else { return };
        for part in &object.props {
            match part {
                ObjectPatProp::KeyValue(pair) => {
                    if let Some(name) = prop_name(&pair.key) {
                        self.check_abstract_read(value, &name, pair.key.span());
                    }
                }
                ObjectPatProp::Assign(assign) => {
                    self.check_abstract_read(value, &assign.key.id.sym, assign.key.id.span);
                }
                ObjectPatProp::Rest(_) => {}
            }
        }
    }

    /// Whether what is being checked runs while an instance of the innermost class is built.
    fn is_building(&self) -> bool {
        let in_constructor = self.returns.last().is_some_and(|function| function.instance.is_some());
        (in_constructor || self.declared.members.building == Some(self.returns.len()))
            && matches!(self.this_types.last(), Some(ThisContext::Typed(_)))
    }

    /// The class that declares `name` as an abstract property, when `class` has it without a value.
    fn abstract_owner(&self, class: u32, name: &str) -> Option<u32> {
        if !self.classes[class as usize].abstract_members.iter().any(|member| member == name) {
            return None;
        }
        let mut current = Some(class);
        while let Some(id) = current {
            if self.declared.members.abstract_properties.contains(&(id, name.to_owned())) {
                return Some(id);
            }
            current = self.classes[id as usize].base;
        }
        None
    }
}
