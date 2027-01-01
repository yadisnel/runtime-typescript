//! Classes: each class declaration has an entry in the checker's table, with its instance
//! type (structural, named after the class, nominal through its private and protected members), its statics, its
//! construct signature, whether it is abstract, its abstract members and its base class. Hoisting builds the entry;
//! `class_check.rs` checks the body and the uses.

use rtc_swc::ast::{
    Accessibility, AutoAccessor, Class, ClassMember, ClassProp, Expr, Key, Lit, MethodKind, ParamOrTsParamProp, Pat,
    PrivateProp, PropName, TsParamPropParam,
};
use rtc_swc::common::{Span, Spanned, SyntaxContext};

use crate::binder::Checker;
use crate::intern::{Access, Parameter, Place, Property, Signature, Type, TypeId, well_known};
use crate::ir::{ClassIr, OwnMembers};
use crate::private_names::with_own;
use crate::type_order::Declared;

/// A class of the program.
#[derive(Clone, Debug)]
pub(crate) struct ClassInfo {
    /// Its name; an anonymous class expression is named `(Anonymous class)`, as the official compiler names it.
    pub name: String,
    /// The type of its instances.
    pub instance: TypeId,
    /// The type of the class value: [`Type::Class`] with this class's index.
    pub value: TypeId,
    /// Its static members.
    pub statics: Vec<Property>,
    /// The signature `new` calls, returning the instance type.
    pub construct: Signature,
    /// Whether it is declared `abstract`.
    pub is_abstract: bool,
    /// The names of its abstract members, its own and those it inherits without implementing them.
    pub abstract_members: Vec<String>,
    /// Its base class.
    pub base: Option<u32>,
    /// What the `extends` clause gives each type parameter of the base class.
    pub base_arguments: Vec<(u32, TypeId)>,
    /// Whether it has an `extends` clause, whether or not its base is a class of the program.
    pub derived: bool,
    /// Whether its `extends` clause is `null`: its constructor may not call `super()` (TS17005).
    pub extends_null: bool,
    /// Its private accessors with a setter and no getter: reading one is TS2806.
    pub write_only: Vec<String>,
    /// The accessibility of its constructor's implementation, when it is private or protected.
    pub constructor_access: Option<Accessibility>,
    /// The names of the instance methods and accessors it declares or inherits: they live on the prototype, so a
    /// spread of an instance does not copy them.
    pub prototype_members: Vec<String>,
    /// The names of the fields it declares itself, in its body or in the parameters of its constructor.
    pub own_fields: Vec<String>,
    /// What it declares itself.
    pub own: OwnMembers,
    /// The index of its module's file.
    pub file: usize,
    /// The span of its name at the declaration, or of the class when it has none.
    pub decl: Span,
    /// The name of the library's global it is, for one that a class of the program extends.
    pub library: Option<String>,
    /// The signatures `new` calls when there are several: those of a global of the library, and those a class without
    /// a constructor inherits from one.
    pub overloads: Vec<Signature>,
    /// The ones `super()` calls, when its base has several.
    pub base_overloads: Vec<Signature>,
}

/// The name of a member as it is written; `None` for one without a name or with a private one.
fn member_name(member: &ClassMember) -> Option<&PropName> {
    match member {
        ClassMember::Method(method) => Some(&method.key),
        ClassMember::ClassProp(prop) => Some(&prop.key),
        _ => None,
    }
}

/// The construct signatures that a class writes without a body, with the parameters `lists`; `construct` is the one that
/// has it.
fn written_overloads(lists: Vec<Vec<Parameter>>, construct: &Signature) -> Vec<Signature> {
    lists.into_iter().map(|params| Signature::new(params, construct.ret)).collect()
}

/// The signatures `inherited` of a base's constructor, for a class whose own constructor would be `construct`.
fn constructing(inherited: &[Signature], construct: &Signature) -> Vec<Signature> {
    let made = |signature: &Signature| Signature {
        type_params: construct.type_params.clone(),
        ret: construct.ret,
        ..signature.clone()
    };
    inherited.iter().map(made).collect()
}

impl ClassInfo {
    /// The signatures `new` calls.
    pub(crate) fn constructs(&self) -> Vec<Signature> {
        if self.overloads.is_empty() { vec![self.construct.clone()] } else { self.overloads.clone() }
    }

    /// The class as the typed IR has it.
    pub(crate) fn described(&self) -> ClassIr {
        ClassIr {
            name: self.name.clone(),
            instance: self.instance,
            value: self.value,
            base: self.base.map(|base| base as usize),
            base_arguments: self.base_arguments.iter().map(|(_, ty)| *ty).collect(),
            own: self.own.clone(),
            construct: self.construct.clone(),
            overloads: self.overloads.clone(),
            statics: self.statics.clone(),
            file: self.file,
            decl: self.decl,
            library: self.library.clone(),
        }
    }
}

/// The modifiers of a method, a getter or a setter.
#[derive(Clone, Copy)]
struct MethodShape {
    kind: MethodKind,
    access: Access,
    is_static: bool,
    is_abstract: bool,
    is_optional: bool,
    /// The literal type of its key when that is not the text of its name.
    key: Option<TypeId>,
}

