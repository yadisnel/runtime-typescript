//! What the escape analysis asks of the whole program before it reads a function: what each function captures, which
//! members are methods, accessors or values stored in objects, and which classes have instances.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{Expr, Prop, PropName, PropOrSpread};
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::SymbolId;

use crate::Options;
use crate::compat::{
    admits, gives_promise, has_no_literal, is_function, may_be_library, share_only_objects, share_some_kind,
};
use crate::escape::{held, unset};
use crate::model::{ClassId, ClassInfo, FunctionId, FunctionKind, Model, key_name, member_name};
use crate::reach::{Reach, exported};
use crate::served::{self, Served};
use crate::shapes::{is_error, rest_type, static_field_names};
use crate::unread;
use crate::uses::{MemberUseKind, Uses};

/// The function of `Object` that copies the properties of objects to another.
const ASSIGN: &str = "assign";

/// The function that gives the text of any value.
const STRING: (&str, &str) = ("rt:lang/globals.ts", "String");

/// The facts.
#[derive(Debug, Default)]
pub struct Facts {
    captures: Vec<BTreeSet<SymbolId>>,
    /// The arrows that use the `this` of the function around them.
    captures_this: Vec<bool>,
    /// The accessors of object literals that use `this`, which is the object.
    captures_object: Vec<bool>,
    captured: BTreeSet<SymbolId>,
    /// The names object literals store values under, with those of the fields that they copy from an instance.
    stored: BTreeSet<String>,
    /// The classes that store values under each name of a field.
    fields: BTreeMap<String, BTreeSet<ClassId>>,
    /// The names of the static fields.
    static_fields: BTreeSet<String>,
    accessors: BTreeSet<String>,
    /// The static accessors that may run, by their names.
    static_accessors: BTreeMap<String, BTreeSet<FunctionId>>,
    /// The names of the accessors of object literals, which hold them as functions.
    held_accessors: BTreeSet<String>,
    /// The names that a program gives to an object that is not of a class of its own: those that literals write, each
    /// of the ones that a computed key may have, and those of the properties assigned later.
    written: BTreeSet<String>,
    /// Whether a property is written by a key whose names are not known.
    writes_any: bool,
    /// The names of the fields for a function that no code gives.
    unset: BTreeSet<String>,
    /// The classes with instances.
    instantiated: BTreeSet<ClassId>,
    /// The classes with instances that have a method or an accessor of each name, their own or of an ancestor.
    members: BTreeMap<String, BTreeSet<ClassId>>,
    /// The methods whose type says that they give a promise.
    promising: BTreeSet<FunctionId>,
    /// The functions that each module binding may hold, when all of them are known.
    pub held: BTreeMap<SymbolId, Vec<FunctionId>>,
    /// The bindings of the modules that nothing reads.
    pub unread: BTreeSet<SymbolId>,
    /// The `fetch` functions that only the server calls.
    pub served: Vec<Served>,
    /// The function `String`.
    text: Option<FunctionId>,
    /// The native functions declared not to keep their arguments.
    pub nocapture: BTreeSet<String>,
}

impl Facts {
    /// Whether `function` is `String`.
    pub fn gives_text(&self, function: FunctionId) -> bool {
        self.text == Some(function)
    }

