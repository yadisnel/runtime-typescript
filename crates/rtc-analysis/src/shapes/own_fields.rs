//! The fields that a class declares itself, and whether its objects have a table of methods.

use rtc_swc::ast::{ClassMember, Expr};
use rtc_types::intern::TypeId;

use crate::collect::{constructor_param, field_name};
use crate::model::{ClassId, ClassInfo, Model, key_name};

/// A field a class declares itself.
pub(super) struct OwnField {
    pub name: String,
    pub optional: bool,
    /// The type of its initializer, or of the parameter that declares it.
    pub value: Option<TypeId>,
}

/// The names of the fields a class declares itself.
pub(crate) fn field_names(model: &Model<'_>, class: &ClassInfo<'_>) -> Vec<String> {
    let id = model.functions[class.constructor].class;
    id.map(|id| own_fields(model, id)).unwrap_or_default().into_iter().map(|f| f.name).collect()
}

/// The names of the static fields that `class` declares itself.
pub(crate) fn static_field_names(model: &Model<'_>, class: &ClassInfo<'_>) -> Vec<String> {
    let is_static = |member: &&ClassMember| match member {
        ClassMember::ClassProp(p) => p.is_static,
        ClassMember::PrivateProp(p) => p.is_static,
        ClassMember::AutoAccessor(a) => a.is_static,
        _ => false,
    };
    let members = class.ast.body.iter().filter(is_static);
    members.filter_map(|member| initialized_field(model, class.file, member)).collect()
}

/// The names of the fields that `class` declares itself, in the order of their places, and whether each is optional.
pub(crate) fn own_field_names(model: &Model<'_>, class: ClassId) -> Vec<(String, bool)> {
    own_fields(model, class).into_iter().map(|field| (field.name, field.optional)).collect()
}

/// The name of the field that `member`, of a class of `file`, declares.
pub(crate) fn initialized_field(model: &Model<'_>, file: usize, member: &ClassMember) -> Option<String> {
    match member {
        ClassMember::ClassProp(p) => key_name(model, file, &p.key),
        ClassMember::PrivateProp(p) => Some(format!("#{}", p.key.name)),
        ClassMember::AutoAccessor(a) => match &a.key {
            rtc_swc::ast::Key::Private(name) => Some(format!("#{}", name.name)),
            rtc_swc::ast::Key::Public(key) => key_name(model, file, key),
        },
        _ => None,
    }
}

/// The fields `class` declares itself, in the order of its body: those a parameter of the constructor declares are
/// at the constructor.
pub(super) fn own_fields(model: &Model<'_>, class: ClassId) -> Vec<OwnField> {
    let Some(info) = &model.classes[class] else { return Vec::new() };
    let type_of = |value: Option<&Expr>| value.and_then(|v| model.program.type_of(info.file, v));
    let mut out = Vec::new();
    for member in &info.ast.body {
        match member {
            ClassMember::ClassProp(p) if !p.is_static && !p.declare => {
                let Some(name) = key_name(model, info.file, &p.key) else { continue };
                out.push(OwnField { name, optional: p.is_optional, value: type_of(p.value.as_deref()) });
            }
            ClassMember::PrivateProp(p) if !p.is_static => out.push(OwnField {
                name: format!("#{}", p.key.name),
                optional: p.is_optional,
                value: type_of(p.value.as_deref()),
            }),
            ClassMember::AutoAccessor(a) if !a.is_static => {
                let name = match &a.key {
                    rtc_swc::ast::Key::Private(name) => Some(format!("#{}", name.name)),
                    rtc_swc::ast::Key::Public(key) => key_name(model, info.file, key),
                };
                let value = type_of(a.value.as_deref());
                out.extend(name.map(|name| OwnField { name, optional: false, value }));
            }
            ClassMember::Constructor(c) if c.body.is_some() => {
                let fields = c.params.iter().map(constructor_param).filter_map(|p| field_name(&p));
                out.extend(fields.map(|binding| OwnField {
                    name: binding.id.sym.to_string(),
                    optional: binding.id.optional,
                    // The parameter's own type: the instance's leaves out the one its default gives.
                    value: model.declared(info.file, &binding.id).map(|id| model.program.symbols[id].ty),
                }));
            }
            _ => {}
        }
    }
    out
}

/// Whether `class` is `Error`, the root of the error classes.
pub(super) fn is_error(model: &Model<'_>, class: ClassId) -> bool {
    let info = &model.program.classes[class];
    info.base.is_none() && model.program.declares_errors(info.file)
}

/// Whether the objects of `class` have a vtable pointer: some class of its inheritance tree has an overridden
/// method, and every class of the tree has the pointer then, so that a field keeps its offset in the subclasses. Errors
/// always have it, since the runtime makes them too.
pub(super) fn needs_vtable(model: &Model<'_>, class: ClassId) -> bool {
    if model.ancestry(class).last().is_some_and(|root| is_error(model, *root)) {
        return true;
    }
    let root = |c: ClassId| model.ancestry(c).last().copied();
    let tree = (0..model.classes.len()).filter(|c| root(*c) == root(class));
    tree.filter_map(|c| model.classes[c].as_ref()).any(|info| {
        info.methods
            .iter()
            .filter(|m| !m.is_static && !m.name.starts_with('#'))
            .any(|m| info.base.is_some_and(|base| model.method(base, &m.name, m.kind, false).is_some()))
    })
}