/// What a class takes from its base.
#[derive(Default)]
struct Inherited {
    instance: Vec<Property>,
    statics: Vec<Property>,
    abstracts: Vec<String>,
    construct: Option<Vec<Parameter>>,
    base_arguments: Vec<(u32, TypeId)>,
    overloads: Vec<Signature>,
}

/// The members a class declares, before its base's are added.
#[derive(Default)]
pub(crate) struct Members {
    instance: Vec<Property>,
    statics: Vec<Property>,
    pub(crate) construct: Option<Vec<Parameter>>,
    /// The parameters of the constructors without a body, before the one that has it.
    pub(crate) overloads: Vec<Vec<Parameter>>,
    abstracts: Vec<String>,
    implemented: Vec<String>,
}

impl Members {
    fn names(&self) -> OwnMembers {
        let names = |members: &[Property]| members.iter().map(|member| member.name.clone()).collect();
        OwnMembers {
            instance: names(&self.instance),
            statics: names(&self.statics),
            constructor: self.construct.is_some(),
        }
    }
}

impl Checker {
    /// The index of the class declared at `span` (its name, or the class itself when it has none), added to the
    /// table on first use.
    pub(crate) fn class_id(&mut self, span: Span, name: &str) -> u32 {
        if let Some(id) = self.class_ids.get(&(self.file, span)) {
            return *id;
        }
        let id = self.new_class(name, self.file, span);
        self.class_ids.insert((self.file, span), id);
        id
    }

    /// The index of a new class called `name`, declared at `span` of `file`, whose entry is yet to be built.
    pub(crate) fn new_class(&mut self, name: &str, file: usize, span: Span) -> u32 {
        let id = u32::try_from(self.classes.len()).expect("fewer classes than u32::MAX");
        self.place_declared(Declared::Class(id), name, (file, span.lo));
        let value = self.types.intern(Type::Class(id));
        self.types.set_name(value, &format!("typeof {name}"));
        self.classes.push(ClassInfo {
            name: name.to_owned(),
            instance: well_known::ERROR,
            value,
            statics: Vec::new(),
            construct: Signature::new(Vec::new(), well_known::ERROR),
            is_abstract: false,
            abstract_members: Vec::new(),
            base: None,
            derived: false,
            extends_null: false,
            base_arguments: Vec::new(),
            write_only: Vec::new(),
            constructor_access: None,
            prototype_members: Vec::new(),
            own_fields: Vec::new(),
            own: OwnMembers::default(),
            file,
            decl: span,
            library: None,
            overloads: Vec::new(),
            base_overloads: Vec::new(),
        });
        id
    }

    /// What `class` inherits from class `base`: `extends Base<A>` inherits the base instantiated by its type arguments.
    fn inherited(&mut self, class: &Class, base: u32) -> Inherited {
        let info = self.classes[base as usize].clone();
        let constructs = if info.library.is_some() { self.library_constructs(class, base) } else { Vec::new() };
        let map = self.base_argument_map(class, base);
        self.record_heritage_arguments(class, &map);
        let base_instance = self.inherit_this(info.instance, &map);
        // The clause gives the class's parameters their types, so none is the signature's own any more.
        let construct = Signature { type_params: Vec::new(), ..info.construct };
        let overloads = if info.library.is_some() {
            constructs
        } else {
            let plain = info.overloads.into_iter().map(|signature| Signature { type_params: Vec::new(), ..signature });
            plain.map(|signature| self.types.substitute_signature(&signature, &map)).collect()
        };
        Inherited {
            instance: self.types.declared_properties(base_instance),
            statics: info.statics,
            abstracts: info.abstract_members,
            construct: Some(self.types.substitute_signature(&construct, &map).params),
            base_arguments: map,
            overloads,
        }
    }

    /// What the `extends` clause of `class` gives the type parameters of its base class `base`.
    pub(crate) fn base_argument_map(&mut self, class: &Class, base: u32) -> Vec<(u32, TypeId)> {
        if self.classes[base as usize].library.is_some() {
            let constructs = self.library_constructs(class, base);
            return self.library_arguments(&constructs);
        }
        let args: Vec<TypeId> =
            class.super_type_params.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
        let params = self.classes[base as usize].construct.type_params.clone();
        self.argument_map(&args, &params)
    }

    /// What `args` give the type parameters `params`: one they leave out takes its default, and the error type when it
    /// has none (TS2314).
    pub(crate) fn argument_map(&mut self, args: &[TypeId], params: &[u32]) -> Vec<(u32, TypeId)> {
        let mut map: Vec<(u32, TypeId)> = Vec::new();
        for (i, param) in params.iter().enumerate() {
            let default = self.types.type_default(*param);
            let ty = args.get(i).copied().or_else(|| default.map(|ty| self.types.substitute(ty, &map)));
            map.push((*param, ty.unwrap_or(well_known::ERROR)));
        }
        map
    }

    /// Whether the `extends` clause of `class` gives as many type arguments as its base takes.
    pub(crate) fn fits_base(&self, class: &Class, base: u32) -> bool {
        if self.classes[base as usize].library.is_some() {
            return true;
        }
        let given = class.super_type_params.as_ref().map_or(0, |given| given.params.len());
        let params = &self.classes[base as usize].construct.type_params;
        given <= params.len() && params[given..].iter().all(|param| self.types.type_default(*param).is_some())
    }

