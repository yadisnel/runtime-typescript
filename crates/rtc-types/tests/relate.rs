//! Assignability, relation by relation, on types built directly: what the official compiler
//! accepts where a value of one type meets another.

use rtc_types::intern::{Access, Interner, Parameter, Property, Signature, Type, TypeId, well_known};
use rtc_types::relate::Relations;
use rtc_types::tuples::TupleShape;

fn fits(types: &mut Interner, source: TypeId, target: TypeId) -> bool {
    Relations::default().assignable(types, source, target)
}

fn object(types: &mut Interner, properties: Vec<Property>) -> TypeId {
    types.intern(Type::Object { properties, calls: Vec::new() })
}

fn function(types: &mut Interner, params: &[(TypeId, bool)], ret: TypeId) -> TypeId {
    let params = params
        .iter()
        .enumerate()
        .map(|(i, (ty, optional))| Parameter { name: format!("p{i}"), ty: *ty, optional: *optional, rest: false })
        .collect();
    types.intern(Type::Object {
        properties: Vec::new(),
        calls: vec![Signature {
            params,
            ret,
            type_params: Vec::new(),
            predicate: None,
            method: false,
            this: None,
            is_fresh: false,
        }],
    })
}

#[test]
fn primitives_literals_and_the_special_types() {
    let mut types = Interner::default();
    let one = types.intern(Type::NumberLiteral(1.0_f64.to_bits()));
    let text = types.intern(Type::StringLiteral("a".to_owned()));
    assert!(fits(&mut types, one, well_known::NUMBER));
    assert!(fits(&mut types, text, well_known::STRING));
    assert!(fits(&mut types, well_known::TRUE, well_known::BOOLEAN));
    assert!(fits(&mut types, well_known::UNDEFINED, well_known::VOID));
    assert!(fits(&mut types, well_known::NEVER, well_known::STRING));
    assert!(fits(&mut types, well_known::ERROR, well_known::STRING));
    assert!(fits(&mut types, well_known::STRING, well_known::UNKNOWN));
    assert!(fits(&mut types, well_known::STRING, well_known::ERROR));
    assert!(!fits(&mut types, well_known::NUMBER, one));
    assert!(!fits(&mut types, well_known::STRING, well_known::NUMBER));
    assert!(!fits(&mut types, well_known::NULL, well_known::STRING));
}

#[test]
fn unions_on_each_side() {
    let mut types = Interner::default();
    let either = types.union(&[well_known::STRING, well_known::NUMBER]);
    assert!(fits(&mut types, well_known::STRING, either));
    assert!(!fits(&mut types, either, well_known::STRING));
    let wider = types.union(&[well_known::STRING, well_known::NUMBER, well_known::BOOLEAN]);
    assert!(fits(&mut types, either, wider));
}

#[test]
fn enum_members_fit_their_values_and_numeric_enums_take_numbers() {
    let mut types = Interner::default();
    let zero = types.intern(Type::NumberLiteral(0.0_f64.to_bits()));
    let letter_r = types.intern(Type::StringLiteral("r".to_owned()));
    let red = types.intern(Type::EnumMember { enum_id: 0, name: "Red".to_owned(), value: zero });
    let mode = types.intern(Type::EnumMember { enum_id: 1, name: "Read".to_owned(), value: letter_r });
    assert!(fits(&mut types, red, well_known::NUMBER));
    assert!(fits(&mut types, mode, well_known::STRING));
    assert!(fits(&mut types, well_known::NUMBER, red));
    assert!(fits(&mut types, zero, red));
    let other = types.intern(Type::NumberLiteral(7.0_f64.to_bits()));
    assert!(!fits(&mut types, other, red));
    assert!(!fits(&mut types, well_known::NUMBER, mode));
    assert!(!fits(&mut types, letter_r, mode));
    let write = types.intern(Type::StringLiteral("w".to_owned()));
    let other_mode = types.intern(Type::EnumMember { enum_id: 1, name: "Write".to_owned(), value: write });
    let modes = types.union(&[mode, other_mode]);
    assert!(fits(&mut types, other_mode, modes), "a string member fits the union of its enum");
    let either = types.union(&[well_known::NUMBER, well_known::BOOLEAN]);
    assert!(!fits(&mut types, mode, either));
    assert!(fits(&mut types, red, either), "or a union with a member that takes its value");
}

#[test]
fn type_parameters_fit_through_their_constraint() {
    let mut types = Interner::default();
    let free = types.intern(Type::Param(0));
    let bounded = types.intern(Type::Param(1));
    types.set_constraint(1, well_known::STRING);
    assert!(fits(&mut types, bounded, well_known::STRING));
    assert!(fits(&mut types, free, well_known::UNKNOWN));
    assert!(!fits(&mut types, free, well_known::STRING));
    assert!(!fits(&mut types, well_known::STRING, bounded));
    assert!(fits(&mut types, bounded, bounded));
}

