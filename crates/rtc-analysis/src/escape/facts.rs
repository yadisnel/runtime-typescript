//! What the escape analysis asks of the whole program before it reads a function: what each function captures, which
//! members are methods, accessors or values stored in objects, and which classes have instances.

use std::collections::BTreeSet;

use rtc_swc::ast::{Prop, PropOrSpread};
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;

use crate::compat::{admits, may_be_library};
use crate::model::{FunctionId, FunctionKind, Model, key_name};
use crate::reach::Reach;
use crate::uses::Uses;

/// The facts.
#[derive(Debug, Default)]
pub struct Facts {
    captures: Vec<BTreeSet<SymbolId>>,
    /// The arrows that use the `this` of the function around them.
    captures_this: Vec<bool>,
    captured: BTreeSet<SymbolId>,
    /// The names object literals and class fields store values under.
    stored: BTreeSet<String>,
    accessors: BTreeSet<String>,
    /// The names of the accessors of object literals, which hold them as functions.
    held_accessors: BTreeSet<String>,
    instantiated: BTreeSet<usize>,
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
            instantiated: reach.instantiated.clone(),
            nocapture,
            ..Facts::default()
        };
        // A function that captures one that captures something captures too, so this grows until it is stable.
        while facts.grow(model) {}
        facts.captured = facts.captures.iter().flatten().copied().collect();
        for uses in model.uses.iter().chain(model.binding_uses.values()) {
            facts.literals(model, uses);
        }
        for class in model.classes.iter().flatten() {
            facts.stored.extend(crate::shapes::field_names(model, class));
            let accessors = class.methods.iter().filter(|m| m.kind != FunctionKind::Method);
            facts.accessors.extend(accessors.map(|m| m.name.clone()));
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

    /// Whether the function value of `id` needs an environment.
    #[must_use]
    pub fn has_environment(&self, id: FunctionId) -> bool {
        !self.captures[id].is_empty() || self.captures_this[id]
    }

    /// Whether an object may hold a value under `name`.
    #[must_use]
    pub fn is_stored(&self, name: &str) -> bool {
        self.stored.contains(name)
    }

    /// Whether `JSON.stringify` may run code of the program: a `toJSON` or a getter of an object literal.
    #[must_use]
    pub fn runs_in_json(&self, model: &Model<'_>) -> bool {
        let name = "toJSON";
        let is_method = !self.methods(model, None, name, FunctionKind::Method).is_empty();
        is_method || self.is_stored(name) || !self.held_accessors.is_empty()
    }

    /// The getters of the classes that have objects.
    #[must_use]
    pub fn getters(&self, model: &Model<'_>) -> Vec<FunctionId> {
        let ancestors = self.instantiated.iter().flat_map(|class| model.ancestry(*class));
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
        let types = &model.program.types;
        let admitted = receiver.map(|ty| admits(types, ty));
        let mut out = BTreeSet::new();
        for class in &self.instantiated {
            let Some(function) = model.method(*class, name, kind, false).and_then(|m| m.function) else { continue };
            let instance = types.declared_properties(model.program.classes[*class].instance);
            if admitted.as_ref().is_none_or(|a| a.object(types, &instance)) {
                out.insert(function);
            }
        }
        out.into_iter().collect()
    }

    /// Every method and accessor of the classes whose instances a value of type `ty` may be; none without a type.
    #[must_use]
    pub fn all_methods(&self, model: &Model<'_>, ty: Option<TypeId>) -> Vec<FunctionId> {
        let types = &model.program.types;
        let Some(admitted) = ty.map(|ty| admits(types, ty)) else { return Vec::new() };
        let of =
            |class: &usize| admitted.object(types, &types.declared_properties(model.program.classes[*class].instance));
        let classes = self.instantiated.iter().filter(|c| of(c)).flat_map(|c| model.ancestry(*c));
        let infos = classes.filter_map(|c| model.classes[c].as_ref());
        infos.flat_map(|info| &info.methods).filter(|m| !m.is_static).filter_map(|m| m.function).collect()
    }
}

/// Which functions are arrows whose own code uses `this`.
fn arrows_with_this(model: &Model<'_>) -> Vec<bool> {
    let uses = model.functions.iter().zip(&model.uses);
    uses.map(|(info, uses)| uses.uses_this && info.kind == FunctionKind::Arrow).collect()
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

/// Whether every value of type `ty` is one of the language core that is not an object of the program: a string, an
/// array, a number.
#[must_use]
pub fn is_core_value(model: &Model<'_>, ty: Option<TypeId>) -> bool {
    let types = &model.program.types;
    ty.is_some_and(|ty| {
        types.members(ty).iter().all(|m| {
            matches!(
                types.get(*m),
                Type::Array { .. }
                    | Type::Tuple { .. }
                    | Type::String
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
        })
    })
}
