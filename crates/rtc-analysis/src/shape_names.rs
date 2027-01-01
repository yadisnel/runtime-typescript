//! The names of the shapes: each one says what its shape is, so a change in another part of the program leaves it as it
//! was, and all the modules that have the shape call it the same.

use std::collections::BTreeMap;

use rtc_types::intern::{Interner, Property, Signature, Type, TypeId};

use crate::model::{ClassId, Model, Node};
use crate::shapes::{CLASS_FIELD, ShapeId, Shapes};

/// The start of each name.
const PREFIX: &str = "@object.";
/// How many types inside others a description has.
const DEPTH: usize = 6;

/// Where a shape is made: the name of the module and the place in it. A shape that no code of the program makes has none.
type Maker = Option<(String, u32)>;

/// The names of the shapes, by their ids.
pub(crate) fn names(model: &Model<'_>, types: &Interner, shapes: &Shapes) -> Vec<String> {
    named(&described(model, types, shapes), digest)
}

impl Shapes {
    /// The part of the name of a shape that tells it from the others.
    #[must_use]
    pub fn key(&self, id: ShapeId) -> &str {
        self.names[id].trim_start_matches(PREFIX)
    }
}

/// A name for each of `shapes`, from its description. Two with one digest, or with one description, differ in a number
/// after it, which goes by the descriptions and then by where they are made.
fn named(shapes: &[(String, Maker)], digest: impl Fn(&str) -> u64) -> Vec<String> {
    let mut order: Vec<ShapeId> = (0..shapes.len()).collect();
    order.sort_by(|a, b| shapes[*a].cmp(&shapes[*b]));
    let mut names = vec![String::new(); shapes.len()];
    let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
    for id in order {
        let digest = digest(&shapes[id].0);
        let count = counts.entry(digest).or_default();
        *count += 1;
        let own = if *count == 1 { String::new() } else { format!(".{count}") };
        names[id] = format!("{PREFIX}{digest:016x}{own}");
    }
    names
}

