//! What the browser has to know of the inputs and the outputs of the server functions: `rtc-client` makes its code of it,
//! so that both sides agree on what each type is in JSON.

use std::collections::HashMap;

use super::code::every_pair;
use super::{OBJECT, Refused, Shape, Shapes, is_brand, is_told};
use crate::binder::Checker;
use crate::intern::{Property, TypeId, well_known};

/// How the values of a type go through the network (`contracts/wire.md`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WireForm {
    /// JSON has them as they are.
    #[default]
    Same,
    /// Those of a type without parts that JSON does not have, by its name: `i64`, `Date`.
    Scalar(&'static str),
    /// The form at this place of [`ServerFunctions::forms`](crate::ir::ServerFunctions::forms).
    At(usize),
    /// A list whose elements change.
    List(Box<WirePart>),
    /// A list with an element of each type.
    Tuple(Vec<WirePart>),
    /// The keys and the values of a map, or the values of a set.
    Collection(Vec<WirePart>),
    /// The properties that change.
    Object(Vec<(String, WirePart)>),
    /// A value of one of several types.
    Union {
        /// Whether its JSON says which one it is; else it goes after the place of its type.
        is_alone: bool,
        /// In the order in which a program can ask which one it is.
        members: Vec<WireMember>,
    },
}

/// A value inside another one, or a whole one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WirePart {
    /// That of what is not `undefined`.
    pub form: WireForm,
    /// Whether it may be `undefined`.
    pub may_miss: bool,
    /// Whether `null` is one of its values.
    pub has_null: bool,
}

/// A type of a union.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireMember {
    /// Its place in the union.
    pub place: usize,
    /// What `typeof` says of its values, the name of their class, `list`, `null`, or the text of a literal.
    pub kind: String,
    /// The property that tells an object from those of the other types, with the texts of its literals.
    pub mark: Option<(String, Vec<String>)>,
    /// How its values go.
    pub form: WireForm,
}

/// Finds the forms of the types of a program.
pub(crate) struct Former<'c> {
    shapes: Shapes<'c>,
    places: HashMap<TypeId, usize>,
    forms: Vec<WireForm>,
}

impl<'c> Former<'c> {
    pub fn new(checker: &'c mut Checker) -> Self {
        Self { shapes: Shapes::new(checker), places: HashMap::new(), forms: Vec::new() }
    }

    /// The forms that the others name by their place.
    pub fn finish(self) -> Vec<WireForm> {
        self.forms
    }

    /// The form of a value of type `ty`.
    ///
    /// # Errors
    ///
    /// The type that has none.
    pub fn part(&mut self, ty: TypeId) -> Result<WirePart, Refused> {
        let (rest, may_miss) = self.shapes.without_undefined(ty);
        let Some(rest) = rest else { return Ok(WirePart { may_miss, ..WirePart::default() }) };
        Ok(WirePart { form: self.form(rest)?, may_miss, has_null: self.shapes.has_null(rest) })
    }

    fn form(&mut self, ty: TypeId) -> Result<WireForm, Refused> {
        let shape = self.shapes.of(ty)?;
        match shape {
            Shape::Scalar(scalar) => return Ok(WireForm::Scalar(scalar.name)),
            Shape::Branded { base, .. } => return self.form(base),
            _ if self.shapes.is_plain(ty, &mut Vec::new())? => return Ok(WireForm::Same),
            _ => {}
        }
        let object = self.shapes.expanded(ty);
        if let Some(place) = self.places.get(&object) {
            return Ok(WireForm::At(*place));
        }
        // A type that has itself inside finds its place here.
        let place = self.forms.len();
        self.places.insert(object, place);
        self.forms.push(WireForm::Same);
        self.forms[place] = self.compound(shape)?;
        Ok(WireForm::At(place))
    }

    fn compound(&mut self, shape: Shape) -> Result<WireForm, Refused> {
        Ok(match shape {
            Shape::List(element) => WireForm::List(Box::new(self.part(element)?)),
            Shape::Tuple(elements) => WireForm::Tuple(self.parts(&elements)?),
            Shape::Collection { parts, .. } => WireForm::Collection(self.parts(&parts)?),
            Shape::Object(properties) => WireForm::Object(self.properties(&properties)?),
            Shape::Union(members) => self.union(&members)?,
            Shape::Plain { .. } | Shape::Scalar(_) | Shape::Branded { .. } => WireForm::Same,
        })
    }

    fn parts(&mut self, types: &[TypeId]) -> Result<Vec<WirePart>, Refused> {
        types.iter().map(|ty| self.part(*ty)).collect()
    }

    fn properties(&mut self, properties: &[Property]) -> Result<Vec<(String, WirePart)>, Refused> {
        let mut changed = Vec::new();
        for property in properties.iter().filter(|property| !is_brand(property)) {
            let part = self.part(property.ty)?;
            if part.form != WireForm::Same {
                let may_miss = part.may_miss || property.optional;
                changed.push((property.name.clone(), WirePart { may_miss, ..part }));
            }
        }
        Ok(changed)
    }

    fn union(&mut self, types: &[TypeId]) -> Result<WireForm, Refused> {
        let types: Vec<TypeId> = types.iter().copied().filter(|one| *one != well_known::UNDEFINED).collect();
        let mut told = Vec::new();
        let mut members = Vec::new();
        for (place, ty) in types.iter().enumerate() {
            told.push((self.shapes.kinds(*ty)?, self.shapes.is_plain(*ty, &mut Vec::new())?));
            members.push(WireMember { place, kind: self.shapes.kind(*ty)?, mark: None, form: self.form(*ty)? });
        }
        let objects: Vec<usize> = (0..types.len()).filter(|at| told[*at].0 == OBJECT).collect();
        let marks = if objects.len() < 2 {
            None
        } else {
            self.shapes.discriminant(&objects.iter().map(|at| types[*at]).collect::<Vec<_>>())
        };
        let has_marks = objects.len() < 2 || marks.is_some();
        if let Some((name, values)) = marks {
            for (object, values) in objects.iter().zip(values) {
                members[*object].mark = Some((name.clone(), values));
            }
        }
        let is_alone = every_pair(&told, |one, other| is_told(*one, *other, has_marks));
        members.sort_by_key(|member| super::code::order(&member.kind));
        Ok(WireForm::Union { is_alone, members })
    }
}
