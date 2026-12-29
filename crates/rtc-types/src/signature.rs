//! The text of a type that says what its values are, whatever its names are and in whatever order they were declared: two
//! builds of a function that did not change give the same one (D-013).

use std::collections::HashMap;

use crate::binder::Checker;
use crate::intern::{Property, Type, TypeId};

pub(crate) struct Signatures<'c> {
    checker: &'c mut Checker,
    /// The objects around the type that is being written: one inside itself is its distance to them.
    around: Vec<TypeId>,
    /// The generic type of each interface of the library, by its name.
    interfaces: HashMap<String, u32>,
}

impl<'c> Signatures<'c> {
    pub fn new(checker: &'c mut Checker) -> Self {
        let interfaces = crate::interfaces_of(checker, crate::lang_classes::interfaces());
        Self { checker, around: Vec::new(), interfaces }
    }

    /// The texts of `types`, one in each line.
    pub fn of(&mut self, types: &[TypeId]) -> String {
        let texts: Vec<String> = types.iter().map(|ty| self.text(*ty)).collect();
        texts.join("\n")
    }

    fn text(&mut self, ty: TypeId) -> String {
        let object = self.checker.types.expand(ty);
        if let Some(name) = self.name_of(ty, object) {
            return name;
        }
        if let Some(depth) = self.around.iter().rev().position(|outer| *outer == object) {
            return format!("^{depth}");
        }
        self.around.push(object);
        let text = self.inside(object);
        self.around.pop();
        text
    }

    /// The name of a class of the program or of an interface of the library, whose members are not data.
    fn name_of(&mut self, ty: TypeId, object: TypeId) -> Option<String> {
        let types = &self.checker.types;
        if let Some(class) = types.class_place(object).and_then(|place| self.checker.classes.get(place)) {
            return Some(format!("class {}", class.name));
        }
        let found = [ty, object].iter().find_map(|ty| types.interface_among(&self.interfaces, *ty));
        let (name, arguments) = found.map(|(name, arguments)| (name.to_owned(), arguments))?;
        let arguments: Vec<String> = arguments.iter().map(|argument| self.text(*argument)).collect();
        Some(format!("{name}<{}>", arguments.join(", ")))
    }

    fn inside(&mut self, ty: TypeId) -> String {
        match self.checker.types.get(ty).clone() {
            Type::Object { properties, calls } if calls.is_empty() => self.properties(&properties),
            Type::Object { .. } => "function".to_owned(),
            Type::Array { element, .. } => format!("{}[]", self.text(element)),
            Type::Tuple { elements, shape, .. } => {
                let elements: Vec<String> = elements.iter().map(|element| self.text(*element)).collect();
                format!("[{}] {shape:?}", elements.join(", "))
            }
            Type::Union(members) => self.sorted(&members, " | "),
            Type::Intersection(members) => self.sorted(&members, " & "),
            Type::EnumMember { value, .. } => self.text(value),
            _ => self.checker.types.display(ty),
        }
    }

    /// The members of a union are in the order in which the checker met them.
    fn sorted(&mut self, members: &[TypeId], between: &str) -> String {
        let mut texts: Vec<String> = members.iter().map(|member| self.text(*member)).collect();
        texts.sort_unstable();
        texts.dedup();
        format!("({})", texts.join(between))
    }

    fn properties(&mut self, properties: &[Property]) -> String {
        let mut texts: Vec<String> = Vec::new();
        for Property { name, ty, optional, .. } in properties {
            let mark = if *optional { "?" } else { "" };
            texts.push(format!("{name:?}{mark}: {}", self.text(*ty)));
        }
        texts.sort_unstable();
        format!("{{ {} }}", texts.join("; "))
    }
}
