//! Who may read and write a member of a class (007 FR-005): a private one in its class (TS2341), a protected one in its
//! class and its subclasses, through an instance of the subclass (TS2445, TS2446). A function whose `this` parameter is
//! of a class reaches what the class does with its protected members.

use rtc_swc::ast::{AssignTarget, IdentName, MemberProp, SimpleAssignTarget};
use rtc_swc::common::Span;

use crate::binder::{Checker, ThisContext};
use crate::codes;
use crate::intern::{Access, Type, TypeId};

impl Checker {
    /// Checks that the member `name` of `object` may be read here.
    pub(crate) fn check_access(&mut self, object: TypeId, name: &IdentName) {
        let object = self.receiver(object);
        let object = self.opened(object);
        if let Some(property) = self.property_info(object, &name.sym) {
            self.check_member_access(object, name, property.access);
        }
    }

    /// Checks that the member `name` of `object` may be written here: a setter may be less accessible than its getter.
    pub(crate) fn check_write_access(&mut self, object: TypeId, name: &IdentName) {
        let object = self.receiver(object);
        let object = self.opened(object);
        let Some(property) = self.property_info(object, &name.sym) else { return };
        let access = property.setter.map_or(property.access, |setter| setter.access);
        self.check_member_access(object, name, access);
    }

    /// What writing the property `name` of `object` takes, when its setter differs from its getter.
    pub(crate) fn written_type(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let object = self.receiver(object);
        let object = self.opened(object);
        self.property_info(object, name)?.setter.map(|setter| setter.ty)
    }

    /// What reading the target of an assignment gives, when writing it takes another type.
    pub(crate) fn accessor_read(&mut self, target: &AssignTarget) -> Option<TypeId> {
        let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = target else { return None };
        let name = match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::PrivateName(name) => format!("#{}", name.name),
            MemberProp::Computed(_) => return None,
        };
        let object = self.ir.type_of(self.file, &member.obj)?;
        self.written_type(object, &name)?;
        self.property(object, &name)
    }

    /// What stands for the value last written to an accessor whose setter takes another type than its getter gives:
    /// `target op= value` must fit it, whatever the getter gives.
    pub(crate) fn written_symbol(&mut self, target: &AssignTarget) -> Option<usize> {
        self.accessor_read(target)?;
        let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = target else { return None };
        let (root, path) = self.member_path(member)?;
        let object = self.ir.type_of(self.file, &member.obj)?;
        let name = path.rsplit('.').next()?.to_owned();
        let taken = self.written_type(object, &name)?;
        self.symbol_at(&root, format!("{path}="), taken)
    }

    /// TS2339 for a property that the members of a union declare apart, one of them as private or protected: the union
    /// has no such property. True when it is reported.
    pub(crate) fn check_shared_property(&mut self, object: TypeId, index: TypeId, at: Span) -> bool {
        let Type::StringLiteral(name) = self.types.get(index).clone() else { return false };
        let object = self.types.expand(object);
        let Type::Union(members) = self.types.get(object).clone() else { return false };
        let mut owners = Vec::new();
        for member in members {
            let member = self.opened(member);
            let Some(declared) = self.declaring_classes(member, &name) else { return false };
            owners.push(declared);
        }
        let hidden = owners.iter().any(|declared| !declared.is_empty());
        let shared = owners.first().is_some_and(|first| first.iter().any(|o| owners.iter().all(|d| d.contains(o))));
        if !hidden || shared {
            return false;
        }
        self.missing_property(object, &name, at);
        true
    }

    /// The classes that declare the property `name` of `object` as private or protected; none when it has no such
    /// property.
    fn declaring_classes(&mut self, object: TypeId, name: &str) -> Option<Vec<u32>> {
        if let Type::Intersection(members) = self.types.get(object).clone() {
            let parts: Vec<TypeId> = members.into_iter().map(|member| self.opened(member)).collect();
            let found: Vec<Vec<u32>> =
                parts.into_iter().filter_map(|part| self.declaring_classes(part, name)).collect();
            return (!found.is_empty()).then(|| found.concat());
        }
        Some(match self.property_info(object, name)?.access {
            Access::Public => Vec::new(),
            Access::Private(owner) | Access::Protected(owner) => vec![owner],
        })
    }

    fn check_member_access(&mut self, object: TypeId, name: &IdentName, access: Access) {
        let (owner, enclosing) = match access {
            Access::Public => return,
            Access::Private(owner) if self.class_stack.contains(&owner) => return,
            Access::Private(owner) => (owner, None),
            Access::Protected(owner) => (owner, self.enclosing_class(owner)),
        };
        if let Some(enclosing) = enclosing {
            self.check_protected_receiver(object, (owner, enclosing), &name.sym, name.span);
            return;
        }
        let class = &self.classes[owner as usize].name;
        let message = if matches!(access, Access::Protected(_)) {
            format!(
                "Property '{}' is protected and only accessible within class '{class}' and its subclasses.",
                name.sym
            )
        } else {
            format!("Property '{}' is private and only accessible within class '{class}'.", name.sym)
        };
        self.report(codes::PRIVATE, name.span, message);
    }

    /// Whether class `from` is `ancestor` or extends it.
    pub(crate) fn derives(&self, from: u32, ancestor: u32) -> bool {
        let mut class = Some(from);
        while let Some(id) = class {
            if id == ancestor {
                return true;
            }
            class = self.classes[id as usize].base;
        }
        false
    }

    /// The class whose code is being checked that may use the protected members of `owner`: the closest one around that
    /// is `owner` or extends it, or the one of the function's `this`.
    fn enclosing_class(&mut self, owner: u32) -> Option<u32> {
        if let Some(found) = self.class_stack.iter().rev().copied().find(|class| self.derives(*class, owner)) {
            return Some(found);
        }
        let Some(ThisContext::Typed(this)) = self.this_types.last().copied() else { return None };
        let this = match *self.types.get(this) {
            Type::Param(param) => self.types.constraint(param).unwrap_or(this),
            _ => this,
        };
        let this = self.receiver(this);
        let this = self.opened(this);
        self.class_of(this).filter(|class| self.derives(*class, owner))
    }

    /// TS2446: a protected instance member of `owner` read in its subclass `enclosing` through an instance that is not of
    /// that subclass (or of one of its own subclasses).
    fn check_protected_receiver(&mut self, object: TypeId, (owner, enclosing): (u32, u32), name: &str, at: Span) {
        let receiver = self
            .classes
            .iter()
            .position(|c| c.instance == object && matches!(self.types.get(object), Type::Object { .. }));
        let Some(receiver) = receiver.and_then(|r| u32::try_from(r).ok()) else { return };
        if enclosing == owner || self.derives(receiver, enclosing) {
            return;
        }
        let (wanted, found) = (&self.classes[enclosing as usize].name, &self.classes[receiver as usize].name);
        let message = format!(
            "Property '{name}' is protected and only accessible through an instance of class '{wanted}'. This is an instance of class '{found}'."
        );
        self.report_numbered(codes::PRIVATE, 2446, at, message);
    }
}
