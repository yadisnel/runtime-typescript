//! The members of the classes, the interfaces, the object types, the enumerations and the constant objects of a
//! project: where each one is declared and where it is used. The checker knows the type of the value a member is read
//! of, and the declaration that gives this type its name has the member.

use std::collections::HashMap;

use rt_lint::names::{Kind, str_text};
use rt_project::analysis::Analysis;
use rtc_swc::ast::{
    Class, ClassMember, Decl, DefaultDecl, Expr, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXElement, JSXElementName,
    JSXOpeningElement, MemberExpr, MemberProp, ModuleDecl, ModuleItem, ObjectLit, ObjectPat, ObjectPatProp,
    ParamOrTsParamProp, Pat, Prop, PropName, PropOrSpread, TsEntityName, TsEnumMemberId, TsParamPropParam, TsType,
    TsTypeElement, TsUnionOrIntersectionType,
};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{self, Visit};
use rtc_types::intern::{Type, TypeId};

use crate::names::{Access, Form, Mention, Place, Unit, Units};
use crate::written::{Annotations, Reader};

/// What a declaration has.
#[derive(Debug, Default)]
struct Owner {
    /// Whether it is a class.
    class: bool,
    /// The members of its values.
    members: HashMap<String, Place>,
    /// Those of itself: the static ones of a class, the names of an enumeration, the keys of a constant object.
    own: HashMap<String, Place>,
    /// The declarations whose members it takes.
    parents: Vec<Place>,
}

impl Owner {
    fn has(&self, place: Place) -> bool {
        self.members.values().any(|member| *member == place)
    }
}

/// The members of a project.
pub struct Members<'u, 'a> {
    analysis: &'a Analysis,
    units: &'u Units<'a>,
    owners: HashMap<Place, Owner>,
    /// The object types that have no name.
    literals: Vec<Place>,
    by_name: HashMap<&'a str, Vec<Place>>,
    annotations: Annotations<'a>,
}

/// Which members of a declaration a name is looked for in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Values,
    Itself,
}

impl<'u, 'a> Members<'u, 'a> {
    /// Gathers the declarations with members.
    #[must_use]
    pub fn of(analysis: &'a Analysis, units: &'u Units<'a>) -> Self {
        let (owners, literals, by_name) = (HashMap::new(), Vec::new(), HashMap::new());
        let mut members = Self { analysis, units, owners, literals, by_name, annotations: Annotations::of(units) };
        for unit in units.0.values() {
            let mut gather = Gather { members: &mut members, unit };
            walk::walk_module(&mut gather, unit.ast);
        }
        members
    }

    /// The nearest declaration of a member, looking in a declaration and in those it takes members from.
    fn find(&self, owner: Place, name: &str, side: Side, seen: &mut Vec<Place>) -> Option<Place> {
        if seen.contains(&owner) {
            return None;
        }
        seen.push(owner);
        let known = self.owners.get(&owner)?;
        let list = if side == Side::Values { &known.members } else { &known.own };
        list.get(name).copied().or_else(|| known.parents.iter().find_map(|parent| self.find(*parent, name, side, seen)))
    }

    /// The nearest declaration of a member of the values of a declaration.
    pub(crate) fn declared(&self, owner: Place, name: &str) -> Option<Place> {
        self.find(owner, name, Side::Values, &mut Vec::new())
    }