#[test]
fn primitives_arrays_and_tuples_fit_objects_through_their_apparent_members() {
    let mut types = Interner::default();
    let with_length = object(&mut types, vec![Property::new("length", well_known::NUMBER)]);
    let text_length = object(&mut types, vec![Property::new("length", well_known::STRING)]);
    let with_fixed = object(&mut types, vec![Property::new("toFixed", well_known::UNKNOWN)]);
    let with_push = object(&mut types, vec![Property::new("push", well_known::UNKNOWN)]);
    let with_missing = object(&mut types, vec![Property::new("missing", well_known::UNKNOWN)]);
    let maybe_missing =
        object(&mut types, vec![Property { optional: true, ..Property::new("missing", well_known::UNKNOWN) }]);
    let list = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    let frozen = types.intern(Type::Array { element: well_known::NUMBER, readonly: true });
    let pair = types.tuple(vec![well_known::NUMBER, well_known::STRING], false, TupleShape::default());
    let one = types.intern(Type::NumberLiteral(1.0_f64.to_bits()));
    assert!(fits(&mut types, well_known::STRING, with_length));
    assert!(!fits(&mut types, well_known::STRING, text_length));
    assert!(fits(&mut types, one, with_fixed));
    assert!(!fits(&mut types, well_known::NUMBER, with_length));
    assert!(fits(&mut types, list, with_push));
    assert!(fits(&mut types, pair, with_length));
    assert!(!fits(&mut types, frozen, with_push));
    assert!(!fits(&mut types, well_known::STRING, with_missing));
    // An object whose properties are all optional takes a value with one of them at least (TS2559).
    let maybe_length =
        object(&mut types, vec![Property { optional: true, ..Property::new("length", well_known::NUMBER) }]);
    assert!(!fits(&mut types, well_known::STRING, maybe_missing));
    assert!(fits(&mut types, well_known::STRING, maybe_length));
    assert!(!fits(&mut types, one, maybe_length));
    let callable = function(&mut types, &[], well_known::VOID);
    assert!(!fits(&mut types, well_known::STRING, callable));
}

#[test]
fn objects_relate_by_properties_with_their_modifiers_and_access() {
    let mut types = Interner::default();
    let point =
        object(&mut types, vec![Property::new("x", well_known::NUMBER), Property::new("y", well_known::NUMBER)]);
    let x_only = object(&mut types, vec![Property::new("x", well_known::NUMBER)]);
    let x_maybe = object(&mut types, vec![Property { optional: true, ..Property::new("x", well_known::NUMBER) }]);
    let private_x =
        object(&mut types, vec![Property { access: Access::Private(0), ..Property::new("x", well_known::NUMBER) }]);
    let other_private =
        object(&mut types, vec![Property { access: Access::Private(1), ..Property::new("x", well_known::NUMBER) }]);
    let empty = object(&mut types, Vec::new());
    assert!(fits(&mut types, point, x_only));
    assert!(!fits(&mut types, x_only, point));
    assert!(fits(&mut types, empty, x_maybe));
    assert!(!fits(&mut types, x_maybe, x_only));
    assert!(fits(&mut types, x_only, x_maybe));
    assert!(!fits(&mut types, x_only, private_x));
    assert!(!fits(&mut types, private_x, other_private));
    assert!(fits(&mut types, private_x, private_x));
}

#[test]
fn functions_relate_by_arity_parameters_and_result() {
    let mut types = Interner::default();
    let either = types.union(&[well_known::STRING, well_known::NUMBER]);
    let takes_string = function(&mut types, &[(well_known::STRING, false)], well_known::NUMBER);
    let takes_either = function(&mut types, &[(either, false)], well_known::NUMBER);
    let takes_two =
        function(&mut types, &[(well_known::STRING, false), (well_known::STRING, false)], well_known::NUMBER);
    let takes_none = function(&mut types, &[], well_known::NUMBER);
    let returns_void = function(&mut types, &[(well_known::STRING, false)], well_known::VOID);
    let returns_string = function(&mut types, &[(well_known::STRING, false)], well_known::STRING);
    assert!(fits(&mut types, takes_either, takes_string), "a wider parameter fits");
    assert!(!fits(&mut types, takes_string, takes_either), "a narrower parameter does not");
    assert!(fits(&mut types, takes_none, takes_string), "fewer parameters fit");
    assert!(!fits(&mut types, takes_two, takes_string), "more required parameters do not");
    assert!(fits(&mut types, returns_string, returns_void), "any result fits void");
    assert!(!fits(&mut types, returns_string, takes_string));
    let plain = object(&mut types, Vec::new());
    assert!(!fits(&mut types, plain, takes_string));
}