    /// Builds the entry of class `id` from its declaration and gives its instance type.
    pub(crate) fn build_class(&mut self, id: u32, class: &Class) -> TypeId {
        let generic = self.class_generic(id, class);
        let this = self.this_type(generic);
        let instance = self.with_this_type(Some(this), |c| c.build_members(id, class, generic));
        self.set_generic_body(generic, instance);
        instance
    }

    /// The generic of class `id`: its instance type by its type parameters.
    pub(crate) fn class_generic(&mut self, id: u32, class: &Class) -> u32 {
        let params = self.type_param_list(class.type_params.as_deref());
        let info = &self.classes[id as usize];
        let (decl, name) = (info.decl, info.name.clone());
        self.generic_id(decl, &name, params)
    }

    fn build_members(&mut self, id: u32, class: &Class, generic: u32) -> TypeId {
        let base = self.class_base(class);
        let mut members = Members::default();
        for member in &class.body {
            self.class_member(id, member, &mut members);
        }
        let mut inherited = base.map(|base| self.inherited(class, base)).unwrap_or_default();
        let base_overloads = std::mem::take(&mut inherited.overloads);
        let inherits_constructor = members.construct.is_none();
        let own = members.names();
        let construct = members.construct.take().or(inherited.construct.take());
        let library = class.super_class.as_deref().filter(|_| base.is_none());
        let construct = construct.or_else(|| library.map(|_| self.any_arguments()));
        if base.is_some_and(|base| self.is_library_class(base)) {
            inherited.instance.retain(|p| !crate::intern::is_signature_key(&p.name));
        }
        let Inherited { instance, statics, mut abstracts, base_arguments, .. } = inherited;
        abstracts.retain(|name| !members.implemented.contains(name));
        abstracts.extend(members.abstracts);
        let instance = self.with_declared((id, &mut abstracts), with_own(instance, members.instance));
        let mut statics = with_own(statics, members.statics);
        statics.sort_by(|a, b| a.name.cmp(&b.name));
        let open = self.types.object(instance, Vec::new());
        let instance_type = self.close_this(generic, open);
        let name = self.classes[id as usize].name.clone();
        self.types.set_name(instance_type, &name);
        let type_params = self.type_param_list(class.type_params.as_deref());
        let params = construct.unwrap_or_default();
        let construct = Signature { type_params, ..Signature::new(params, instance_type) };
        let overloads = if inherits_constructor {
            base_overloads.clone()
        } else {
            written_overloads(members.overloads, &construct)
        };
        let overloads = constructing(&overloads, &construct);
        let info = &mut self.classes[id as usize];
        info.instance = instance_type;
        info.statics = statics;
        info.construct = construct;
        info.is_abstract = class.is_abstract;
        info.abstract_members = abstracts;
        info.base = base;
        self.types.set_class_base(id, base);
        let info = &mut self.classes[id as usize];
        info.base_arguments = base_arguments;
        info.overloads = overloads;
        info.base_overloads = base_overloads;
        info.own = own;
        record_heritage(info, class);
        self.record_members(id, class, base);
        instance_type
    }

    /// The members `instance` of the class `id` with those that an interface of its name adds, and its own mark.
    /// None of the members added is one of `abstracts` after that.
    fn with_declared(
        &mut self,
        (id, abstracts): (u32, &mut Vec<String>),
        mut instance: Vec<Property>,
    ) -> Vec<Property> {
        for added in self.class_interface_members(id) {
            abstracts.retain(|name| *name != added.name);
            if instance.iter().all(|p| p.name != added.name) {
                instance.push(added);
            }
        }
        // Two classes with the same members (`TypeError`, `RangeError`) stay apart for `instanceof`.
        instance.retain(|p| p.name != crate::inferred_members::CLASS);
        instance.push(self.class_tag(id));
        instance
    }

    /// The class `class` extends; none for a global of the library none of whose constructors takes the type arguments
    /// of the `extends` clause (TS2508).
    fn class_base(&mut self, class: &Class) -> Option<u32> {
        let base = self.base_class(class.super_class.as_deref()?)?;
        let constructs =
            self.classes[base as usize].library.is_none() || !self.library_constructs(class, base).is_empty();
        constructs.then_some(base)
    }

    /// What of the members of class `id` its type does not say: which are on the prototype and which are fields.
    fn record_members(&mut self, id: u32, class: &Class, base: Option<u32>) {
        if base.is_some_and(|base| !self.fits_base(class, base)) {
            self.declared.unfit_bases.insert(id);
        }
        let is_open = class.body.iter().filter_map(member_name).any(|key| self.names_unknown_member(key));
        if is_open || base.is_some_and(|base| self.declared.open_classes.contains(&base)) {
            self.declared.open_classes.insert(id);
        } else {
            // The constant that names a member may not have been read the first time.
            self.declared.open_classes.remove(&id);
        }
        let mut prototype = self.prototype_members(class, base);
        prototype.extend(self.class_interface_methods(id));
        self.classes[id as usize].prototype_members = prototype;
        self.classes[id as usize].own_fields = class.body.iter().flat_map(|member| self.fields_of(member)).collect();
        self.record_class_shape(id);
    }

    /// The parameters of the constructor of a class of the library that no declaration describes: any arguments.
    fn any_arguments(&mut self) -> Vec<Parameter> {
        let ty = self.types.intern(Type::Array { element: well_known::ERROR, readonly: false });
        vec![Parameter { name: "args".to_owned(), ty, optional: false, rest: true }]
    }