    const fn reader(&self) -> Reader<'_, 'u, 'a> {
        Reader { members: self, units: self.units, annotations: &self.annotations }
    }

    /// The member `name` of what the program writes that a value is, and of its type when it writes nothing.
    fn given(&self, unit: &Unit<'a>, written: Option<Place>, ty: TypeId, at: Place, name: &str) -> Vec<(Place, Place)> {
        let found = written.and_then(|owner| self.member(owner, name, Side::Values));
        found.map_or_else(|| self.of_type(unit, at.start, ty, name), |found| vec![found])
    }

    /// The first declaration of a member: that of the interface or the class whose member the others give again.
    fn root(&self, owner: Place, name: &str, side: Side, seen: &mut Vec<Place>) -> Option<Place> {
        if seen.contains(&owner) {
            return None;
        }
        seen.push(owner);
        let known = self.owners.get(&owner)?;
        let list = if side == Side::Values { &known.members } else { &known.own };
        let above = known.parents.iter().find_map(|parent| self.root(*parent, name, side, seen));
        above.or_else(|| list.get(name).copied())
    }

    fn member(&self, owner: Place, name: &str, side: Side) -> Option<(Place, Place)> {
        let declared = self.find(owner, name, side, &mut Vec::new())?;
        Some((declared, self.root(owner, name, side, &mut Vec::new())?))
    }

    /// The declarations that a type, read at a byte of a module, has its members from.
    fn owners_of(&self, unit: &Unit<'a>, at: u32, ty: TypeId) -> Vec<(Place, Side)> {
        let program = &self.analysis.checked.program;
        let of = |ty| self.owner_of(unit, ty).or_else(|| Some((self.literal(unit, at, ty)?, Side::Values)));
        program.types.members(ty).into_iter().filter_map(of).collect()
    }

    /// The object type without a name that has the members of a type: the last one before a byte in the same item of the
    /// module, or the only one of the module. The type is the same wherever it is written, so it does not say where.
    fn literal(&self, unit: &Unit<'a>, at: u32, ty: TypeId) -> Option<Place> {
        let types = &self.analysis.checked.program.types;
        let mut names: Vec<String> = types.declared_properties(ty).into_iter().map(|one| one.name).collect();
        names.sort_unstable();
        let has_them = |place: &&Place| {
            let mut own: Vec<&String> = self.owners[*place].members.keys().collect();
            own.sort_unstable();
            place.source == unit.source && !names.is_empty() && own.into_iter().eq(&names)
        };
        let all: Vec<Place> = self.literals.iter().filter(has_them).copied().collect();
        let item =
            unit.ast.body.iter().map(|item| Place::of(unit.source, item)).find(|item| item.holds(unit.source, at));
        let near = all.iter().filter(|place| place.start < at && item.is_some_and(|item| item.start <= place.start));
        let only = || if let [place] = all[..] { Some(place) } else { None };
        near.max_by_key(|place| place.start).copied().or_else(only)
    }

    fn owner_of(&self, unit: &Unit<'a>, ty: TypeId) -> Option<(Place, Side)> {
        let program = &self.analysis.checked.program;
        for class in &program.classes {
            let side = match ty {
                _ if ty == class.instance => Side::Values,
                _ if ty == class.value => Side::Itself,
                _ => continue,
            };
            let source = *self.analysis.typed.get(class.file)?;
            return Some((Place::of(source, &class.decl), side));
        }
        let name = match program.types.get(ty) {
            Type::Instance { generic, .. } => program.types.generic_name(*generic),
            _ => program.types.name(ty)?,
        };
        let here = unit.names.bindings.iter().filter(|binding| binding.name == name);
        let here =
            here.map(|binding| self.units.of_binding(unit, binding)).find(|place| self.owners.contains_key(place));
        let only = || match self.by_name.get(name)?.as_slice() {
            [place] => Some(*place),
            _ => None,
        };
        here.or_else(only).map(|place| (place, Side::Values))
    }

    /// Where the member a member expression names is declared, and its first declaration.
    fn of_expression(&self, unit: &Unit<'a>, object: &Expr, name: &str) -> Vec<(Place, Place)> {
        if let Expr::Ident(ident) = object {
            if let Some(binding) = unit.names.binding(ident)
                && let Kind::Import { module, name: None } = binding.kind
            {
                let place = unit.imports.get(module).and_then(|source| self.units.exported(*source, name));
                return place.map(|place| (place, place)).into_iter().collect();
            }
            let own = self.units.named(unit, ident).map(|place| self.behind(place));
            if let Some(found) = own.and_then(|place| self.member(place, name, Side::Itself)) {
                return vec![found];
            }
        }
        let ty = self.analysis.checked.program.type_of(unit.file, object);
        let (at, written) = (Place::of(unit.source, object), self.reader().of_value(unit, object));
        ty.map(|ty| self.given(unit, written, ty, at, name)).unwrap_or_default()
    }

    /// The declarations that give a type, read at a byte of a module, its members.
    #[must_use]
    pub fn declarations(&self, unit: &Unit<'a>, at: u32, ty: TypeId) -> Vec<Place> {
        self.owners_of(unit, at, ty).into_iter().map(|(place, _)| place).collect()
    }

    /// The classes of each declaration, those of its own classes included.
    #[must_use]
    pub fn below(&self) -> HashMap<Place, Vec<Place>> {
        let mut out: HashMap<Place, Vec<Place>> = HashMap::new();
        for class in self.owners.iter().filter(|(_, owner)| owner.class).map(|(place, _)| *place) {
            let mut above = vec![class];
            let mut at = 0;
            while let Some(place) = above.get(at) {
                let parents = self.owners.get(place).map(|owner| owner.parents.as_slice()).unwrap_or_default();
                let new: Vec<Place> = parents.iter().filter(|parent| !above.contains(parent)).copied().collect();
                above.extend(new);
                at += 1;
            }
            above[1..].iter().for_each(|parent| out.entry(*parent).or_default().push(class));
        }
        out
    }

    fn behind(&self, place: Place) -> Place {
        self.units.behind(place).unwrap_or(place)
    }

    fn of_type(&self, unit: &Unit<'a>, at: u32, ty: TypeId, name: &str) -> Vec<(Place, Place)> {
        let owners = self.owners_of(unit, at, ty);
        owners.into_iter().filter_map(|(owner, side)| self.member(owner, name, side)).collect()
    }

    /// Adds every mention of a member.
    pub fn mentions(&self, out: &mut Vec<Mention>) {
        for owner in self.owners.keys() {
            for side in [Side::Values, Side::Itself] {
                let known = &self.owners[owner];
                let list = if side == Side::Values { &known.members } else { &known.own };
                for (name, place) in list {
                    let root = self.root(*owner, name, side, &mut Vec::new()).unwrap_or(*place);
                    let (access, form) = (Access::Declaration, Form::Plain);
                    out.push(Mention { place: *place, declared: *place, root, form, access });
                }
            }
        }
        for unit in self.units.0.values() {
            let mut uses = Uses { members: self, unit, out: &mut *out };
            walk::walk_module(&mut uses, unit.ast);
        }
    }
}

