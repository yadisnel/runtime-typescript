//! The type operators and the utility types over a type parameter, worked out once an instantiation gives it a type
//! (007 FR-001, 008 FR-007).

use rtc_types::intern::{
    Interner, NUMBER_INDEX_KEY, Parameter, Property, STRING_INDEX_KEY, Signature, Type, TypeId, well_known,
};
use rtc_types::tuples::TupleShape;

/// The type parameter of these tests.
const PARAM: u32 = 0;

fn text(types: &mut Interner, value: &str) -> TypeId {
    types.intern(Type::StringLiteral(value.to_owned()))
}

/// `{ id: number; name?: string }`.
fn user(types: &mut Interner) -> TypeId {
    let name = Property { optional: true, ..Property::new("name", well_known::STRING) };
    types.object(vec![Property::new("id", well_known::NUMBER), name], Vec::new())
}

fn function(types: &mut Interner, this: Option<TypeId>) -> TypeId {
    let param = Parameter { name: "n".to_owned(), ty: well_known::NUMBER, optional: false, rest: false };
    let signature = Signature { this, ..Signature::new(vec![param], well_known::STRING) };
    types.object(Vec::new(), vec![signature])
}

/// What the utility type `name` of a type parameter and `rest` is when the parameter is `given`.
fn shown(types: &mut Interner, name: &str, given: TypeId, rest: &[TypeId]) -> String {
    let param = types.intern(Type::Param(PARAM));
    let args = [param].into_iter().chain(rest.iter().copied()).collect();
    let waiting = types.intern(Type::Utility { name: name.to_owned(), args });
    assert_eq!(types.worked_out(waiting), waiting, "`{name}` waits for its type parameter");
    let instance = types.substitute(waiting, &[(PARAM, given)]);
    let known = types.worked_out(instance);
    types.display(known)
}

#[test]
fn properties_are_read_by_their_keys() {
    let types = &mut Interner::default();
    let user = user(types);
    let (id, name, other) = (text(types, "id"), text(types, "name"), text(types, "other"));
    let both = types.union(&[id, name]);
    assert_eq!(shown(types, "[]", user, &[id]), "number");
    assert_eq!(shown(types, "[]", user, &[name]), "string | undefined");
    assert_eq!(shown(types, "[]", user, &[both]), "string | number | undefined");
    assert!(shown(types, "[]", user, &[other]).contains("other"), "a key the object has not stays unknown");
    assert!(shown(types, "[]", well_known::NUMBER, &[id]).contains("id"));

    let array = types.intern(Type::Array { element: well_known::STRING, readonly: false });
    assert_eq!(shown(types, "[]", array, &[well_known::NUMBER]), "string");
    let elements = vec![well_known::STRING, well_known::BOOLEAN];
    let tuple = types.intern(Type::Tuple { elements, readonly: false, shape: TupleShape::default() });
    let (second, third) = (text(types, "1"), text(types, "2"));
    assert_eq!(shown(types, "[]", tuple, &[second]), "boolean");
    assert_eq!(shown(types, "[]", tuple, &[well_known::NUMBER]), "string | boolean");
    assert!(shown(types, "[]", tuple, &[third]).contains('2'));

    let by_name = types.object(vec![Property::new(STRING_INDEX_KEY, well_known::BOOLEAN)], Vec::new());
    assert_eq!(shown(types, "[]", by_name, &[other]), "boolean");
    let by_number = types.object(vec![Property::new(NUMBER_INDEX_KEY, well_known::STRING)], Vec::new());
    assert_eq!(shown(types, "[]", by_number, &[well_known::NUMBER]), "string");
    assert_eq!(shown(types, "keyof", user, &[]), "\"id\" | \"name\"");
    assert_eq!(shown(types, "keyof", by_name, &[]), "string | number");
    assert_eq!(shown(types, "keyof", by_number, &[]), "number");
}

#[test]
fn objects_and_unions_are_changed() {
    let types = &mut Interner::default();
    let user = user(types);
    let id = text(types, "id");
    let maybe = types.union(&[well_known::STRING, well_known::NULL, well_known::UNDEFINED]);
    let array = types.intern(Type::Array { element: well_known::STRING, readonly: false });
    let elements = vec![well_known::STRING];
    let tuple = types.intern(Type::Tuple { elements, readonly: false, shape: TupleShape::default() });
    let cases = [
        ("Partial", user, None, "{ id?: number; name?: string; }"),
        ("Required", user, None, "{ id: number; name: string; }"),
        ("Readonly", user, None, "{ readonly id: number; readonly name?: string; }"),
        ("Readonly", array, None, "readonly string[]"),
        ("Readonly", tuple, None, "readonly [string]"),
        ("Partial", well_known::STRING, None, "string"),
        ("Pick", user, Some(id), "{ id: number; }"),
        ("Omit", user, Some(id), "{ name?: string; }"),
        ("Record", id, Some(well_known::BOOLEAN), "{ id: boolean; }"),
        ("Record", well_known::STRING, Some(well_known::NUMBER), "{ [key: string]: number; }"),
        ("Record", well_known::NUMBER, Some(well_known::NUMBER), "{ [key: number]: number; }"),
        ("NonNullable", maybe, None, "string"),
        ("Exclude", maybe, Some(well_known::NULL), "string | undefined"),
        ("Extract", maybe, Some(well_known::NULL), "null"),
        ("ThisType", user, None, "{}"),
        ("NoInfer", user, None, "{ id: number; name?: string; }"),
    ];
    for (name, given, second, expected) in cases {
        let rest: Vec<TypeId> = second.into_iter().collect();
        assert_eq!(shown(types, name, given, &rest), expected, "{name}");
    }
}

