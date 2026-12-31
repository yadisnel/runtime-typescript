//! The accessors of an object literal: functions that the object keeps, each in a field of its own.

use rtc_analysis::model::Node;
use rtc_analysis::shapes::GETTER;
use rtc_swc::ast::{Function, PropName};

use crate::building::Building;
use crate::context::{FunctionCx, Lower, Scope};
use crate::functions::Source;

impl FunctionCx<'_, '_> {
    /// Puts in the new object the function `function` of an accessor, whose field starts with `prefix`. Its `this` is the
    /// object, which it captures.
    pub fn accessor_property(
        &mut self,
        building: &Building,
        (key, function): (&PropName, &Function),
        prefix: &str,
    ) -> Lower<()> {
        let name = self.key_of(key)?;
        if building.fields.iter().any(|(field, _)| *field == name) {
            // A spread after it gives the property a value.
            return Ok(());
        }
        let property = building.properties.iter().find(|p| p.name == name).map(|p| self.cx.concrete(p.ty));
        let (Some(property), Some(source)) = (property, Source::function(function)) else {
            return self.fail(function.span, "an accessor without a type");
        };
        let ty = self.cx.accessor(property, prefix == GETTER);
        let model = self.cx.shared.model;
        let id = model.function_at(Node::new(self.cx.file, function.span));
        let this = id.filter(|id| model.uses_this(*id)).map(|_| building.object);
        // The class around the literal is not the one of its `this`.
        let scope = self.scope.map(|scope| Scope { is_static: false, key: None, ..scope });
        let value = self.closure_on(&format!("{}.{prefix}{name}", self.name), &source, ty, (this, scope))?;
        self.put(building, &format!("{prefix}{name}"), value, function.span)
    }
}
