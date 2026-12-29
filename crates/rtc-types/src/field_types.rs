//! Fields without a type (007 FR-001). One without a value (`x;`) has the type the constructor leaves in `this.x` at its
//! end, and `static x;` the one the class's static blocks leave; one they never assign, or only empty with `null` and
//! `undefined`, is TS7008. One with a value whose type is known once it is checked (`x = make()`) has that type.

use rtc_swc::ast::{AssignExpr, AssignTarget, Class, ClassMember, Expr, Key, SimpleAssignTarget, Stmt};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::classes::{accessor_field, prop_name};
use crate::intern::{Signature, Type, TypeId, well_known};

/// What the constructor or a static block being checked assigns to the fields of `this`.
#[derive(Clone, Debug)]
pub(crate) struct FieldWrites {
    /// How many functions are being checked in it: an assignment in a nested one runs later, and does not count.
    functions: usize,
    writes: Vec<FieldWrite>,
}

#[derive(Clone, Debug)]
struct FieldWrite {
    name: String,
    ty: TypeId,
    at: BytePos,
    /// Where its target is written.
    target: Span,
}

/// A field without a type or a value.
struct OpenField {
    name: String,
    key: Span,
    is_static: bool,
}

/// The name and the place of a field declared without a type or a value.
fn open_field(member: &ClassMember) -> Option<OpenField> {
    match member {
        ClassMember::ClassProp(prop) if prop.type_ann.is_none() && prop.value.is_none() => {
            Some(OpenField { name: prop_name(&prop.key)?, key: prop.key.span(), is_static: prop.is_static })
        }
        ClassMember::PrivateProp(prop) if prop.type_ann.is_none() && prop.value.is_none() => {
            let name = format!("#{}", prop.key.name);
            Some(OpenField { name, key: prop.key.span, is_static: prop.is_static })
        }
        ClassMember::AutoAccessor(accessor) => open_field(&accessor_field(accessor)),
        _ => None,
    }
}

/// A field declared with a value and without a type.
struct ValuedField<'a> {
    key: Span,
    value: &'a Expr,
    readonly: bool,
}

fn valued_field(member: &ClassMember) -> Option<ValuedField<'_>> {
    let (key, annotation, value, readonly) = match member {
        ClassMember::ClassProp(prop) => (prop.key.span(), &prop.type_ann, &prop.value, prop.readonly),
        ClassMember::PrivateProp(prop) => (prop.key.span, &prop.type_ann, &prop.value, prop.readonly),
        ClassMember::AutoAccessor(accessor) => {
            let key = match &accessor.key {
                Key::Public(key) => key.span(),
                Key::Private(key) => key.span,
            };
            (key, &accessor.type_ann, &accessor.value, false)
        }
        _ => return None,
    };
    let value = value.as_deref().filter(|_| annotation.is_none())?;
    Some(ValuedField { key, value, readonly })
}

/// The members of a class with each `accessor` as the field it stands for.
pub(crate) fn with_accessors_as_fields(body: &[ClassMember]) -> Vec<ClassMember> {
    body.iter()
        .map(|member| match member {
            ClassMember::AutoAccessor(accessor) => accessor_field(accessor),
            other => other.clone(),
        })
        .collect()
}

/// The statements of a constructor, or of a static block when `is_static`, that give the fields of a class their
/// values.
fn initializing_body(member: &ClassMember, is_static: bool) -> Option<&[Stmt]> {
    match member {
        ClassMember::Constructor(constructor) if !is_static => constructor.body.as_ref().map(|b| b.stmts.as_slice()),
        ClassMember::StaticBlock(block) if is_static => Some(&block.body.stmts),
        _ => None,
    }
}

impl Checker {
    /// Checks the constructor and the static blocks of class `id` before its other members when they give its open
    /// fields their types, and builds the class with those types. The places of the members checked.
    pub(crate) fn check_initializers_first(&mut self, id: u32, class: &Class) -> Vec<usize> {
        let fields: Vec<OpenField> = class.body.iter().filter_map(open_field).collect();
        let mut checked = Vec::new();
        for is_static in [false, true] {
            let open: Vec<&OpenField> = fields.iter().filter(|f| f.is_static == is_static).collect();
            if !open.is_empty() {
                self.infer_fields(id, class, &open, &mut checked);
            }
        }
        if self.has_inferred_fields(class) {
            self.rebuild_class(id, class);
        }
        self.check_values_first(id, class, &mut checked);
        checked
    }

    /// Checks the fields of class `id` whose value gives them a type that building the class cannot tell, in order, and
    /// builds the class with it: what is checked after them reads it.
    fn check_values_first(&mut self, id: u32, class: &Class, checked: &mut Vec<usize>) {
        for (i, member) in class.body.iter().enumerate() {
            let Some(ValuedField { key, value, readonly }) = valued_field(member) else { continue };
            let found = self.initializer_type(value);
            if !self.has_error(found) {
                continue;
            }
            self.check_class_member(id, member, &class.body);
            checked.push(i);
            let Some(ty) = self.ir.type_of(self.file, value).filter(|ty| *ty != well_known::ERROR) else { continue };
            // A readonly field keeps a literal type, as a `const` does.
            let ty = if readonly { ty } else { self.types.widen(ty) };
            let ty = self.without_own_type(ty, self.classes[id as usize].instance);
            self.declared.inferred_fields.insert((self.file, key), ty);
            self.rebuild_class(id, class);
        }
    }

