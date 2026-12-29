//! What a type is made from when its values come as texts (048 FR-008): the parameters of a path, a query or a form.

use rtc_types::intern::{Interner, Property, Type, TypeId, well_known};
use rtc_types::ir::Program;

use crate::subst::open;
use crate::validated::{Asked, Kind, Refinements, asked, is_no_key};

/// How the texts of a name become the value of a property.
#[derive(Clone, Debug, PartialEq)]
pub struct TextForms {
    /// The types that one text may be of, in the order in which they are tried: the ones that take any text go last.
    pub scalars: Vec<Asked>,
    /// The type of the elements of the array that has every text of the name.
    pub list: Option<TypeId>,
    /// Whether the value may be `undefined`.
    pub takes_none: bool,
}

/// A property of a type that is made from texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextField {
    /// Its name.
    pub name: String,
    /// Whether the name may be missing.
    pub is_optional: bool,
    /// Whether it takes every text of the name.
    pub is_list: bool,
}

/// The type that no text gives, and the property that has it: an empty name for the whole type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoText {
    /// The name of the property.
    pub name: String,
    /// The type.
    pub ty: TypeId,
}

/// The forms that a text of a `ty` has.
///
/// # Errors
///
/// The type that no text gives.
pub fn text_forms(program: &Program, types: &mut Interner, ty: TypeId) -> Result<TextForms, TypeId> {
    let whole = asked(program, types, ty)?;
    let members = match &whole.kind {
        Kind::Union(members) => {
            members.iter().map(|member| asked(program, types, *member)).collect::<Result<Vec<_>, _>>()?
        }
        _ => vec![whole.clone()],
    };
    let mut forms = TextForms { scalars: Vec::new(), list: None, takes_none: false };
    let mut texts = Vec::new();
    for member in members {
        match member.kind {
            Kind::Undefined => forms.takes_none = true,
            Kind::Text => texts.push(member),
            Kind::List(element) if forms.list.is_none() && is_scalar(program, types, element)? => {
                forms.list = Some(element);
            }
            Kind::Boolean
            | Kind::Number
            | Kind::Native(_)
            | Kind::TextLiteral(_)
            | Kind::NumberLiteral(_)
            | Kind::BooleanLiteral(_) => forms.scalars.push(member),
            _ => return Err(member.ty),
        }
    }
    forms.scalars.extend(texts);
    if forms.scalars.is_empty() && forms.list.is_none() { Err(whole.ty) } else { Ok(forms) }
}

/// Whether one text gives each value of `ty`.
fn is_scalar(program: &Program, types: &mut Interner, ty: TypeId) -> Result<bool, TypeId> {
    let forms = text_forms(program, types, ty)?;
    if forms.list.is_some() || forms.takes_none { Err(ty) } else { Ok(true) }
}

/// What `ty`, an object type whose values are made from names with texts, asks. One without properties asks nothing: a
/// handler that says no parameters has those of the type `object`.
///
/// # Errors
///
/// The type that no value can be validated against.
pub fn asked_of_texts(program: &Program, types: &mut Interner, ty: TypeId) -> Result<Asked, TypeId> {
    let own = open(types, ty);
    let is_bare = match types.get(own) {
        Type::NonPrimitive => true,
        Type::Object { properties, calls } => properties.is_empty() && calls.is_empty(),
        _ => false,
    };
    if is_bare && program.class_of_instance(own).is_none() {
        return Ok(Asked { ty: own, kind: Kind::Object(Vec::new()), refinements: Refinements::default() });
    }
    asked(program, types, ty)
}

/// The properties of `ty`, an object type whose values are made from names with texts.
///
/// # Errors
///
/// The first property with a type that no text gives, or `ty` itself when it is no object type.
pub fn text_fields(program: &Program, types: &mut Interner, ty: TypeId) -> Result<Vec<TextField>, NoText> {
    let whole = asked_of_texts(program, types, ty).map_err(|ty| NoText { name: String::new(), ty })?;
    let Kind::Object(properties) = whole.kind else { return Err(NoText { name: String::new(), ty }) };
    let field = |property: Property| match text_forms(program, types, property.ty) {
        Ok(forms) => {
            let is_optional = property.optional || forms.takes_none;
            Ok(TextField { name: property.name, is_optional, is_list: forms.list.is_some() })
        }
        Err(ty) => Err(NoText { name: property.name, ty }),
    };
    properties.into_iter().map(field).collect()
}

/// The names of the properties of `ty` that are neither optional nor `undefined`, in the order of the type. Their types
/// may be any, and a type without properties has none.
pub fn required_names(program: &Program, types: &mut Interner, ty: TypeId) -> Vec<String> {
    let mut names = Vec::new();
    for property in named_properties(program, types, ty) {
        let held = open(types, property.ty);
        let takes_none = [well_known::UNDEFINED, well_known::UNKNOWN, well_known::VOID];
        if !property.optional && !types.members(held).iter().any(|member| takes_none.contains(member)) {
            names.push(property.name);
        }
    }
    names
}

/// The properties of `ty` that a program names, of any type, in the order of the type. An intersection has those of its
/// parts, and a property of several parts has the type of the first one and is optional when it is in all of them.
pub fn named_properties(program: &Program, types: &mut Interner, ty: TypeId) -> Vec<Property> {
    let ty = open(types, ty);
    let Type::Intersection(parts) = types.get(ty).clone() else {
        let declared = types.declared_properties(ty);
        return declared.into_iter().filter(|property| !is_no_key(program, &property.name)).collect();
    };
    let mut all: Vec<Property> = Vec::new();
    for property in parts.into_iter().flat_map(|part| named_properties(program, types, part)) {
        match all.iter_mut().find(|known| known.name == property.name) {
            Some(known) => known.optional &= property.optional,
            None => all.push(property),
        }
    }
    all
}