    /// Gives relations the static side of class `id`: its statics, its `prototype` and its construct signature.
    pub(crate) fn record_class_shape(&mut self, id: u32) {
        let info = self.classes[id as usize].clone();
        let construct = Type::Object { properties: Vec::new(), calls: info.constructs() };
        let construct = self.types.intern(construct);
        let key = if info.is_abstract { crate::intern::ABSTRACT_CONSTRUCT_KEY } else { crate::intern::CONSTRUCT_KEY };
        let mut properties = info.statics;
        for own in &mut properties {
            let inferred = self.declared.inferred_members.get(&(id, true, own.name.clone())).copied();
            own.ty = inferred.unwrap_or(own.ty);
        }
        properties.push(Property { access: access(info.constructor_access, id), ..Property::new(key, construct) });
        properties.push(Property::new("prototype", info.instance));
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        let shape = self.types.intern(Type::Object { properties, calls: Vec::new() });
        let value = self.classes[id as usize].value;
        if let Some(name) = self.types.name(value).map(str::to_owned) {
            self.types.set_name(shape, &name);
        }
        if self.types.class_shape(id) != Some(shape) {
            self.types.set_class_shape(id, shape);
            self.relations.forget();
        }
    }

    /// The name of a class member's key: a written one, a well-known symbol, a `const` that holds a string or a
    /// number, or a `const` that holds a `unique symbol` (named as its key is written, `[k]`). A key of any other
    /// computed value has no fixed name.
    pub(crate) fn class_key_name(&self, key: &PropName) -> Option<String> {
        if let Some(name) = prop_name(key) {
            return Some(name);
        }
        let PropName::Computed(computed) = key else { return None };
        self.constant_key_name(&computed.expr)
    }

    /// Whether `key` names a member that is not known: one that computes its name (`["a" + b]`, `[a.#b]`) gives the class
    /// no member at all.
    fn names_unknown_member(&self, key: &PropName) -> bool {
        let names_none = |key: &Expr| {
            !matches!(key, Expr::Lit(_) | Expr::Unary(_) | Expr::Tpl(_)) && !crate::class_check::is_entity_name(key)
        };
        self.class_key_name(key).is_none() && !matches!(key, PropName::Computed(computed) if names_none(&computed.expr))
    }

    /// The name of the member a symbol keys: a well-known one or a constant that holds a symbol of its own.
    pub(crate) fn symbol_key_name(&self, key: &Expr) -> Option<String> {
        well_known_key(key).or_else(|| self.constant_key_name(key))
    }

    /// The name a constant that holds a string, a number or a symbol of its own gives as a key.
    pub(crate) fn constant_key_name(&self, key: &Expr) -> Option<String> {
        let ident = match key {
            Expr::Ident(ident) => ident,
            Expr::Member(member) => return self.constant_part_name(member),
            _ => return None,
        };
        if let Some(name) = self.declared.pending_keys.get(&*ident.sym) {
            return Some(name.clone());
        }
        let symbol = self.lookup(&ident.sym)?;
        // An imported name reads the `const` its module declares.
        let symbol = self.symbols[symbol].alias.unwrap_or(symbol);
        if let Some(name) = self.ir.unique_key(symbol) {
            return Some(name.to_owned());
        }
        // One with an annotation has its type, which says what key it is.
        if !self.declared.widening_consts.contains(&symbol) {
            return None;
        }
        match self.declared.const_values.get(&symbol)? {
            Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
            Expr::Lit(Lit::Num(n)) => Some(crate::number_text(n.value)),
            _ => None,
        }
    }

    /// The instance methods and accessors of `class`, its own and those of its base.
    fn prototype_members(&self, class: &Class, base: Option<u32>) -> Vec<String> {
        let own = class.body.iter().filter_map(|member| match member {
            ClassMember::Method(method) if !method.is_static => self.class_key_name(&method.key),
            // An `accessor` is a getter and a setter of the prototype.
            ClassMember::PrivateMethod(method) if !method.is_static => Some(format!("#{}", method.key.name)),
            // An `accessor` field is a getter and a setter.
            ClassMember::AutoAccessor(accessor) if !accessor.is_static => match &accessor.key {
                Key::Public(key) => self.class_key_name(key),
                Key::Private(key) => Some(format!("#{}", key.name)),
            },
            _ => None,
        });
        let inherited = base.map(|b| self.classes[b as usize].prototype_members.clone()).unwrap_or_default();
        own.chain(inherited).collect()
    }