/// The name a key writes, and its place without quotes or `#`.
pub(crate) fn key(source: usize, key: &PropName) -> Option<(String, Place)> {
    match key {
        PropName::Ident(name) => Some((name.sym.to_string(), Place::of(source, name))),
        PropName::Str(text) => Some((str_text(text).to_owned(), inside(Place::of(source, text)))),
        _ => None,
    }
}

/// A place without its first and its last byte: what is between the quotes.
const fn inside(place: Place) -> Place {
    Place { start: place.start + 1, end: place.end.saturating_sub(1), ..place }
}

pub(crate) fn private(source: usize, name: &rtc_swc::ast::PrivateName) -> (String, Place) {
    let place = Place::of(source, name);
    (format!("#{}", name.name), Place { start: place.start + 1, ..place })
}

/// Gathers the declarations of a module.
struct Gather<'g, 'u, 'a> {
    members: &'g mut Members<'u, 'a>,
    unit: &'u Unit<'a>,
}

impl<'a> Gather<'_, '_, 'a> {
    fn add(&mut self, name: Option<&'a rtc_swc::ast::Ident>, owner: Owner) {
        let Some(name) = name else { return };
        let place = Place::of(self.unit.source, name);
        self.members.by_name.entry(&*name.sym).or_default().push(place);
        self.members.owners.insert(place, owner);
    }

