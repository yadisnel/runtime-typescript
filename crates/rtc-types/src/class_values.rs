//! Class values and the types of fields without an annotation (007 FR-004): a class fits a type through its statics
//! and its constructor, as an object with a construct signature does, and a field has the type of its initializer.

use rtc_swc::ast::{Accessibility, ClassProp, Expr, ObjectLit, Pat, Prop, PropOrSpread};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::intern::{ABSTRACT_CONSTRUCT_KEY, CONSTRUCT_KEY, Property, Signature, Type, TypeId, well_known};

impl Checker {
    /// Keeps the members of the value of class `id` for the relations: its statics, `prototype`, what every function
    /// has, and its constructor when any code may call it.
    pub(crate) fn record_class_value(&mut self, id: u32) {
        let info = self.classes[id as usize].clone();
        let mut properties = vec![
            Property::new("prototype", info.instance),
            Property::new("name", well_known::STRING),
            Property::new("length", well_known::NUMBER),
        ];
        for own in info.statics {
            let inferred = self.declared.inferred_members.get(&(id, true, own.name.clone())).copied();
            properties.retain(|p| p.name != own.name);
            properties.push(Property { ty: inferred.unwrap_or(own.ty), ..own });
        }
        let hidden = matches!(info.constructor_access, Some(Accessibility::Private | Accessibility::Protected));
        if !hidden {
            let key = if info.is_abstract { ABSTRACT_CONSTRUCT_KEY } else { CONSTRUCT_KEY };
            let construct = self.types.intern(Type::Object { properties: Vec::new(), calls: vec![info.construct] });
            properties.push(Property { readonly: true, ..Property::new(key, construct) });
        }
        let value = self.types.object(properties, Vec::new());
        if self.types.set_class_value(id, value) {
            self.relations.forget();
        }
    }

    /// Checks the initializer of a field without an annotation, whose class value the context may expect to fit a
    /// type, and keeps the type it gives the field for the reads after it.
    pub(crate) fn infer_field(&mut self, id: u32, prop: &ClassProp, value: &Expr) {
        let name = self.class_key_name(&prop.key);
        let context = self.declared.class_context.filter(|_| prop.is_static);
        let context = context.zip(name.as_ref()).and_then(|(expected, name)| self.contextual_property(expected, name));
        let ty = self.check_expr(value, context);
        let Some(name) = name else { return };
        // One of a generic class names its type parameters, which each instance replaces.
        if ty == well_known::ERROR || !self.classes[id as usize].construct.type_params.is_empty() {
            return;
        }
        let keeps_literal = prop.readonly || context.is_some_and(|c| self.assignable(ty, c));
        let ty = if keeps_literal { ty } else { self.widened_value(value, ty) };
        self.declared.inferred_members.insert((id, prop.is_static, name), ty);
        if prop.is_static {
            self.record_class_value(id);
        }
    }

    /// The type an object literal gives a field before its class is checked; the error type for a value that needs
    /// checking.
    pub(crate) fn literal_field_type(&mut self, object: &ObjectLit) -> TypeId {
        let mut properties: Vec<Property> = Vec::new();
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { return well_known::ERROR };
            let Prop::KeyValue(kv) = prop.as_ref() else { return well_known::ERROR };
            let Some(name) = prop_name(&kv.key) else { return well_known::ERROR };
            let ty = self.initializer_type(&kv.value);
            properties.retain(|p| p.name != name);
            properties.push(Property::new(&name, ty));
        }
        self.types.object(properties, Vec::new())
    }

    /// The type an arrow gives a field before its class is checked: its parameters when all are annotated, and its
    /// return type when it is written.
    pub(crate) fn arrow_field_type(&mut self, arrow: &rtc_swc::ast::ArrowExpr) -> TypeId {
        let annotated = |pat: &Pat| matches!(pat, Pat::Ident(binding) if binding.type_ann.is_some());
        if arrow.type_params.is_some() || !arrow.params.iter().all(annotated) {
            return well_known::ERROR;
        }
        let params = arrow.params.iter().map(|pat| self.parameter(pat, None)).collect();
        let ret = arrow.return_type.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
        let signature = Signature { params, ret, type_params: Vec::new(), predicate: None };
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] })
    }
}
