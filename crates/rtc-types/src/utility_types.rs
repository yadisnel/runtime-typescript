//! The utility types of the library beyond those `type_ops.rs` works out: what a function, a constructor or a promise
//! says of itself, the case of a text, and the errors of the type arguments of any of them (TS2314, TS2344).

use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, well_known};

/// What a type argument of a utility type has to fit.
#[derive(Clone, Copy)]
enum Takes {
    /// Any type.
    Anything,
    /// `string`.
    Text,
    /// `string | number | symbol`.
    Key,
    /// `keyof` the first type argument.
    KeyOfFirst,
    /// `(...args: any) => any`.
    Function,
    /// `abstract new (...args: any) => any`.
    Constructor,
}

/// The utility types, each with what its type arguments have to fit.
const UTILITIES: [(&str, &[Takes]); 23] = [
    ("Awaited", &[Takes::Anything]),
    ("Capitalize", &[Takes::Text]),
    ("ConstructorParameters", &[Takes::Constructor]),
    ("Exclude", &[Takes::Anything, Takes::Anything]),
    ("Extract", &[Takes::Anything, Takes::Anything]),
    (crate::type_ops::FLAT_ARRAY, &[Takes::Anything, Takes::Anything]),
    ("InstanceType", &[Takes::Constructor]),
    ("Lowercase", &[Takes::Text]),
    ("NoInfer", &[Takes::Anything]),
    ("NonNullable", &[Takes::Anything]),
    ("Omit", &[Takes::Anything, Takes::Key]),
    ("OmitThisParameter", &[Takes::Anything]),
    ("Parameters", &[Takes::Function]),
    ("Partial", &[Takes::Anything]),
    ("Pick", &[Takes::Anything, Takes::KeyOfFirst]),
    ("Readonly", &[Takes::Anything]),
    ("Record", &[Takes::Key, Takes::Anything]),
    ("Required", &[Takes::Anything]),
    ("ReturnType", &[Takes::Function]),
    ("ThisParameterType", &[Takes::Anything]),
    ("ThisType", &[Takes::Anything]),
    ("Uncapitalize", &[Takes::Text]),
    ("Uppercase", &[Takes::Text]),
];

/// Whether the library names a utility type `name`.
pub(crate) fn is_utility_name(name: &str) -> bool {
    UTILITIES.iter().any(|(utility, _)| *utility == name)
}

impl Checker {
    /// A utility type written with the type arguments `args`, each at its place in `spans`: TS2314 when their number
    /// does not fit and TS2344 for one that breaks its constraint.
    pub(crate) fn written_utility(&mut self, name: &str, args: &[TypeId], spans: &[Span], at: Span) -> TypeId {
        let takes = UTILITIES.iter().find(|(utility, _)| *utility == name).map_or(&[][..], |(_, takes)| takes);
        if args.len() != takes.len() {
            let message = format!("Generic type '{name}' requires {} type argument(s).", takes.len());
            self.report_official(2314, at, message);
            return well_known::ERROR;
        }
        for ((arg, takes), span) in args.iter().zip(takes).zip(spans) {
            let Some(constraint) = self.taken_constraint(*takes, args[0]) else { continue };
            if !self.assignable(*arg, constraint) {
                let (shown, wanted) = (self.types.display(*arg), self.types.display(constraint));
                let message = format!("Type '{shown}' does not satisfy the constraint '{wanted}'.");
                self.report_numbered(codes::NOT_ASSIGNABLE, 2344, *span, message);
            }
        }
        self.utility(name, args)
    }

    fn taken_constraint(&mut self, takes: Takes, first: TypeId) -> Option<TypeId> {
        let any = || Parameter { name: "args".to_owned(), ty: well_known::ERROR, optional: false, rest: true };
        match takes {
            Takes::Anything => None,
            Takes::Text => Some(well_known::STRING),
            Takes::Key => Some(self.types.union(&[well_known::STRING, well_known::NUMBER, well_known::SYMBOL])),
            Takes::KeyOfFirst => Some(self.keyof(first)),
            Takes::Function => {
                let signature = Signature::new(vec![any()], well_known::ERROR);
                Some(self.types.object(Vec::new(), vec![signature]))
            }
            Takes::Constructor => {
                Some(self.construct_object(vec![Signature::new(vec![any()], well_known::ERROR)], true))
            }
        }
    }