    fn parent(&self, expr: &Expr) -> Option<Place> {
        let Expr::Ident(ident) = expr else { return None };
        let place = self.members.units.named(self.unit, ident)?;
        Some(self.members.behind(place))
    }

    fn class_owner(&self, class: &'a Class) -> Owner {
        let source = self.unit.source;
        let mut owner = Owner { class: true, ..Owner::default() };
        for member in &class.body {
            let (named, is_static) = match member {
                ClassMember::Method(method) => (key(source, &method.key), method.is_static),
                ClassMember::ClassProp(prop) => (key(source, &prop.key), prop.is_static),
                ClassMember::PrivateMethod(method) => (Some(private(source, &method.key)), method.is_static),
                ClassMember::PrivateProp(prop) => (Some(private(source, &prop.key)), prop.is_static),
                ClassMember::Constructor(constructor) => {
                    for param in &constructor.params {
                        let ParamOrTsParamProp::TsParamProp(prop) = param else { continue };
                        let ident = match &prop.param {
                            TsParamPropParam::Ident(ident) => &ident.id,
                            TsParamPropParam::Assign(assign) => match assign.left.as_ref() {
                                Pat::Ident(ident) => &ident.id,
                                _ => continue,
                            },
                        };
                        owner.members.insert(ident.sym.to_string(), Place::of(source, ident));
                    }
                    continue;
                }
                _ => continue,
            };
            if let Some((name, place)) = named {
                let list = if is_static { &mut owner.own } else { &mut owner.members };
                list.entry(name).or_insert(place);
            }
        }
        let above = class.super_class.as_deref().into_iter().chain(class.implements.iter().map(|i| i.expr.as_ref()));
        owner.parents = above.filter_map(|expr| self.parent(expr)).collect();
        owner
    }

    fn elements(&self, elements: &'a [TsTypeElement], owner: &mut Owner) {
        let source = self.unit.source;
        for element in elements {
            let key = match element {
                TsTypeElement::TsPropertySignature(prop) if !prop.computed => prop.key.as_ref(),
                TsTypeElement::TsMethodSignature(method) if !method.computed => method.key.as_ref(),
                TsTypeElement::TsGetterSignature(getter) if !getter.computed => getter.key.as_ref(),
                TsTypeElement::TsSetterSignature(setter) if !setter.computed => setter.key.as_ref(),
                _ => continue,
            };
            let named = match key {
                Expr::Ident(ident) => (ident.sym.to_string(), Place::of(source, ident)),
                Expr::Lit(rtc_swc::ast::Lit::Str(text)) => (str_text(text).to_owned(), inside(Place::of(source, text))),
                _ => continue,
            };
            owner.members.entry(named.0).or_insert(named.1);
        }
    }

    /// The members an alias gives a name to.
    fn alias(&self, ty: &'a TsType, owner: &mut Owner) {
        match ty {
            TsType::TsTypeLit(literal) => self.elements(&literal.members, owner),
            TsType::TsParenthesizedType(inner) => self.alias(&inner.type_ann, owner),
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsIntersectionType(parts)) => {
                parts.types.iter().for_each(|part| self.alias(part, owner));
            }
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsUnionType(parts)) => {
                parts.types.iter().for_each(|part| self.alias(part, owner));
            }
            TsType::TsTypeRef(reference) => {
                if let TsEntityName::Ident(ident) = &reference.type_name
                    && let Some(place) = self.members.units.named(self.unit, ident)
                {
                    owner.parents.push(self.members.behind(place));
                }
            }
            _ => {}
        }
    }

    fn interface(&mut self, interface: &'a rtc_swc::ast::TsInterfaceDecl) {
        let mut owner = Owner::default();
        self.elements(&interface.body.body, &mut owner);
        owner.parents = interface.extends.iter().filter_map(|parent| self.parent(&parent.expr)).collect();
        self.add(Some(&interface.id), owner);
    }
}