    /// The facts of the program of `model`, of which `reach` runs.
    #[must_use]
    pub fn new(model: &Model<'_>, reach: &Reach, options: &Options) -> Self {
        let mut facts = Facts {
            captures: vec![BTreeSet::new(); model.functions.len()],
            captures_this: arrows_with_this(model),
            captures_object: accessors_with_this(model),
            instantiated: reach.instantiated.clone(),
            promising: promising(model),
            served: served::find(model),
            unread: unread::find(model, reach, options.debugger),
            text: exported(model, STRING).and_then(|symbol| model.function_of(symbol)),
            nocapture: options.nocapture.clone(),
            ..Facts::default()
        };
        // A function that captures one that captures something captures too, so this grows until it is stable.
        while facts.grow(model) {}
        // A function with an environment would need the value that has it.
        let held = held::find(model, reach).into_iter();
        facts.held = held.filter(|(_, ids)| !ids.iter().any(|id| facts.has_environment(*id))).collect();
        facts.captured = facts.captures.iter().flatten().copied().collect();
        for uses in model.uses.iter().chain(model.binding_uses.values()) {
            facts.literals(model, uses);
            facts.names_written(model, uses);
        }
        for (id, class) in model.classes.iter().enumerate().filter_map(|(id, c)| Some((id, c.as_ref()?))) {
            for name in crate::shapes::field_names(model, class) {
                facts.fields.entry(name).or_default().insert(id);
            }
            let accessors = class.methods.iter().filter(|m| m.kind != FunctionKind::Method);
            facts.accessors.extend(accessors.clone().map(|m| m.name.clone()));
            for accessor in accessors.filter(|m| m.is_static) {
                let runs = accessor.function.filter(|id| reach.functions.contains(id));
                facts.static_accessors.entry(accessor.name.clone()).or_default().extend(runs);
            }
            facts.static_fields.extend(static_field_names(model, class));
        }
        if !facts.writes_any {
            let is_given = |name: &String| facts.written.contains(name) || facts.static_fields.contains(name);
            facts.unset = unset::find(model).into_iter().filter(|name| !is_given(name)).collect();
        }
        for uses in model.uses.iter().chain(model.binding_uses.values()) {
            facts.fields_copied(model, uses);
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

    /// Adds the names that `uses` writes in objects.
    fn names_written(&mut self, model: &Model<'_>, uses: &Uses<'_>) {
        self.writes_any |= uses.writes_any;
        let assigned = uses.members.iter().filter(|member| member.kind == MemberUseKind::Written);
        self.written.extend(assigned.map(|member| member.name.clone()));
        for (file, object) in uses.objects.iter().map(|(file, _, object)| (*file, object)) {
            for prop in &object.props {
                let PropOrSpread::Prop(prop) = prop else { continue };
                let key = match prop.as_ref() {
                    Prop::Shorthand(name) => {
                        self.written.insert(name.sym.to_string());
                        continue;
                    }
                    Prop::Assign(_) => continue,
                    Prop::KeyValue(kv) => &kv.key,
                    Prop::Method(m) => &m.key,
                    Prop::Getter(g) => &g.key,
                    Prop::Setter(s) => &s.key,
                };
                let names = match key {
                    PropName::Computed(computed) => model.key_names(file, &computed.expr),
                    _ => key_name(model, file, key).into_iter().collect(),
                };
                self.writes_any |= names.is_empty();
                self.written.extend(names);
            }
        }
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

    /// Adds the fields of the instances that `uses` copies to an object without a class: with `...`, with
    /// `Object.assign` or as the rest of a pattern. What is copied may be of any class that its type admits.
    fn fields_copied(&mut self, model: &Model<'_>, uses: &Uses<'_>) {
        let type_of = |file: usize, expr: &Expr| model.program.type_of(file, expr);
        let spreads = uses.objects.iter().flat_map(|(file, _, object)| {
            object.props.iter().filter_map(|prop| match prop {
                PropOrSpread::Spread(spread) => Some(type_of(*file, &spread.expr)),
                PropOrSpread::Prop(_) => None,
            })
        });
        let assigns = uses.calls.iter().filter(|call| {
            let Some(Expr::Member(member)) = call.callee() else { return false };
            member_name(&member.prop).is_some_and(|name| name == ASSIGN)
        });
        let assigned = assigns.flat_map(|call| call.arguments().into_iter().map(|expr| type_of(call.node.file, expr)));
        let rests = uses.rests.iter().map(|(file, rest)| rest_type(model, *file, rest));
        let copied: BTreeSet<Option<TypeId>> = spreads.chain(assigned).chain(rests).collect();
        for ty in copied {
            let classes: BTreeSet<ClassId> =
                self.instances(model, ty).flat_map(|class| model.ancestry(class)).collect();
            let fields = self.fields.iter().filter(|(_, owners)| !owners.is_disjoint(&classes));
            let names: Vec<String> = fields.map(|(name, _)| name.clone()).collect();
            self.stored.extend(names);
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
        self.stored.contains(name) || self.fields.contains_key(name) || self.static_fields.contains(name)
    }

    /// Whether `name` is that of a field for a function that no code gives: who reads it gets nothing.
    #[must_use]
    pub fn is_unset(&self, name: &str) -> bool {
        self.unset.contains(name)
    }

    /// The static accessors of kind `kind` with the name `name`.
    pub fn static_accessors<'a>(
        &'a self,
        model: &'a Model<'_>,
        name: &str,
        kind: FunctionKind,
    ) -> impl Iterator<Item = FunctionId> + 'a {
        let named = self.static_accessors.get(name).into_iter().flatten().copied();
        named.filter(move |id| model.functions[*id].kind == kind)
    }

    /// Whether an object that a value of type `ty` may be holds a value under `name`: a literal, or an instance of a
    /// class with that field.
    #[must_use]
    pub fn is_stored_in(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        let is_instance = ty.is_some_and(|ty| self.is_instance(&model.program.types, ty));
        let in_literal = !is_instance && self.stored.contains(name);
        let Some(classes) = self.fields.get(name) else { return in_literal };
        in_literal || self.instances(model, ty).any(|c| model.ancestry(c).iter().any(|c| classes.contains(c)))
    }

    /// Whether every object of type `ty` is an instance of a class. In doubt it is not, and what its methods are given
    /// is kept for as long as the program may read it.
    fn is_instance(&self, types: &Interner, ty: TypeId) -> bool {
        has_no_literal(types, ty, |name| {
            self.writes_any || self.written.contains(name) || self.fields.contains_key(name)
        })
    }

    /// Whether no value is of the types `one` and `other` at once: no kind of value is of both, or only objects are,
    /// one of the types has only instances, and no class with objects is of both. `types` has the types of the program,
    /// and may have more.
    #[must_use]
    pub fn are_apart(&self, (model, types): (&Model<'_>, &Interner), one: TypeId, other: TypeId) -> bool {
        if !share_only_objects(types, one, other) {
            return !share_some_kind(types, one, other);
        }
        if !self.is_instance(types, one) && !self.is_instance(types, other) {
            return false;
        }
        let [one, other] = [one, other].map(|ty| admits(types, ty));
        let mut objects = self.instantiated.iter().map(|class| model.properties_of(*class));
        !objects.any(|own| one.object(types, own) && other.object(types, own))
    }

    /// Whether the values of type `ty` are objects and all the classes with objects of that type are of errors. A literal
    /// may have the type too. `types` is as in [`Self::are_apart`].
    #[must_use]
    pub fn admits_only_errors(&self, (model, types): (&Model<'_>, &Interner), ty: TypeId) -> bool {
        if !share_only_objects(types, ty, ty) {
            return false;
        }
        let admitted = admits(types, ty);
        let is_admitted = |class: &&ClassId| admitted.object(types, model.properties_of(**class));
        let mut classes = self.instantiated.iter().filter(is_admitted).peekable();
        let is_of_errors = |class: &ClassId| model.ancestry(*class).last().is_some_and(|root| is_error(model, *root));
        classes.peek().is_some() && classes.all(is_of_errors)
    }

    /// Whether the member `name` of a value of type `ty` is a method of classes without instances: nothing calls it.
    #[must_use]
    pub fn has_no_receiver(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        let types = &model.program.types;
        let Some(ty) = ty.filter(|ty| self.is_instance(types, *ty)) else { return false };
        let admitted = admits(types, ty);
        let is_of = |class: ClassId| {
            admitted.object(types, model.properties_of(class))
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
        let fits =
            move |class: &ClassId| admitted.as_ref().is_none_or(|a| a.object(types, model.properties_of(*class)));
        instances.copied().filter(fits)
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

    /// Whether the member `name` of a value of type `ty` may be an accessor. One that no literal is has those of its
    /// classes, or a static one: a class goes wherever an object with its static members does.
    #[must_use]
    pub fn is_accessor_in(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        let is_instance = ty.is_some_and(|ty| self.is_instance(&model.program.types, ty));
        let has_getter = || {
            !self.methods(model, ty, name, FunctionKind::Getter).is_empty()
                || self.static_accessors(model, name, FunctionKind::Getter).next().is_some()
        };
        self.is_accessor(name) && (!is_instance || has_getter())
    }

    /// Whether `name` is an accessor of some object literal, which holds it as a function.
    #[must_use]
    pub fn is_held_accessor(&self, name: &str) -> bool {
        self.held_accessors.contains(name)
    }

    /// Whether `name` is an accessor of an object literal that a value of type `ty` may be.
    #[must_use]
    pub fn is_held_accessor_in(&self, model: &Model<'_>, ty: Option<TypeId>, name: &str) -> bool {
        self.is_held_accessor(name) && !ty.is_some_and(|ty| self.is_instance(&model.program.types, ty))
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
            |class: &ClassId| admitted.as_ref().is_none_or(|a| a.object(types, model.properties_of(*class)));
        let method = |class| model.method(class, name, kind, false).and_then(|m| m.function);
        let methods = classes.iter().filter(|class| method(**class).is_some() && is_admitted(class));
        methods.filter_map(|class| method(*class)).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Whether the method `id` gives nothing but a promise.
    #[must_use]
    pub fn gives_promise(&self, id: FunctionId) -> bool {
        self.promising.contains(&id)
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

/// The methods whose type says that they give a promise. The class that declares one says it: in a subclass, a type
/// parameter may be a promise that is none in another.
fn promising(model: &Model<'_>) -> BTreeSet<FunctionId> {
    let classes = model.classes.iter().enumerate().filter_map(|(id, class)| Some((id, class.as_ref()?)));
    let of_class = |(id, class): (ClassId, &ClassInfo<'_>)| {
        let properties = model.properties_of(id);
        let gives = |name: &str| {
            let mut own = properties.iter().filter(|property| property.name == name);
            own.next().is_some_and(|property| gives_promise(&model.program.types, property.ty))
        };
        let methods = class.methods.iter().filter(|m| m.kind == FunctionKind::Method && !m.is_static);
        methods.filter(|method| gives(&method.name)).filter_map(|method| method.function).collect::<Vec<_>>()
    };
    classes.flat_map(of_class).collect()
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
