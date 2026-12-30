//! What the escape analysis asks of the whole program before it reads a function: what each function captures, which
//! members are methods, accessors or values stored in objects, and which classes have instances.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{Prop, PropOrSpread};
use rtc_types::intern::{Property, Type, TypeId};
use rtc_types::ir::SymbolId;

use crate::compat::{admits, is_function, is_nominal, may_be_library};
use crate::model::{ClassId, FunctionId, FunctionKind, Model, key_name};
use crate::reach::Reach;
use crate::served::{self, Served};
use crate::uses::Uses;

/// The facts.
#[derive(Debug, Default)]
pub struct Facts {
    captures: Vec<BTreeSet<SymbolId>>,
    /// The arrows that use the `this` of the function around them.
    captures_this: Vec<bool>,
    /// The accessors of object literals that use `this`, which is the object.
    captures_object: Vec<bool>,
    captured: BTreeSet<SymbolId>,
    /// The names object literals store values under.
    stored: BTreeSet<String>,
    /// The classes that store values under each name of a field.
    fields: BTreeMap<String, BTreeSet<ClassId>>,
    accessors: BTreeSet<String>,
    /// The names of the accessors of object literals, which hold them as functions.
    held_accessors: BTreeSet<String>,
    /// The classes with instances, each with the properties of those.
    instantiated: BTreeMap<ClassId, Vec<Property>>,
    /// The classes with instances that have a method or an accessor of each name, their own or of an ancestor.
    members: BTreeMap<String, BTreeSet<ClassId>>,
    /// The `fetch` functions that only the server calls.
    pub served: Vec<Served>,
    /// The native functions declared not to keep their arguments.
    pub nocapture: BTreeSet<String>,
}

impl Facts {
    /// The facts of the program of `model`, of which `reach` runs.
    #[must_use]
    pub fn new(model: &Model<'_>, reach: &Reach, nocapture: BTreeSet<String>) -> Self {
        let mut facts = Facts {
            captures: vec![BTreeSet::new(); model.functions.len()],
            captures_this: arrows_with_this(model),
            captures_object: accessors_with_this(model),
            instantiated: reach.instantiated.iter().map(|class| (*class, properties_of(model, *class))).collect(),
            served: served::find(model),
            nocapture,
            ..Facts::default()
        };
        // A function that captures one that captures something captures too, so this grows until it is stable.
        while facts.grow(model) {}
        facts.captured = facts.captures.iter().flatten().copied().collect();
        for uses in model.uses.iter().chain(model.binding_uses.values()) {
            facts.literals(model, uses);
        }
        for (id, class) in model.classes.iter().enumerate().filter_map(|(id, c)| Some((id, c.as_ref()?))) {
            for name in crate::shapes::field_names(model, class) {
                facts.fields.entry(name).or_default().insert(id);
            }
            let accessors = class.methods.iter().filter(|m| m.kind != FunctionKind::Method);
            facts.accessors.extend(accessors.map(|m| m.name.clone()));
        }
        for class in &reach.instantiated {
            let infos = model.ancestry(*class).into_iter().filter_map(|class| model.classes[class].as_ref());
            for method in infos.flat_map(|info| &info.methods).filter(|m| !m.is_static) {
                facts.members.entry(method.name.clone()).or_default().insert(*class);
            }
        }
        facts
    }

    fn grow(&mut self, model: &Model<'_>) -> bool {
        let mut grew = false;
        for id in (0..model.functions.len()).rev() {
            let own: Vec<SymbolId> = model.uses[id].names.iter().map(|(symbol, _)| *symbol).collect();
            for symbol in own {
                let needs = model.function_of(symbol).is_none_or(|f| self.has_environment(f));
                if needs && !model.is_global(symbol) && model.owner(symbol) != Some(id) {
                    grew |= self.captures[id].insert(symbol);
                }
            }
            let Some(parent) = model.functions[id].parent else { continue };
            for symbol in self.captures[id].clone() {
                if model.owner(symbol) != Some(parent) {
                    grew |= self.captures[parent].insert(symbol);
                }
            }
            let through = model.functions[parent].kind == FunctionKind::Arrow;
            if self.captures_this[id] && through && !self.captures_this[parent] {
                self.captures_this[parent] = true;
                grew = true;
            }
        }
        grew
    }