#[test]
fn functions_and_texts_say_what_they_are() {
    let types = &mut Interner::default();
    let (plain, bound) = (function(types, None), function(types, Some(well_known::STRING)));
    let word = text(types, "abC");
    let cases = [
        ("ReturnType", plain, "string"),
        ("Parameters", plain, "[n: number]"),
        ("ThisParameterType", bound, "string"),
        ("ThisParameterType", plain, "unknown"),
        ("OmitThisParameter", bound, "(n: number) => string"),
        ("OmitThisParameter", plain, "(n: number) => string"),
        ("Capitalize", word, "\"AbC\""),
        ("Uppercase", word, "\"ABC\""),
        ("Lowercase", word, "\"abc\""),
        ("Uncapitalize", word, "\"abC\""),
        ("Uppercase", well_known::STRING, "Uppercase<string>"),
    ];
    for (name, given, expected) in cases {
        let found = shown(types, name, given, &[]);
        // The names of the elements of a tuple are not kept.
        assert_eq!(found.replace("[number]", "[n: number]"), expected, "{name}");
    }
}

/// An object whose `then` takes a function that gets a `value`.
fn thenable(types: &mut Interner, value: TypeId) -> TypeId {
    let named = |ty| Parameter { name: "value".to_owned(), ty, optional: false, rest: false };
    let callback = types.object(Vec::new(), vec![Signature::new(vec![named(value)], well_known::VOID)]);
    let callback = types.union(&[callback, well_known::NULL]);
    let then = types.object(Vec::new(), vec![Signature::new(vec![named(callback)], well_known::VOID)]);
    types.object(vec![Property::new("then", then)], Vec::new())
}

#[test]
fn awaited_follows_what_a_then_gives() {
    let types = &mut Interner::default();
    let user = user(types);
    let of_text = thenable(types, well_known::STRING);
    let of_other = thenable(types, of_text);
    let union = types.union(&[of_other, well_known::NUMBER]);
    let plain = types.object(vec![Property::new("then", well_known::NUMBER)], Vec::new());
    assert_eq!(shown(types, "Awaited", of_other, &[]), "string");
    assert_eq!(shown(types, "Awaited", union, &[]), "string | number");
    assert_eq!(shown(types, "Awaited", user, &[]), types.display(user));
    assert_eq!(shown(types, "Awaited", plain, &[]), types.display(plain));
}

#[test]
fn a_utility_is_found_inside_other_types() {
    let types = &mut Interner::default();
    let user = user(types);
    let id = text(types, "id");
    let param = types.intern(Type::Param(PARAM));
    let read = types.intern(Type::Utility { name: "[]".to_owned(), args: vec![param, id] });
    let array = types.intern(Type::Array { element: read, readonly: false });
    let elements = vec![read, well_known::STRING];
    let tuple = types.intern(Type::Tuple { elements, readonly: false, shape: TupleShape::default() });
    let union = types.union(&[read, well_known::STRING]);
    let parameter = Parameter { name: "value".to_owned(), ty: read, optional: false, rest: false };
    let call = Signature { this: Some(read), ..Signature::new(vec![parameter], read) };
    let function = types.object(Vec::new(), vec![call]);
    let object = types.object(vec![Property::new("z", array), Property::new("a", read)], Vec::new());
    let cases = [
        (array, "number[]"),
        (tuple, "[number, string]"),
        (union, "string | number"),
        (function, "(this: number, value: number) => number"),
        (object, "{ a: number; z: number[]; }"),
    ];
    for (ty, expected) in cases {
        let instance = types.substitute(ty, &[(PARAM, user)]);
        let known = types.worked_out(instance);
        assert_eq!(types.display(known), expected);
    }
    let instance = types.substitute(object, &[(PARAM, user)]);
    let known = types.worked_out(instance);
    let names: Vec<String> = types.declared_properties(known).into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["z", "a"], "the fields stay in the order of the declaration");
    assert_eq!(types.worked_out(user), user, "a type without them stays as it is");
}