/// The keys of a constant object, which declares them when no type does.
fn keys(source: usize, object: &ObjectLit) -> HashMap<String, Place> {
    let of = |prop: &PropOrSpread| match prop {
        PropOrSpread::Prop(prop) => match prop.as_ref() {
            Prop::KeyValue(pair) => key(source, &pair.key),
            Prop::Method(method) => key(source, &method.key),
            Prop::Getter(getter) => key(source, &getter.key),
            Prop::Shorthand(ident) => Some((ident.sym.to_string(), Place::of(source, ident))),
            _ => None,
        },
        PropOrSpread::Spread(_) => None,
    };
    object.props.iter().filter_map(of).collect()
}

impl<'a> Visit<'a> for Gather<'_, '_, 'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item {
            match &export.decl {
                DefaultDecl::Class(class) => {
                    let owner = self.class_owner(&class.class);
                    self.add(class.ident.as_ref(), owner);
                }
                DefaultDecl::TsInterfaceDecl(interface) => self.interface(interface),
                DefaultDecl::Fn(_) => {}
            }
        }
        walk::walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Class(class) => {
                let owner = self.class_owner(&class.class);
                self.add(Some(&class.ident), owner);
            }
            Decl::TsInterface(interface) => self.interface(interface),
            Decl::TsTypeAlias(alias) => {
                let mut owner = Owner::default();
                self.alias(&alias.type_ann, &mut owner);
                self.add(Some(&alias.id), owner);
            }
            Decl::TsEnum(e) => {
                let mut owner = Owner::default();
                for member in &e.members {
                    if let TsEnumMemberId::Ident(ident) = &member.id {
                        owner.own.insert(ident.sym.to_string(), Place::of(self.unit.source, ident));
                    }
                }
                self.add(Some(&e.id), owner);
            }
            Decl::Var(var) => {
                for declarator in &var.decls {
                    if let (Pat::Ident(name), Some(Expr::Object(object))) =
                        (&declarator.name, declarator.init.as_deref())
                        && name.type_ann.is_none()
                    {
                        let own = keys(self.unit.source, object);
                        self.members
                            .owners
                            .insert(Place::of(self.unit.source, &name.id), Owner { own, ..Owner::default() });
                    }
                }
            }
            _ => {}
        }
        walk::walk_decl(self, decl);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeLit(literal) = ty {
            let mut owner = Owner::default();
            self.elements(&literal.members, &mut owner);
            // Those of an alias are of its name.
            let is_new = |place: &Place| !self.members.owners.values().any(|known| known.has(*place));
            if owner.members.values().all(is_new) && !owner.members.is_empty() {
                let place = Place::of(self.unit.source, literal);
                self.members.literals.push(place);
                self.members.owners.insert(place, owner);
            }
        }
        walk::walk_type(self, ty);
    }
}

/// The type of the props of the component of a tag of the file `file`; none when it is an element or has no props.
#[must_use]
pub fn props_of(analysis: &Analysis, file: usize, tag: &JSXOpeningElement) -> Option<TypeId> {
    let JSXElementName::Ident(name) = &tag.name else { return None };
    let program = &analysis.checked.program;
    let component = program.type_of(file, &Expr::Ident(name.clone()))?;
    let Type::Object { calls, .. } = program.types.get(component) else { return None };
    Some(calls.first()?.params.first()?.ty)
}

/// Gathers the uses of a module.
struct Uses<'m, 'u, 'a> {
    members: &'m Members<'u, 'a>,
    unit: &'u Unit<'a>,
    out: &'m mut Vec<Mention>,
}

impl<'a> Uses<'_, '_, 'a> {
    fn add(&mut self, place: Place, found: Vec<(Place, Place)>, form: Form) {
        let mention = |(declared, root)| Mention { place, declared, root, form, access: Access::Use };
        self.out.extend(found.into_iter().filter(|(declared, _)| *declared != place).map(mention));
    }