    /// A utility type of one argument whose result each member of a union gives apart.
    pub(crate) fn distributed_utility(&mut self, name: &str, ty: TypeId) -> TypeId {
        let members = self.types.members(ty);
        let results: Vec<TypeId> = members.into_iter().map(|member| self.utility_of_member(name, member)).collect();
        self.types.union(&results)
    }

    fn utility_of_member(&mut self, name: &str, ty: TypeId) -> TypeId {
        match name {
            "Awaited" => self.awaited(ty),
            "Capitalize" | "Lowercase" | "Uncapitalize" | "Uppercase" => match self.types.get(ty).clone() {
                Type::StringLiteral(text) => self.types.intern(Type::StringLiteral(recased(name, &text))),
                _ => ty,
            },
            "ReturnType" => self.last_call(ty).map_or(well_known::ERROR, |s| s.ret),
            "Parameters" => self.last_call(ty).map_or(well_known::ERROR, |s| self.parameters_tuple(&s)),
            "InstanceType" => self.last_construct(ty).map_or(well_known::ERROR, |s| s.ret),
            "ConstructorParameters" => self.last_construct(ty).map_or(well_known::ERROR, |s| self.parameters_tuple(&s)),
            "ThisParameterType" => self.last_call(ty).and_then(|s| s.this).unwrap_or(well_known::UNKNOWN),
            "OmitThisParameter" => match self.last_call(ty) {
                Some(signature) if signature.this.is_some() => {
                    self.types.object(Vec::new(), vec![Signature { this: None, ..signature }])
                }
                _ => ty,
            },
            _ => ty,
        }
    }

    fn parameters_tuple(&mut self, signature: &Signature) -> TypeId {
        let signature = self.types.spread_params(signature);
        self.types.tuple_of_params(&signature.params)
    }

    /// The call signature a conditional type infers from: the last one of an overloaded function.
    fn last_call(&mut self, function: TypeId) -> Option<Signature> {
        let function = self.types.expand(function);
        match self.types.get(function) {
            Type::Object { calls, .. } => calls.last().cloned(),
            _ => None,
        }
    }

    fn last_construct(&mut self, constructor: TypeId) -> Option<Signature> {
        if let Type::Class(id) = self.types.get(constructor) {
            let class = &self.classes[*id as usize];
            return class.constructs().pop().map(|last| Signature { ret: class.instance, ..last });
        }
        let signatures = self.construct_signatures(constructor)?;
        self.last_call(signatures)
    }

    /// `Record` of keys that are not literals: an index signature for `string` and one for `number`.
    pub(crate) fn record(&mut self, keys: TypeId, value: TypeId) -> TypeId {
        let mut properties: Vec<Property> =
            self.literal_keys(keys).into_iter().map(|name| Property::new(name, value)).collect();
        for key in self.types.members(keys) {
            match key {
                well_known::STRING => properties.push(Property::new(crate::intern::STRING_INDEX_KEY, value)),
                well_known::NUMBER => properties.push(Property::new(crate::intern::NUMBER_INDEX_KEY, value)),
                _ => {}
            }
        }
        self.types.object(properties, Vec::new())
    }
}

/// `text` as the utility type `name` writes it.
fn recased(name: &str, text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next();
    match (name, first) {
        ("Uppercase", _) => text.to_uppercase(),
        ("Lowercase", _) => text.to_lowercase(),
        ("Capitalize", Some(first)) => first.to_uppercase().chain(letters).collect(),
        ("Uncapitalize", Some(first)) => first.to_lowercase().chain(letters).collect(),
        _ => String::new(),
    }
}