    /// `ty` with `instance`, the type a class has while it is checked, replaced by a reference to the class.
    fn without_own_type(&mut self, ty: TypeId, instance: TypeId) -> TypeId {
        if ty == instance {
            return self.declared.this_type.and_then(|this| self.itself_of(this)).unwrap_or(ty);
        }
        match self.types.get(ty).clone() {
            Type::Union(members) => {
                let members: Vec<TypeId> = members.into_iter().map(|m| self.without_own_type(m, instance)).collect();
                self.types.union(&members)
            }
            Type::Array { element, readonly } => {
                let element = self.without_own_type(element, instance);
                self.types.intern(Type::Array { element, readonly })
            }
            Type::Object { properties, calls } if properties.is_empty() && !calls.is_empty() => {
                let returning = |c: &mut Self, call: Signature| {
                    let ret = c.without_own_type(call.ret, instance);
                    Signature { ret, ..call }
                };
                let calls = calls.into_iter().map(|call| returning(self, call)).collect();
                self.types.intern(Type::Object { properties, calls })
            }
            _ => ty,
        }
    }

    /// Whether some part of `ty` is not known.
    pub(crate) fn has_error(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            Type::Error => true,
            Type::Array { element, .. } => self.has_error(*element),
            Type::Object { properties, calls } if self.types.name(ty).is_none() => {
                properties.iter().any(|p| self.has_error(p.ty)) || calls.iter().any(|call| self.has_error(call.ret))
            }
            _ => false,
        }
    }

    /// The types of the fields `open`, all static or none, from the bodies of `class` that initialize them.
    fn infer_fields(&mut self, id: u32, class: &Class, open: &[&OpenField], checked: &mut Vec<usize>) {
        let is_static = open.iter().any(|f| f.is_static);
        let (mut writes, mut bodies) = (Vec::new(), Vec::new());
        for (i, member) in class.body.iter().enumerate() {
            let Some(body) = initializing_body(member, is_static) else { continue };
            // A constructor's body is a function being checked; a static block's is part of its class's.
            let functions = self.returns.len() + usize::from(!is_static);
            let outer = self.declared.field_writes.replace(FieldWrites { functions, writes: Vec::new() });
            self.check_class_member(id, member, &class.body);
            let found = std::mem::replace(&mut self.declared.field_writes, outer);
            writes.extend(found.into_iter().flat_map(|f| f.writes));
            bodies.extend(body);
            checked.push(i);
        }
        for field in open {
            self.infer_field(field, &writes, &bodies);
        }
    }

    /// Whether a field of `class` has the type its constructor or its static blocks give it.
    pub(crate) fn has_inferred_fields(&self, class: &Class) -> bool {
        let open = class.body.iter().filter_map(open_field).map(|field| field.key);
        let mut keys = open.chain(class.body.iter().filter_map(valued_field).map(|field| field.key));
        keys.any(|key| self.inferred_field(key).is_some())
    }

    /// The type an assignment or its value gave the field whose name is at `key`, declared without one.
    pub(crate) fn inferred_field(&self, key: Span) -> Option<TypeId> {
        self.declared.inferred_fields.get(&(self.file, key)).copied()
    }

    /// Keeps `this.name = value` while a constructor or a static block is checked.
    pub(crate) fn record_field_write(&mut self, assign: &AssignExpr, value: TypeId) {
        let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left else { return };
        let functions = self.returns.len();
        let Some(name) = crate::class_check::this_member(member) else { return };
        if let Some(fields) = &mut self.declared.field_writes
            && fields.functions == functions
        {
            fields.writes.push(FieldWrite { name, ty: value, at: assign.span.lo, target: member.span });
        }
    }

    /// The type `field` holds at the end of `body`: what its last unconditional assignment and those after it give,
    /// with `undefined` when none is unconditional.
    fn infer_field(&mut self, field: &OpenField, writes: &[FieldWrite], body: &[&Stmt]) {
        let last = body.iter().rev().find(|s| crate::constructor_fields::assigned_by(s).contains(&field.name));
        let from = last.map_or(BytePos(0), |stmt| stmt.span().lo);
        let given = writes.iter().filter(|w| w.name == field.name && w.at >= from).map(|w| w.ty);
        let mut types: Vec<TypeId> = given.collect();
        // Without an assignment `all` holds too: the field keeps its TS7008.
        if types.iter().all(|ty| self.is_empty_value(*ty)) {
            return;
        }
        if last.is_none() {
            types.push(well_known::UNDEFINED);
        }
        let ty = if types.contains(&well_known::ERROR) { well_known::ERROR } else { self.types.union(&types) };
        let ty = self.types.widen(ty);
        self.declared.inferred_fields.insert((self.file, field.key), ty);
        // An earlier assignment must fit the type the later ones leave.
        for write in writes.iter().filter(|w| w.name == field.name && w.at < from) {
            if !self.assignable(write.ty, ty) {
                let message = self.not_assignable(write.ty, ty, false);
                self.report(crate::codes::NOT_ASSIGNABLE, write.target, message);
            }
        }
    }

    /// Whether every value of `ty` is `null` or `undefined`.
    fn is_empty_value(&self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| matches!(*m, well_known::NULL | well_known::UNDEFINED))
    }
}