    fn member(&mut self, member: &'a MemberExpr) {
        let (name, place) = match &member.prop {
            MemberProp::Ident(name) => (name.sym.to_string(), Place::of(self.unit.source, name)),
            MemberProp::PrivateName(name) => private(self.unit.source, name),
            MemberProp::Computed(_) => return,
        };
        let found = self.members.of_expression(self.unit, &member.obj, &name);
        self.add(place, found, Form::Plain);
    }

    fn context(&self, node: &impl Spanned) -> Option<TypeId> {
        self.members.analysis.checked.program.context_of(self.unit.file, node.span())
    }

    fn given(&mut self, owner: Option<Place>, ty: TypeId, (name, place): (String, Place), form: Form) {
        let found = self.members.given(self.unit, owner, ty, place, &name);
        self.add(place, found, form);
    }

    /// The props that a tag gives to its component.
    fn tag(&mut self, tag: &'a JSXOpeningElement) {
        let Some(ty) = props_of(self.members.analysis, self.unit.file, tag) else { return };
        let JSXElementName::Ident(component) = &tag.name else { return };
        let owner = self.members.reader().of_props(self.unit, component);
        for attribute in &tag.attrs {
            if let JSXAttrOrSpread::JSXAttr(JSXAttr { name: JSXAttrName::Ident(name), .. }) = attribute {
                self.given(owner, ty, (name.sym.to_string(), Place::of(self.unit.source, name)), Form::Plain);
            }
        }
    }

    fn object(&mut self, object: &'a ObjectLit) {
        let Some(ty) = self.context(object) else { return };
        let source = self.unit.source;
        let owner = self.members.reader().of_place(Place::of(source, object));
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let (named, form) = match prop.as_ref() {
                Prop::KeyValue(pair) => (key(source, &pair.key), Form::Plain),
                Prop::Method(method) => (key(source, &method.key), Form::Plain),
                Prop::Getter(getter) => (key(source, &getter.key), Form::Plain),
                Prop::Setter(setter) => (key(source, &setter.key), Form::Plain),
                Prop::Shorthand(ident) => {
                    (Some((ident.sym.to_string(), Place::of(source, ident))), Form::ShorthandProperty)
                }
                Prop::Assign(_) => continue,
            };
            if let Some(named) = named {
                self.given(owner, ty, named, form);
            }
        }
    }

    fn pattern(&mut self, pattern: &'a ObjectPat) {
        let Some(ty) = self.context(pattern) else { return };
        let source = self.unit.source;
        let owner = self.members.reader().of_place(Place::of(source, pattern));
        for prop in &pattern.props {
            match prop {
                ObjectPatProp::KeyValue(pair) => {
                    if let Some(named) = key(source, &pair.key) {
                        self.given(owner, ty, named, Form::Plain);
                    }
                }
                ObjectPatProp::Assign(assign) => {
                    let ident = &assign.key.id;
                    let named = (ident.sym.to_string(), Place::of(source, ident));
                    self.given(owner, ty, named, Form::ShorthandProperty);
                }
                ObjectPatProp::Rest(_) => {}
            }
        }
    }
}

impl<'a> Visit<'a> for Uses<'_, '_, 'a> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Member(member) => self.member(member),
            Expr::OptChain(chain) => {
                if let rtc_swc::ast::OptChainBase::Member(member) = chain.base.as_ref() {
                    self.member(member);
                }
            }
            Expr::Assign(assign) => match &assign.left {
                rtc_swc::ast::AssignTarget::Simple(rtc_swc::ast::SimpleAssignTarget::Member(member)) => {
                    self.member(member);
                }
                rtc_swc::ast::AssignTarget::Pat(rtc_swc::ast::AssignTargetPat::Object(pattern)) => {
                    self.pattern(pattern);
                }
                _ => {}
            },
            Expr::Object(object) => self.object(object),
            _ => {}
        }
        walk::walk_expr(self, expr);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        self.tag(&element.opening);
        walk::walk_jsx(self, element);
    }

    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Object(pattern) = pat {
            self.pattern(pattern);
        }
        walk::walk_pat(self, pat);
    }
}