#[test]
fn arrays_and_tuples_with_their_readonly_marks() {
    let mut types = Interner::default();
    let list = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    let frozen = types.intern(Type::Array { element: well_known::NUMBER, readonly: true });
    let texts = types.intern(Type::Array { element: well_known::STRING, readonly: false });
    let pair = types.tuple(vec![well_known::NUMBER, well_known::NUMBER], false, TupleShape::default());
    let frozen_pair = types.tuple(vec![well_known::NUMBER, well_known::NUMBER], true, TupleShape::default());
    let single = types.tuple(vec![well_known::NUMBER], false, TupleShape::default());
    assert!(fits(&mut types, list, frozen));
    assert!(!fits(&mut types, frozen, list));
    assert!(!fits(&mut types, texts, list));
    assert!(fits(&mut types, pair, list));
    assert!(!fits(&mut types, frozen_pair, list));
    assert!(fits(&mut types, pair, frozen_pair));
    assert!(!fits(&mut types, frozen_pair, pair));
    assert!(!fits(&mut types, single, pair));
    assert!(!fits(&mut types, list, pair));
}

#[test]
fn class_values_are_each_their_own() {
    let mut types = Interner::default();
    let first = types.intern(Type::Class(0));
    let second = types.intern(Type::Class(1));
    assert!(fits(&mut types, first, first));
    assert!(!fits(&mut types, first, second));
}

#[test]
fn instances_of_a_generic_relate_by_their_arguments_or_their_expansion() {
    let mut types = Interner::default();
    let param = types.intern(Type::Param(0));
    let generic = types.new_generic("Box", vec![0]);
    let body = object(&mut types, vec![Property::new("value", param)]);
    types.set_generic_body(generic, body);
    let box_one = types.intern(Type::NumberLiteral(1.0_f64.to_bits()));
    let numbers = types.intern(Type::Instance { generic, args: vec![well_known::NUMBER] });
    let ones = types.intern(Type::Instance { generic, args: vec![box_one] });
    let texts = types.intern(Type::Instance { generic, args: vec![well_known::STRING] });
    let plain = object(&mut types, vec![Property::new("value", well_known::NUMBER)]);
    assert!(fits(&mut types, ones, numbers), "by the arguments");
    assert!(!fits(&mut types, texts, numbers), "neither by the arguments nor by the expansion");
    assert!(fits(&mut types, numbers, plain), "by the expansion of the source");
    assert!(fits(&mut types, plain, numbers), "by the expansion of the target");
    let invalid = types.new_generic("Loop", vec![]);
    let looping = types.intern(Type::Instance { generic: invalid, args: Vec::new() });
    types.set_generic_body(invalid, looping);
    assert!(fits(&mut types, looping, well_known::STRING), "an alias of itself expands to the error type");
}

#[test]
fn an_expanded_generic_still_relates_by_its_arguments() {
    let mut types = Interner::default();
    let param = types.intern(Type::Param(0));
    // `interface List<T> { add(item: T): void; first: T }`: the method takes its parameter either way.
    let generic = types.new_generic("List", vec![0]);
    let item = Parameter { name: "item".to_owned(), ty: param, optional: false, rest: false };
    let add = types.intern(Type::Object {
        properties: Vec::new(),
        calls: vec![Signature { method: true, ..Signature::new(vec![item], well_known::VOID) }],
    });
    let body = object(&mut types, vec![Property::new("add", add), Property::new("first", param)]);
    types.set_generic_body(generic, body);
    let short = function(&mut types, &[], well_known::STRING);
    let long = function(&mut types, &[(well_known::NUMBER, false)], well_known::STRING);
    let [shorts, longs] = [short, long].map(|ty| {
        let instance = types.intern(Type::Instance { generic, args: vec![ty] });
        types.expand(instance)
    });
    assert!(matches!(types.get(shorts), Type::Object { .. }), "expanded");
    assert!(fits(&mut types, shorts, longs), "a function of fewer parameters fits");
    assert!(!fits(&mut types, longs, shorts), "the property holds what the argument says");
}

#[test]
fn a_generic_nested_without_end_is_taken_as_related_past_its_depth() {
    let mut types = Interner::default();
    let param = types.intern(Type::Param(0));
    let generic = types.new_generic("Deep", vec![0]);
    let inner = types.intern(Type::Instance { generic, args: vec![param] });
    let wrapped = types.intern(Type::Array { element: inner, readonly: false });
    let next = types.intern(Type::Instance { generic, args: vec![wrapped] });
    let body = object(&mut types, vec![Property::new("next", next)]);
    types.set_generic_body(generic, body);
    let numbers = types.intern(Type::Instance { generic, args: vec![well_known::NUMBER] });
    let texts = types.intern(Type::Instance { generic, args: vec![well_known::STRING] });
    let shape = object(&mut types, vec![Property::new("next", texts)]);
    assert!(fits(&mut types, numbers, shape));
}