    fn literals(&mut self, model: &Model<'_>, uses: &Uses<'_>) {
        for (file, object) in uses.objects.iter().map(|(file, _, object)| (*file, object)) {
            for prop in &object.props {
                let PropOrSpread::Prop(prop) = prop else { continue };
                let key = match prop.as_ref() {
                    Prop::Shorthand(name) => {
                        self.stored.insert(name.sym.to_string());
                        continue;
                    }
                    Prop::Assign(_) => continue,
                    Prop::KeyValue(kv) => &kv.key,
                    Prop::Method(m) => &m.key,
                    Prop::Getter(g) => {
                        self.held_accessors.extend(key_name(model, file, &g.key));
                        continue;
                    }
                    Prop::Setter(s) => {
                        self.held_accessors.extend(key_name(model, file, &s.key));
                        continue;
                    }
                };
                self.stored.extend(key_name(model, file, key));
            }
        }
    }

    /// Whether some closure uses `symbol`, a variable of a function around it.
    #[must_use]
    pub fn is_captured(&self, symbol: SymbolId) -> bool {
        self.captured.contains(&symbol)
    }

    /// The variables `id` uses of the functions around it.
    #[must_use]
    pub fn captures(&self, id: FunctionId) -> Vec<SymbolId> {
        self.captures[id].iter().copied().collect()
    }

    /// Whether the arrow `id` uses the `this` of the function around it.
    #[must_use]
    pub fn captures_this(&self, id: FunctionId) -> bool {
        self.captures_this[id]
    }

    /// Whether the accessor `id` of an object literal uses the object.
    #[must_use]
    pub fn captures_object(&self, id: FunctionId) -> bool {
        self.captures_object[id]
    }

    /// Whether the function value of `id` needs an environment.
    #[must_use]
    pub fn has_environment(&self, id: FunctionId) -> bool {
        !self.captures[id].is_empty() || self.captures_this[id] || self.captures_object[id]
    }

    /// Whether an object may hold a value under `name`.
    #[must_use]
    pub fn is_stored(&self, name: &str) -> bool {
        self.stored.contains(name) || self.fields.contains_key(name)
    }

    /// Whether an object that a value of type `ty` may be holds a value under `name`: a literal, or an instance of a
    /// class with that field.
    #[must_use]
    pub fn is_stored_in(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        // No literal has the private member of a class.
        let is_instance = ty.is_some_and(|ty| is_nominal(&model.program.types, ty));
        let in_literal = !is_instance && self.stored.contains(name);
        let Some(classes) = self.fields.get(name) else { return in_literal };
        in_literal || self.instances(model, ty).any(|c| model.ancestry(c).iter().any(|c| classes.contains(c)))
    }

    /// Whether the member `name` of a value of type `ty` is a method of classes without instances: nothing calls it.
    #[must_use]
    pub fn has_no_receiver(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        let types = &model.program.types;
        let Some(ty) = ty.filter(|ty| is_nominal(types, *ty)) else { return false };
        let admitted = admits(types, ty);
        let is_of = |class: ClassId| {
            admitted.object(types, &properties_of(model, class))
                && model.method(class, name, FunctionKind::Method, false).is_some()
        };
        self.instances(model, Some(ty)).next().is_none()
            && (0..model.classes.len()).any(|class| model.classes[class].is_some() && is_of(class))
    }

