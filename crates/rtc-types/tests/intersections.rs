//! Intersections with a reference to a union (007 FR-001): the reference is opened, and an alias that names itself, or
//! that grows each time it is opened, ends.

use rtc_types::intern::{Interner, Type, TypeId, well_known};

/// `type Child = string | false | Child[]`, and the array of it.
fn child(types: &mut Interner) -> (TypeId, TypeId) {
    let generic = types.new_generic("Child", Vec::new());
    let alias = types.intern(Type::Instance { generic, args: Vec::new() });
    let list = types.intern(Type::Array { element: alias, readonly: false });
    let body = types.union(&[well_known::STRING, well_known::FALSE, list]);
    types.set_generic_body(generic, body);
    (alias, list)
}

#[test]
fn a_reference_to_a_union_meets_the_union_that_has_it() {
    let mut types = Interner::default();
    let (alias, _) = child(&mut types);
    let optional = types.union(&[alias, well_known::UNDEFINED]);
    let whole = types.expand(alias);
    assert_eq!(types.intersect(&[alias, optional]), whole);
    assert_eq!(types.intersect(&[optional, alias]), whole);
}

#[test]
fn a_union_that_names_itself_meets_itself_and_its_members() {
    let mut types = Interner::default();
    let (alias, list) = child(&mut types);
    let left = types.union(&[alias, well_known::NULL]);
    let right = types.union(&[alias, well_known::UNDEFINED]);
    let whole = types.expand(alias);
    assert_eq!(types.intersect(&[left, right]), whole, "what both sides have is the alias");
    assert_eq!(types.intersect(&[alias, well_known::STRING]), well_known::STRING);
    // As for the official compiler, a primitive with the members of an array is a type of its own.
    let marked = types.intersect(&[list, well_known::TRUE]);
    let flag = types.union(&[well_known::FALSE, marked]);
    assert_eq!(types.intersect(&[alias, well_known::BOOLEAN]), flag);
    assert_eq!(types.intersect(&[alias, list]), list);
}

#[test]
fn a_generic_that_grows_when_it_is_opened_ends() {
    // `type Grows<T> = string | Grows<T[]>`, which the checker reports where it is declared.
    let mut types = Interner::default();
    let param = 0;
    let generic = types.new_generic("Grows", vec![param]);
    let inner = types.intern(Type::Param(param));
    let list = types.intern(Type::Array { element: inner, readonly: false });
    let next = types.intern(Type::Instance { generic, args: vec![list] });
    let body = types.union(&[well_known::STRING, next]);
    types.set_generic_body(generic, body);
    let grows = types.intern(Type::Instance { generic, args: vec![well_known::NUMBER] });
    assert_eq!(types.intersect(&[grows, well_known::STRING]), well_known::STRING);
}
