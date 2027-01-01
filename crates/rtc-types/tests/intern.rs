//! The interned types: one id per distinct type, unions reduced as the official compiler reduces them,
//! literals widened, and the text messages show.

use rtc_types::intern::{Interner, Property, Type, TypeId, well_known};
use rtc_types::tuples::TupleShape;

#[test]
fn equal_types_share_one_id() {
    let mut types = Interner::default();
    let a = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    let b = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    let c = types.intern(Type::Array { element: well_known::NUMBER, readonly: true });
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(types.intern(Type::Number), well_known::NUMBER);
}

#[test]
fn unions_flatten_absorb_and_sort() {
    let mut types = Interner::default();
    let one = types.intern(Type::NumberLiteral(1.0_f64.to_bits()));
    let text = types.intern(Type::StringLiteral("a".to_owned()));
    assert_eq!(types.union(&[]), well_known::NEVER);
    assert_eq!(types.union(&[one]), one);
    assert_eq!(types.union(&[one, well_known::NUMBER]), well_known::NUMBER, "a literal joins its primitive");
    assert_eq!(types.union(&[well_known::TRUE, well_known::FALSE]), well_known::BOOLEAN);
    assert_eq!(types.union(&[text, well_known::NEVER]), text, "never adds nothing");
    assert_eq!(types.union(&[text, well_known::ERROR]), well_known::ERROR);
    let both = types.union(&[text, one]);
    assert_eq!(types.union(&[one, text]), both, "the order of members does not matter");
    let nested = types.union(&[both, well_known::UNDEFINED]);
    assert_eq!(types.members(nested).len(), 3);
    assert_eq!(types.without_undefined(nested), both);
    assert_eq!(types.widen(both), types.union(&[well_known::NUMBER, well_known::STRING]));
}

#[test]
fn types_show_as_the_official_messages_write_them() {
    let mut types = Interner::default();
    let list = types.intern(Type::Array { element: well_known::NUMBER, readonly: true });
    let maybe = types.union(&[well_known::STRING, well_known::UNDEFINED]);
    let maybe_list = types.intern(Type::Array { element: maybe, readonly: false });
    let pair = types.tuple(vec![well_known::STRING, well_known::NUMBER], false, TupleShape::default());
    let point = types.intern(Type::Object {
        properties: vec![
            Property { readonly: true, ..Property::new("x", well_known::NUMBER) },
            Property { optional: true, ..Property::new("y", well_known::NUMBER) },
        ],
        calls: Vec::new(),
    });
    let empty = types.intern(Type::Object { properties: Vec::new(), calls: Vec::new() });
    let one = types.intern(Type::NumberLiteral(1.5_f64.to_bits()));
    let hi = types.intern(Type::StringLiteral("hi".to_owned()));
    let shown = |types: &Interner, id| types.display(id);
    assert_eq!(shown(&types, list), "readonly number[]");
    assert_eq!(shown(&types, maybe_list), "(string | undefined)[]");
    assert_eq!(shown(&types, pair), "[string, number]");
    assert_eq!(shown(&types, point), "{ readonly x: number; y?: number; }");
    assert_eq!(shown(&types, empty), "{}");
    assert_eq!(shown(&types, one), "1.5");
    assert_eq!(shown(&types, hi), "\"hi\"");
    for (id, text) in [
        (well_known::ERROR, "any"),
        (well_known::UNKNOWN, "unknown"),
        (well_known::NEVER, "never"),
        (well_known::VOID, "void"),
        (well_known::NULL, "null"),
        (well_known::BOOLEAN, "boolean"),
        (well_known::BIGINT, "bigint"),
        (well_known::TRUE, "true"),
    ] {
        assert_eq!(shown(&types, id), text);
    }
}

/// What makes a type in a table.
type Maker = Box<dyn Fn(&mut Interner) -> TypeId>;

#[test]
fn the_order_of_a_union_does_not_come_from_which_type_was_made_first() {
    let list = |types: &mut Interner, element| types.intern(Type::Array { element, readonly: false });
    let named = |types: &mut Interner, name: &str| {
        let generic = types.new_generic(name, Vec::new());
        types.intern(Type::Instance { generic, args: Vec::new() })
    };
    let made = |types: &mut Interner, backwards: bool| {
        let mut makers: Vec<Maker> = vec![
            Box::new(|types| types.intern(Type::StringLiteral("a".to_owned()))),
            Box::new(|types| types.intern(Type::StringLiteral("b".to_owned()))),
            Box::new(|types| types.intern(Type::NumberLiteral(1.0_f64.to_bits()))),
            Box::new(move |types| list(types, well_known::NUMBER)),
            Box::new(move |types| list(types, well_known::STRING)),
            Box::new(move |types| named(types, "First")),
            Box::new(move |types| named(types, "Second")),
        ];
        if backwards {
            makers.reverse();
        }
        let members: Vec<TypeId> = makers.iter().map(|make| make(types)).collect();
        let union = types.union(&members);
        types.members(union)
    };
    let (mut one, mut other) = (Interner::default(), Interner::default());
    let (first, second) = (made(&mut one, false), made(&mut other, true));
    let shown = |types: &Interner, members: &[TypeId]| members.iter().map(|m| types.display(*m)).collect::<Vec<_>>();
    assert_eq!(shown(&one, &first), shown(&other, &second));
    assert_ne!(first, second, "the types have other numbers");
}

#[test]
fn a_copy_of_a_table_tells_that_it_knows_other_promises() {
    let mut types = Interner::default();
    let of_value = |types: &mut Interner, name: &str| {
        let value = Property::new("value", well_known::NUMBER);
        let body = types.intern(Type::Object { properties: vec![value], calls: Vec::new() });
        let generic = types.new_generic(name, vec![1]);
        types.set_generic_body(generic, body);
        (generic, body)
    };
    let (promise, object) = of_value(&mut types, "Promise");
    let (like, _) = of_value(&mut types, "PromiseLike");
    let (other, _) = of_value(&mut types, "Box");
    let (third, _) = of_value(&mut types, "Crate");
    types.set_promise(promise);
    types.set_promise(like);
    let of_text =
        |types: &mut Interner, generic| types.intern(Type::Instance { generic, args: vec![well_known::STRING] });
    let all = [promise, like, other, third].map(|generic| of_text(&mut types, generic));
    types.freeze();
    let after = |opened: &[TypeId]| {
        let mut copy = types.clone();
        for ty in opened {
            assert_eq!(copy.expand(*ty), object);
        }
        copy.has_other_promises()
    };
    assert!(!after(&[]));
    assert!(after(&[all[0]]), "the object is a promise now");
    assert!(!after(&[all[2], all[3]]), "neither of them is one");
    let mut known = types.clone();
    known.expand(all[0]);
    known.freeze();
    assert!(!known.has_other_promises(), "what was known when it was frozen is in every copy");
    known.expand(all[0]);
    assert!(!known.has_other_promises());
    known.expand(all[2]);
    assert!(known.has_other_promises(), "the object is not told to be a promise any more");
}