#[test]
fn a_rest_parameter_of_the_target_passes_its_elements() {
    let mut types = Interner::default();
    let pair = types.tuple(vec![well_known::NUMBER, well_known::STRING], false, TupleShape::default());
    let numbers = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    let rest_of = |types: &mut Interner, rest: TypeId| {
        let params = vec![Parameter { name: "args".to_owned(), ty: rest, optional: false, rest: true }];
        types.intern(Type::Object {
            properties: Vec::new(),
            calls: vec![Signature {
                params,
                ret: well_known::VOID,
                type_params: Vec::new(),
                predicate: None,
                method: false,
                this: None,
                is_fresh: false,
            }],
        })
    };
    let takes_pair = rest_of(&mut types, pair);
    let takes_numbers = rest_of(&mut types, numbers);
    let number_then_string =
        function(&mut types, &[(well_known::NUMBER, false), (well_known::STRING, false)], well_known::VOID);
    let string_then_number =
        function(&mut types, &[(well_known::STRING, false), (well_known::NUMBER, false)], well_known::VOID);
    let one_number = function(&mut types, &[(well_known::NUMBER, false)], well_known::VOID);
    let one_string = function(&mut types, &[(well_known::STRING, false)], well_known::VOID);
    assert!(fits(&mut types, number_then_string, takes_pair), "each parameter meets its element of the tuple");
    assert!(!fits(&mut types, string_then_number, takes_pair));
    assert!(fits(&mut types, one_number, takes_numbers), "each parameter meets the array's element");
    assert!(!fits(&mut types, one_string, takes_numbers));
    assert!(fits(&mut types, takes_numbers, takes_numbers), "two rest parameters relate as arrays");
    assert!(!fits(&mut types, takes_pair, takes_numbers));
}

#[test]
fn edge_relations_of_tuples_instances_and_members() {
    let mut types = Interner::default();
    let frozen_pair = types.tuple(vec![well_known::NUMBER], true, TupleShape::default());
    let list = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    let frozen_list = types.intern(Type::Array { element: well_known::NUMBER, readonly: true });
    assert!(!fits(&mut types, frozen_pair, list), "a readonly tuple is not a mutable array");
    assert!(fits(&mut types, frozen_pair, frozen_list));

    let param = types.intern(Type::Param(0));
    let either = types.union(&[well_known::STRING, well_known::NUMBER]);
    assert!(!fits(&mut types, param, either), "no member takes an unconstrained parameter");

    let first = types.new_generic("First", vec![1]);
    let second = types.new_generic("Second", vec![2]);
    let (p1, p2) = (types.intern(Type::Param(1)), types.intern(Type::Param(2)));
    let first_body = object(&mut types, vec![Property::new("a", p1)]);
    let second_body = object(&mut types, vec![Property::new("b", p2)]);
    types.set_generic_body(first, first_body);
    types.set_generic_body(second, second_body);
    let one = types.intern(Type::Instance { generic: first, args: vec![well_known::NUMBER] });
    let two = types.intern(Type::Instance { generic: second, args: vec![well_known::NUMBER] });
    let short = types.intern(Type::Instance { generic: first, args: Vec::new() });
    assert!(!fits(&mut types, one, two), "instances of two generics relate by their expansions");
    assert!(
        !fits(&mut types, one, short),
        "without its argument the expansion keeps a parameter, which takes nothing else"
    );

    let private_a = Property { access: Access::Private(7), ..Property::new("secret", well_known::NUMBER) };
    let with_extra = object(&mut types, vec![private_a.clone(), Property::new("extra", well_known::STRING)]);
    let plain_private = object(&mut types, vec![private_a]);
    assert!(fits(&mut types, with_extra, plain_private), "the same private member of the same class fits");

    let maybe = Property { optional: true, ..Property::new("m", well_known::NUMBER) };
    let maybe_a = object(&mut types, vec![maybe.clone(), Property::new("a", well_known::NUMBER)]);
    let maybe_only = object(&mut types, vec![maybe]);
    assert!(fits(&mut types, maybe_a, maybe_only), "optional fits optional");
}

#[test]
fn a_generic_nested_past_the_limit_is_related() {
    let mut types = Interner::default();
    let param = types.intern(Type::Param(3));
    let generic = types.new_generic("Grow", vec![3]);
    let wrapped = types.intern(Type::Array { element: param, readonly: false });
    let next = types.intern(Type::Instance { generic, args: vec![wrapped] });
    let body = object(&mut types, vec![Property::new("next", next)]);
    types.set_generic_body(generic, body);
    let numbers = types.intern(Type::Instance { generic, args: vec![well_known::NUMBER] });
    let strings = types.intern(Type::Instance { generic, args: vec![well_known::STRING] });
    assert!(fits(&mut types, numbers, strings), "past three levels the official compiler takes them as related");
}