    /// The names of the instance fields a member of a class declares.
    fn fields_of(&self, member: &ClassMember) -> Vec<String> {
        match member {
            ClassMember::ClassProp(prop) if !prop.is_static => self.class_key_name(&prop.key).into_iter().collect(),
            ClassMember::PrivateProp(prop) if !prop.is_static => vec![format!("#{}", prop.key.name)],
            ClassMember::Constructor(constructor) => {
                constructor.params.iter().filter_map(parameter_property).map(|name| name.sym.to_string()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The class a `extends` clause names.
    pub(crate) fn base_class(&mut self, expr: &Expr) -> Option<u32> {
        match expr {
            Expr::Paren(paren) => self.base_class(&paren.expr),
            Expr::Class(class) => Some(self.class_expr_id(class)),
            // Classes of one shape share their instance type: the one of this name is the base.
            Expr::Ident(ident) => {
                let Some(instance) = self.lookup_type_name(&ident.sym) else {
                    return self.library_class(&ident.sym).or_else(|| self.library_base(&ident.sym));
                };
                let named = self.classes.iter().position(|c| c.instance == instance && *c.name == *ident.sym);
                // Under another name (an import's alias) it is the class of that shape, when only one has it.
                let shaped: Vec<usize> =
                    self.classes.iter().enumerate().filter(|(_, c)| c.instance == instance).map(|(i, _)| i).collect();
                let only = if let [only] = shaped.as_slice() { Some(*only) } else { None };
                let found = named.or(only).and_then(|i| u32::try_from(i).ok());
                // The type an import has is of before the class got those of its fields.
                found.or_else(|| self.class_of_value(&ident.sym))
            }
            // A call of a function that returns a class (`extends mixin()`): the class its return type names.
            Expr::Call(call) => {
                let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return None };
                let function = self.value_path_type(callee)?;
                let Type::Object { calls, .. } = self.types.get(function) else { return None };
                match self.types.get(calls.first()?.ret) {
                    Type::Class(id) => Some(*id),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The class that is the value of `name`.
    fn class_of_value(&self, name: &str) -> Option<u32> {
        match self.types.get(self.symbols[self.lookup(name)?].ty) {
            Type::Class(id) => Some(*id),
            _ => None,
        }
    }

    /// The type of a name or a chain of property reads from one (`shapes.factory.make`), as declared, without
    /// checking it: what hoisting can tell of a base class's expression.
    fn value_path_type(&self, expr: &Expr) -> Option<TypeId> {
        match expr {
            Expr::Ident(name) => Some(self.symbols[self.lookup(&name.sym)?].ty),
            Expr::Member(member) => {
                let rtc_swc::ast::MemberProp::Ident(name) = &member.prop else { return None };
                let object = self.value_path_type(&member.obj)?;
                let Type::Object { properties, .. } = self.types.get(object) else { return None };
                properties.iter().find(|p| p.name == *name.sym).map(|p| p.ty)
            }
            _ => None,
        }
    }

    fn class_member(&mut self, id: u32, member: &ClassMember, out: &mut Members) {
        let statics = self.static_scope(id, member);
        self.class_member_kind(id, member, out);
        self.static_params = statics;
    }

    /// While a static member of class `id` is read, the class's type parameters are out of its reach (TS2302); the
    /// previous state, to restore.
    pub(crate) fn static_scope(&mut self, id: u32, member: &ClassMember) -> Vec<u32> {
        let is_static = match member {
            ClassMember::ClassProp(p) => p.is_static,
            ClassMember::PrivateProp(p) => p.is_static,
            ClassMember::AutoAccessor(a) => a.is_static,
            ClassMember::Method(m) => m.is_static,
            ClassMember::PrivateMethod(m) => m.is_static,
            _ => false,
        };
        let params = if is_static { self.classes[id as usize].construct.type_params.clone() } else { Vec::new() };
        std::mem::replace(&mut self.static_params, params)
    }

    fn class_member_kind(&mut self, id: u32, member: &ClassMember, out: &mut Members) {
        match member {
            ClassMember::ClassProp(_) | ClassMember::PrivateProp(_) => self.field_member(id, member, out),
            ClassMember::AutoAccessor(accessor) => self.field_member(id, &accessor_field(accessor), out),
            ClassMember::Method(method) => {
                let Some(name) = self.class_key_name(&method.key) else { return };
                // The library declares it `stack?: string`, so a literal without one is an `Error` too.
                let is_stack = name == "stack" && method.kind == MethodKind::Getter && self.is_library_class(id);
                let shape = MethodShape {
                    kind: method.kind,
                    access: access(method.accessibility, id),
                    is_static: method.is_static,
                    is_abstract: method.is_abstract,
                    is_optional: method.is_optional || is_stack,
                    key: self.property_key(&method.key),
                };
                if method.is_abstract && method.kind != MethodKind::Method {
                    self.declared.members.abstract_properties.insert((id, name.clone()));
                }
                self.method_member(name, &method.function, shape, out);
            }
            ClassMember::PrivateMethod(method) => {
                let name = format!("#{}", method.key.name);
                let shape = MethodShape {
                    kind: method.kind,
                    access: Access::Private(id),
                    is_static: method.is_static,
                    is_abstract: false,
                    is_optional: false,
                    key: None,
                };
                self.method_member(name, &method.function, shape, out);
            }
            ClassMember::Constructor(constructor) => self.constructor_member(id, constructor, out),
            ClassMember::TsIndexSignature(signature) => {
                for property in self.index_signature(signature) {
                    push_member(out, property, signature.is_static, false);
                }
            }
            _ => {}
        }
    }

    /// The type of the field whose key is at `key`: its annotation, what the code of its class gives it, or its value's.
    fn field_type(
        &mut self,
        (annotation, value): (Option<&rtc_swc::ast::TsTypeAnn>, Option<&Expr>),
        key: Span,
        readonly: bool,
    ) -> TypeId {
        if let Some(annotation) = annotation {
            return self.resolve(&annotation.type_ann);
        }
        if let Some(inferred) = self.inferred_field(key) {
            return inferred;
        }
        let Some(value) = value else { return well_known::ERROR };
        // A readonly field keeps the literal it is given, as a `const` does.
        let literal = if readonly { self.literal_initializer(value) } else { None };
        literal.unwrap_or_else(|| self.initializer_type(value))
    }

    /// A field, public or `#private`.
    fn field_member(&mut self, id: u32, member: &ClassMember, out: &mut Members) {
        match member {
            ClassMember::ClassProp(prop) => {
                let Some(name) = self.class_key_name(&prop.key) else { return };
                let ty =
                    self.field_type((prop.type_ann.as_deref(), prop.value.as_deref()), prop.key.span(), prop.readonly);
                let access = access(prop.accessibility, id);
                let property = Property {
                    optional: prop.is_optional,
                    readonly: prop.readonly,
                    access,
                    key: self.property_key(&prop.key),
                    ..Property::new(name, ty)
                };
                if prop.is_abstract {
                    self.declared.members.abstract_properties.insert((id, property.name.clone()));
                }
                push_member(out, property, prop.is_static, prop.is_abstract);
            }
            ClassMember::PrivateProp(prop) => {
                let ty =
                    self.field_type((prop.type_ann.as_deref(), prop.value.as_deref()), prop.key.span, prop.readonly);
                let name = format!("#{}", prop.key.name);
                let property = Property {
                    name,
                    ty,
                    optional: prop.is_optional,
                    readonly: prop.readonly,
                    access: Access::Private(id),
                    place: Place::Own,
                    setter: None,
                    key: None,
                };
                push_member(out, property, prop.is_static, false);
            }
            _ => {}
        }
    }

    /// A constructor: its parameters make the construct signature, its parameter properties are fields.
    pub(crate) fn constructor_member(&mut self, id: u32, constructor: &rtc_swc::ast::Constructor, out: &mut Members) {
        let mut params = Vec::new();
        for param in &constructor.params {
            match param {
                ParamOrTsParamProp::Param(param) => params.push(self.constructor_parameter(&param.pat)),
                ParamOrTsParamProp::TsParamProp(prop) => {
                    let pat = match &prop.param {
                        TsParamPropParam::Ident(binding) => Pat::Ident(binding.clone()),
                        TsParamPropParam::Assign(assign) => Pat::Assign(assign.clone()),
                    };
                    let parameter = self.constructor_parameter(&pat);
                    let access = access(prop.accessibility, id);
                    let optional = matches!(&pat, Pat::Ident(binding) if binding.id.optional);
                    // The constructor writes `undefined` in the property when the call leaves the argument out.
                    let written = [parameter.ty, well_known::UNDEFINED];
                    out.instance.push(Property {
                        name: parameter.name.clone(),
                        ty: if optional { self.types.union(&written) } else { parameter.ty },
                        optional,
                        readonly: prop.readonly,
                        access,
                        place: Place::Own,
                        setter: None,
                        key: None,
                    });
                    params.push(parameter);
                }
            }
        }
        let params = crate::patterns::settle_defaults(&mut self.types, params);
        if constructor.body.is_none() {
            out.overloads.push(params.clone());
        }
        out.construct = Some(params);
    }

    /// A method, a getter or a setter as a property: a method's type is its signature, an accessor's the value it
    /// reads or writes; a getter without a setter is readonly.
    fn method_member(
        &mut self,
        name: String,
        function: &rtc_swc::ast::Function,
        shape: MethodShape,
        out: &mut Members,
    ) {
        let MethodShape { kind, access, is_static, is_abstract, is_optional, key } = shape;
        let signature = Signature { method: true, ..self.first_call(function) };
        let (ty, readonly) = match kind {
            MethodKind::Method => {
                (self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] }), false)
            }
            MethodKind::Getter => (signature.ret, true),
            MethodKind::Setter => (signature.params.first().map_or(well_known::ERROR, |p| p.ty), false),
        };
        let side = if is_static { &mut out.statics } else { &mut out.instance };
        if let Some(existing) = side.iter_mut().find(|p| p.name == name) {
            if kind == MethodKind::Method {
                // Another signature of the method; its implementation adds none.
                if function.body.is_none() {
                    existing.ty = self.types.with_calls_of(existing.ty, ty);
                }
                return;
            }
            // A getter and a setter of one name make one property, writable.
            let (read, written) = match kind {
                MethodKind::Getter if function.return_type.is_some() => ((ty, access), (existing.ty, existing.access)),
                MethodKind::Getter => ((existing.ty, access), (existing.ty, existing.access)),
                _ => ((existing.ty, existing.access), (ty, access)),
            };
            // A setter without an annotation takes what its getter gives.
            let written_ty = if written.0 == well_known::ERROR { read.0 } else { written.0 };
            let pair = Property { ty: read.0, access: read.1, readonly: false, ..existing.clone() };
            *existing = pair.with_setter(written_ty, written.1);
            return;
        }
        let place = if is_static { Place::Own } else { Place::Prototype };
        let property = Property { name, ty, optional: is_optional, readonly, access, place, setter: None, key };
        push_member(out, property, is_static, is_abstract);
    }

    fn constructor_parameter(&mut self, pat: &Pat) -> Parameter {
        let taken = self.parameter(pat, None);
        self.shaped_parameter(pat, taken)
    }

    /// The literal type of an initializer that is a literal (a negated number included).
    fn literal_initializer(&mut self, value: &Expr) -> Option<TypeId> {
        Some(match value {
            Expr::Lit(Lit::Str(s)) => self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned())),
            Expr::Lit(Lit::Num(n)) => self.types.intern(Type::NumberLiteral(n.value.to_bits())),
            Expr::Lit(Lit::BigInt(n)) => self.types.big_literal(n, false),
            Expr::Lit(Lit::Bool(b)) => self.types.intern(Type::BooleanLiteral(b.value)),
            Expr::Unary(unary) if unary.op == rtc_swc::ast::UnaryOp::Minus => match unary.arg.as_ref() {
                Expr::Lit(Lit::Num(n)) => self.types.intern(Type::NumberLiteral((-n.value).to_bits())),
                Expr::Lit(Lit::BigInt(n)) => self.types.big_literal(n, true),
                _ => return None,
            },
            Expr::Paren(paren) => return self.literal_initializer(&paren.expr),
            _ => return None,
        })
    }

    /// The type of an object literal whose properties are written as `name: value`; the error type for any other.
    fn object_initializer(&mut self, object: &rtc_swc::ast::ObjectLit) -> TypeId {
        let mut properties = Vec::new();
        for prop in &object.props {
            let rtc_swc::ast::PropOrSpread::Prop(prop) = prop else { return well_known::ERROR };
            let rtc_swc::ast::Prop::KeyValue(kv) = prop.as_ref() else { return well_known::ERROR };
            let Some(name) = prop_name(&kv.key) else { return well_known::ERROR };
            let ty = self.initializer_type(&kv.value);
            properties.push(Property { key: self.property_key(&kv.key), ..Property::new(name, ty) });
        }
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        self.types.intern(Type::Object { properties, calls: Vec::new() })
    }

    /// The type of `new C(…)` in a field's initializer: a generic class needs its type arguments, and the ones that
    /// the values give are known once the body is checked.
    fn new_initializer(&mut self, new: &rtc_swc::ast::NewExpr) -> TypeId {
        let Expr::Ident(class) = new.callee.as_ref() else { return well_known::ERROR };
        let count = self.lookup_generic(&class.sym).map_or(0, |(params, _)| params.len());
        if count == 0 {
            return self.lookup_type_name(&class.sym).unwrap_or(well_known::ERROR);
        }
        let written = new.type_args.as_ref().filter(|arguments| arguments.params.len() == count);
        let Some(arguments) = written else { return well_known::ERROR };
        self.resolve(&rtc_swc::ast::TsType::TsTypeRef(rtc_swc::ast::TsTypeRef {
            span: Span { lo: class.span.lo, hi: arguments.span.hi },
            type_name: rtc_swc::ast::TsEntityName::Ident(class.clone()),
            type_params: Some(arguments.clone()),
        }))
    }

    /// The type of a field's initializer, as hoisting can tell it before any value is declared: a literal widened,
    /// a template string, an array or an object of such values, a new instance of a class, or the signature a function
    /// annotates; the error type otherwise, until the body is checked.
    pub(crate) fn initializer_type(&mut self, value: &Expr) -> TypeId {
        match value {
            Expr::Lit(Lit::Str(_)) | Expr::Tpl(_) => well_known::STRING,
            Expr::Lit(Lit::Num(_)) => well_known::NUMBER,
            Expr::Lit(Lit::Bool(_)) => well_known::BOOLEAN,
            Expr::Lit(Lit::BigInt(_)) => well_known::BIGINT,
            Expr::Unary(unary) if matches!(unary.arg.as_ref(), Expr::Lit(Lit::Num(_))) => well_known::NUMBER,
            Expr::Unary(unary)
                if unary.op == rtc_swc::ast::UnaryOp::Minus
                    && matches!(unary.arg.as_ref(), Expr::Lit(Lit::BigInt(_))) =>
            {
                well_known::BIGINT
            }
            // `[]` holds nothing yet: an array of `never`, as the official compiler types it.
            Expr::Array(array) => {
                let elements: Vec<TypeId> =
                    array.elems.iter().flatten().map(|e| self.initializer_type(&e.expr)).collect();
                let element = self.types.union(&elements);
                self.types.intern(Type::Array { element, readonly: false })
            }
            Expr::New(new) => self.new_initializer(new),
            Expr::Paren(paren) => self.initializer_type(&paren.expr),
            // A function has the parameters it annotates; what it returns is known once its body is checked.
            Expr::Arrow(arrow) => self.with_type_params(arrow.type_params.as_deref(), |c| {
                let params = arrow.params.iter().map(|pat| c.parameter(pat, None)).collect();
                let params = crate::patterns::settle_defaults(&mut c.types, params);
                let ret = arrow.return_type.as_ref().map_or(well_known::ERROR, |t| c.resolve(&t.type_ann));
                let type_params = c.type_param_list(arrow.type_params.as_deref());
                let predicate = c.predicate(arrow.return_type.as_deref(), &params);
                let call = Signature { type_params, predicate, ..Signature::new(params, ret) };
                c.types.intern(Type::Object { properties: Vec::new(), calls: vec![call] })
            }),
            Expr::Fn(function) => self.declared_signature(&function.function),
            Expr::Object(object) => self.object_initializer(object),
            _ => well_known::ERROR,
        }
    }
}

/// Adds a member to its side, and an abstract one to the abstract names; a concrete instance member implements an
/// inherited abstract one.
fn push_member(out: &mut Members, property: Property, is_static: bool, is_abstract: bool) {
    if is_abstract {
        out.abstracts.push(property.name.clone());
    } else if !is_static {
        out.implemented.push(property.name.clone());
    }
    let side = if is_static { &mut out.statics } else { &mut out.instance };
    // Of two members of one name, which TS2300 reports, the first gives the type.
    if side.iter().all(|p| p.name != property.name) {
        side.push(property);
    }
}

/// The access a modifier gives a member of class `id`.
fn access(modifier: Option<Accessibility>, id: u32) -> Access {
    match modifier {
        Some(Accessibility::Private) => Access::Private(id),
        Some(Accessibility::Protected) => Access::Protected(id),
        _ => Access::Public,
    }
}

/// The text of a template without substitutions.
pub(crate) fn template_text(expr: &Expr) -> Option<String> {
    let Expr::Tpl(template) = expr else { return None };
    let [only] = template.quasis.as_slice() else { return None };
    only.cooked.as_ref().map(|text| text.to_string_lossy().into_owned())
}

/// The name of a member with a fixed key.
pub(crate) fn prop_name(key: &PropName) -> Option<String> {
    match key {
        PropName::Ident(ident) => Some(ident.sym.to_string()),
        PropName::Str(s) => Some(s.value.to_string_lossy().into_owned()),
        PropName::Num(n) => Some(crate::number_text(n.value)),
        // A well-known symbol key is named as the official compiler writes it: `[Symbol.iterator]`.
        // A literal between brackets is the name it spells.
        PropName::Computed(computed) => match computed.expr.as_ref() {
            Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
            Expr::Lit(Lit::Num(n)) => Some(crate::number_text(n.value)),
            Expr::Tpl(_) => template_text(&computed.expr),
            key => well_known_key(key),
        },
        PropName::BigInt(_) => None,
    }
}

/// `[Symbol.iterator]` for the key `Symbol.iterator`.
fn well_known_key(key: &Expr) -> Option<String> {
    let Expr::Member(member) = key else { return None };
    match (member.obj.as_ref(), &member.prop) {
        (Expr::Ident(symbol), rtc_swc::ast::MemberProp::Ident(name)) if &*symbol.sym == "Symbol" => {
            Some(format!("[Symbol.{}]", name.sym))
        }
        _ => None,
    }
}

/// The field an `accessor` member declares: its getter and its setter read and write it, so its type and its value are
/// checked as a field's.
pub(crate) fn accessor_field(accessor: &AutoAccessor) -> ClassMember {
    let (value, type_ann) = (accessor.value.clone(), accessor.type_ann.clone());
    let AutoAccessor { span, is_static, accessibility, is_abstract, is_override, definite, .. } = *accessor;
    match &accessor.key {
        Key::Public(key) => ClassMember::ClassProp(ClassProp {
            span,
            key: key.clone(),
            value,
            type_ann,
            is_static,
            decorators: Vec::new(),
            accessibility,
            is_abstract,
            is_optional: false,
            is_override,
            readonly: false,
            declare: false,
            definite,
        }),
        Key::Private(key) => ClassMember::PrivateProp(PrivateProp {
            span,
            ctxt: SyntaxContext::default(),
            key: key.clone(),
            value,
            type_ann,
            is_static,
            decorators: Vec::new(),
            accessibility,
            is_optional: false,
            is_override,
            readonly: false,
            definite,
        }),
    }
}

/// The private accessors of a class that have a setter and no getter.
fn write_only_private(class: &Class) -> Vec<String> {
    let accessors = |kind: MethodKind| -> Vec<String> {
        class
            .body
            .iter()
            .filter_map(|member| match member {
                ClassMember::PrivateMethod(m) if m.kind == kind => Some(format!("#{}", m.key.name)),
                _ => None,
            })
            .collect()
    };
    let getters = accessors(MethodKind::Getter);
    accessors(MethodKind::Setter).into_iter().filter(|name| !getters.contains(name)).collect()
}

/// What a class's declaration tells about how it is extended and made: whether it extends something, whether
/// that is `null`, its write-only private accessors and its constructor's accessibility.
fn record_heritage(info: &mut ClassInfo, class: &Class) {
    info.derived = class.super_class.is_some();
    info.extends_null = matches!(class.super_class.as_deref(), Some(Expr::Lit(Lit::Null(_))));
    info.write_only = write_only_private(class);
    info.constructor_access = class.body.iter().find_map(|member| match member {
        ClassMember::Constructor(c) if c.body.is_some() => c.accessibility,
        _ => None,
    });
}

/// The name of the property a parameter of a constructor declares.
pub(crate) fn parameter_property(param: &ParamOrTsParamProp) -> Option<&rtc_swc::ast::Ident> {
    use rtc_swc::ast::TsParamPropParam;
    let ParamOrTsParamProp::TsParamProp(prop) = param else { return None };
    match &prop.param {
        TsParamPropParam::Ident(binding) => Some(&binding.id),
        TsParamPropParam::Assign(assign) => match assign.left.as_ref() {
            Pat::Ident(binding) => Some(&binding.id),
            _ => None,
        },
    }
}