/// FNV-1a.
fn digest(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// What each shape is, with where it is made: its class and type arguments, its fields in their order with how each one
/// is held and may be absent, the kinds of values of its properties and the types that are read as they were made.
fn described(model: &Model<'_>, types: &Interner, shapes: &Shapes) -> Vec<(String, Maker)> {
    let written = Written { model, types };
    let makers = makers(model, shapes);
    let mut all: Vec<(String, Maker)> = vec![(String::new(), None); shapes.shapes.len()];
    for ((_, vtable, _, kinds, as_made), &id) in &shapes.by_fields {
        let shape = &shapes.shapes[id];
        let class = shape.class.map_or_else(String::new, |class| written.class(class));
        let fields = shape
            .layout
            .fields
            .iter()
            .map(|field| format!("{}:{:?}:{:?}", written.field(&field.name), field.repr, field.absence));
        let fields = fields.collect::<Vec<_>>().join(",");
        let (args, as_made) = (written.list(&shape.args, 0), written.list(as_made, 0));
        let text = format!("{class}<{args}>{vtable}{{{fields}}}{kinds:?}[{as_made}]");
        all[id] = (text, makers.get(&id).cloned());
    }
    all
}

/// The first place that makes each shape, by the names of the modules.
fn makers(model: &Model<'_>, shapes: &Shapes) -> BTreeMap<ShapeId, (String, u32)> {
    let mut makers: BTreeMap<ShapeId, (String, u32)> = BTreeMap::new();
    let mut add = |node: &Node, id: ShapeId| {
        let place = (model.program.module(node.file).map_or_else(String::new, |module| module.name.clone()), node.lo);
        let known = makers.entry(id).or_insert_with(|| place.clone());
        if place < *known {
            *known = place;
        }
    };
    let made = shapes.literals.iter().chain(&shapes.rests).chain(&shapes.records);
    made.for_each(|((node, _), id)| add(node, *id));
    let branches = shapes.branches.iter().flat_map(|((node, _), all)| all.iter().map(move |(_, id)| (node, *id)));
    branches.for_each(|(node, id)| add(node, id));
    makers
}

/// The texts of types that say the same in any program that has them: without the numbers of the types, nor the names that
/// the messages give them.
struct Written<'m, 'p> {
    model: &'m Model<'p>,
    types: &'m Interner,
}

impl Written<'_, '_> {
    fn class(&self, class: ClassId) -> String {
        let declared = &self.model.program.classes[class];
        let module = self.model.program.module(declared.file).map_or("", |module| module.name.as_str());
        format!("{module}#{}", declared.name)
    }

    /// The name of a field. The one that points to the environment of a class, and a private one beside another of its
    /// name, have the id of a class: the name of the class goes in its place.
    fn field(&self, name: &str) -> String {
        let numbered = match name.split_once('@') {
            Some((written, id)) if written.starts_with('#') => Some((written, id)),
            _ => name.strip_prefix(CLASS_FIELD).map(|id| (CLASS_FIELD, id)),
        };
        let class = numbered.and_then(|(written, id)| Some((written, id.parse().ok()?)));
        class.map_or_else(|| name.to_owned(), |(written, class)| format!("{written}@{}", self.class(class)))
    }

    fn list(&self, types: &[TypeId], depth: usize) -> String {
        types.iter().map(|ty| self.ty(*ty, depth)).collect::<Vec<_>>().join(",")
    }

    /// The members of a union or of an intersection, in the order of their texts.
    fn sorted(&self, types: &[TypeId], depth: usize) -> String {
        let mut members: Vec<String> = types.iter().map(|ty| self.ty(*ty, depth)).collect();
        members.sort_unstable();
        members.join(",")
    }

    fn signature(&self, signature: &Signature, depth: usize) -> String {
        let params: Vec<TypeId> = signature.params.iter().map(|param| param.ty).collect();
        format!("({})=>{}", self.list(&params, depth), self.ty(signature.ret, depth))
    }

    /// A property of an object type. The one that says which class its instances are of has the id of the class, and the
    /// name of the class goes in its place.
    fn property(&self, property: &Property, depth: usize) -> String {
        if let Some(class) = self.types.class_told_by(property) {
            return format!("class {}", self.class(class as ClassId));
        }
        let optional = if property.optional { "?" } else { "" };
        format!("{}{optional}:{}", self.field(&property.name), self.ty(property.ty, depth))
    }

    fn ty(&self, id: TypeId, depth: usize) -> String {
        if depth > DEPTH {
            return "...".to_owned();
        }
        let depth = depth + 1;
        match self.types.get(id) {
            Type::Object { properties, calls } => {
                let properties = properties.iter().map(|property| self.property(property, depth));
                let calls = calls.iter().map(|call| self.signature(call, depth));
                format!("{{{}}}", properties.chain(calls).collect::<Vec<_>>().join(";"))
            }
            Type::Array { element, .. } => format!("{}[]", self.ty(*element, depth)),
            Type::Tuple { elements, shape, .. } => format!("[{}]{shape:?}", self.list(elements, depth)),
            Type::Union(members) => format!("|({})", self.sorted(members, depth)),
            Type::Intersection(parts) => format!("&({})", self.sorted(parts, depth)),
            Type::Instance { generic, args } => {
                format!("{}<{}>", self.types.generic_name(*generic), self.list(args, depth))
            }
            Type::Utility { name, args } => format!("{name}<{}>", self.list(args, depth)),
            Type::Template { texts, parts } => format!("`{texts:?}{}`", self.list(parts, depth)),
            Type::Class(class) => format!("class {}", self.class(*class as ClassId)),
            Type::EnumMember { name, value, .. } => format!("enum {name}={}", self.ty(*value, depth)),
            Type::Param(_) => "param".to_owned(),
            simple => format!("{simple:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Maker, digest, named};

    fn shape(text: &str, module: &str, at: u32) -> (String, Maker) {
        (text.to_owned(), Some((module.to_owned(), at)))
    }

    /// The names of `shapes` given in `order`, back in the order of `shapes`.
    fn in_order(shapes: &[(String, Maker)], order: [usize; 4], digest: fn(&str) -> u64) -> Vec<String> {
        let names = named(&order.map(|at| shapes[at].clone()), digest);
        let mut back = vec![String::new(); names.len()];
        for (name, at) in names.into_iter().zip(order) {
            back[at] = name;
        }
        back
    }

    #[test]
    fn the_shapes_with_one_digest_get_the_same_names_in_any_order() {
        let shapes = [shape("a", "x.ts", 4), shape("b", "x.ts", 9), shape("b", "y.ts", 1), shape("b", "x.ts", 2)];
        let expected = ["", ".3", ".4", ".2"].map(|own| format!("@object.0000000000000007{own}"));
        for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
            assert_eq!(in_order(&shapes, order, |_| 7), expected, "{order:?}");
        }
    }

    #[test]
    fn a_name_does_not_change_with_the_other_shapes() {
        let alone = named(&[shape("b", "x.ts", 9)], digest);
        let names = named(&[shape("a", "x.ts", 4), shape("c", "x.ts", 1), shape("b", "x.ts", 90)], digest);
        assert_eq!(names[2], alone[0]);
        assert_eq!(names.iter().collect::<std::collections::BTreeSet<_>>().len(), 3);
    }
}