    /// The classes whose instances a value of type `ty` may be.
    fn instances<'a>(&'a self, model: &'a Model<'_>, ty: Option<TypeId>) -> impl Iterator<Item = ClassId> + 'a {
        let types = &model.program.types;
        let admitted = ty.map(|ty| admits(types, ty));
        let is_callable = ty.is_some_and(|ty| is_function(types, ty));
        let instances = self.instantiated.iter().filter(move |_| !is_callable);
        let fitting = instances.filter(move |(_, own)| admitted.as_ref().is_none_or(|a| a.object(types, own)));
        fitting.map(|(class, _)| *class)
    }

    /// The getters of the classes that have objects.
    #[must_use]
    pub fn getters(&self, model: &Model<'_>) -> Vec<FunctionId> {
        let ancestors = self.instantiated.keys().flat_map(|class| model.ancestry(*class));
        let methods = ancestors.filter_map(|class| model.classes[class].as_ref()).flat_map(|info| &info.methods);
        let getters = methods.filter(|method| method.kind == FunctionKind::Getter && !method.is_static);
        getters.filter_map(|method| method.function).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Whether `name` is an accessor of some class or literal.
    #[must_use]
    pub fn is_accessor(&self, name: &str) -> bool {
        self.accessors.contains(name) || self.held_accessors.contains(name)
    }

    /// Whether `name` is an accessor of some object literal, which holds it as a function.
    #[must_use]
    pub fn is_held_accessor(&self, name: &str) -> bool {
        self.held_accessors.contains(name)
    }

    /// Whether `name` is an accessor of an object literal that a value of type `ty` may be.
    #[must_use]
    pub fn is_held_accessor_in(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        self.is_held_accessor(name) && !ty.is_some_and(|ty| is_nominal(&model.program.types, ty))
    }

    /// Whether some object literal has an accessor.
    #[must_use]
    pub fn has_held_accessors(&self) -> bool {
        !self.held_accessors.is_empty()
    }

    /// The methods or accessors of kind `kind` that `name` is on a value of type `receiver`, any without a type.
    #[must_use]
    pub fn methods(
        &self,
        model: &Model<'_>,
        receiver: Option<TypeId>,
        name: &str,
        kind: FunctionKind,
    ) -> Vec<FunctionId> {
        // Few classes have the method, and what a type admits takes longer to know.
        let Some(classes) = self.members.get(name) else { return Vec::new() };
        let types = &model.program.types;
        let admitted = receiver.map(|ty| admits(types, ty));
        let is_admitted =
            |class: &ClassId| admitted.as_ref().is_none_or(|a| a.object(types, &self.instantiated[class]));
        let method = |class| model.method(class, name, kind, false).and_then(|m| m.function);
        let methods = classes.iter().filter(|class| method(**class).is_some() && is_admitted(class));
        methods.filter_map(|class| method(*class)).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Every method and accessor of the classes whose instances a value of type `ty` may be; none without a type.
    #[must_use]
    pub fn all_methods(&self, model: &Model<'_>, ty: Option<TypeId>) -> Vec<FunctionId> {
        if ty.is_none() {
            return Vec::new();
        }
        let classes = self.instances(model, ty).flat_map(|c| model.ancestry(c));
        let infos = classes.filter_map(|c| model.classes[c].as_ref());
        infos.flat_map(|info| &info.methods).filter(|m| !m.is_static).filter_map(|m| m.function).collect()
    }
}

/// The properties of the instances of `class`.
fn properties_of(model: &Model<'_>, class: ClassId) -> Vec<Property> {
    model.program.types.declared_properties(model.program.classes[class].instance)
}

/// Which functions are arrows whose own code uses `this`.
fn arrows_with_this(model: &Model<'_>) -> Vec<bool> {
    let uses = model.functions.iter().zip(&model.uses);
    uses.map(|(info, uses)| uses.uses_this && info.kind == FunctionKind::Arrow).collect()
}

/// Which functions are accessors of object literals that use `this`, themselves or in an arrow.
fn accessors_with_this(model: &Model<'_>) -> Vec<bool> {
    let is_accessor = |kind| matches!(kind, FunctionKind::Getter | FunctionKind::Setter);
    let infos = model.functions.iter().enumerate();
    infos.map(|(id, info)| info.class.is_none() && is_accessor(info.kind) && model.uses_this(id)).collect()
}

/// Whether a value of type `ty` may be a string.
#[must_use]
pub fn may_be_text(model: &Model<'_>, ty: Option<TypeId>) -> bool {
    let types = &model.program.types;
    let is_other = |member: &TypeId| match types.get(*member) {
        // Types are structural: a string has the members of some object types.
        Type::Object { .. } => !may_be_library(types, *member),
        other => matches!(
            other,
            Type::Array { .. }
                | Type::Tuple { .. }
                | Type::Number
                | Type::NumberLiteral(_)
                | Type::Native(_)
                | Type::Boolean
                | Type::BooleanLiteral(_)
                | Type::BigInt
                | Type::BigIntLiteral(_)
                | Type::Undefined
                | Type::Null
        ),
    };
    ty.is_none_or(|ty| !types.members(ty).iter().all(is_other))
}

/// Whether no value of type `ty` holds another one: a text or a number.
#[must_use]
pub fn holds_nothing(model: &Model<'_>, ty: Option<TypeId>) -> bool {
    let types = &model.program.types;
    ty.is_some_and(|ty| types.members(ty).iter().all(|m| is_bare(types.get(*m))))
}

fn is_bare(ty: &Type) -> bool {
    matches!(
        ty,
        Type::String
            | Type::Template { .. }
            | Type::StringLiteral(_)
            | Type::Number
            | Type::Native(_)
            | Type::NumberLiteral(_)
            | Type::Boolean
            | Type::BooleanLiteral(_)
            | Type::BigInt
            | Type::BigIntLiteral(_)
            | Type::Symbol
            | Type::Undefined
            | Type::Null
            | Type::EnumMember { .. }
    )
}

/// Whether every value of type `ty` is one of the language core that is not an object of the program: a string, an
/// array, a number.
#[must_use]
pub fn is_core_value(model: &Model<'_>, ty: Option<TypeId>) -> bool {
    let types = &model.program.types;
    ty.is_some_and(|ty| {
        let is_core = |ty: &Type| is_bare(ty) || matches!(ty, Type::Array { .. } | Type::Tuple { .. });
        types.members(ty).iter().all(|m| is_core(types.get(*m)))
    })
}
