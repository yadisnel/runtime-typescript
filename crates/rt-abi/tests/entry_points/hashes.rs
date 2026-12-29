//! The hashes of the keys of `Map` and `Set` (010 T027).

use std::collections::BTreeSet;

use crate::common::Core;
use rt_abi::entry::{rt_bigint_from_string, rt_string_from_utf8};
use rt_abi::hash_entry::{
    KNOWN_SECRET, OWN_SECRET, Secret, rt_bigint_hash, rt_hash_join, rt_integer_hash, rt_number_hash, rt_object_hash,
    rt_string_hash,
};

const HEAP: u8 = 0;

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn string_hash(text: &str) -> i32 {
    // SAFETY: a live string.
    unsafe { rt_string_hash(string(text), OWN_SECRET) }
}

fn bigint_hash(digits: &str) -> i32 {
    // SAFETY: a live string, and the value made from it.
    unsafe { rt_bigint_hash(rt_bigint_from_string(string(digits), HEAP), OWN_SECRET) }
}

#[test]
fn the_same_key_has_the_same_hash() {
    let _core = Core::start();
    for text in ["", "a", "ñ", "a longer text, of more than one word"] {
        assert_eq!(string_hash(text), string_hash(text), "{text}");
    }
    for digits in ["0", "-7", "123456789012345678901234567890", "-123456789012345678901234567890"] {
        assert_eq!(bigint_hash(digits), bigint_hash(digits), "{digits}");
    }
    assert_eq!(rt_number_hash(0.0, OWN_SECRET), rt_number_hash(-0.0, OWN_SECRET));
    assert_eq!(rt_number_hash(f64::NAN, OWN_SECRET), rt_number_hash(-f64::NAN, OWN_SECRET));
    assert_eq!(rt_integer_hash(-7, OWN_SECRET), rt_integer_hash(-7, OWN_SECRET));
    assert_eq!(rt_hash_join(1, 2, OWN_SECRET), rt_hash_join(1, 2, OWN_SECRET));
    let object = string("an object");
    assert_eq!(rt_object_hash(object), rt_object_hash(object));
}

#[test]
fn other_keys_have_other_hashes() {
    const KEYS: i32 = 1000;
    let _core = Core::start();
    let strings: BTreeSet<i32> = (0..KEYS).map(|key| string_hash(&key.to_string())).collect();
    let numbers: BTreeSet<i32> = (0..KEYS).map(|key| rt_number_hash(f64::from(key), OWN_SECRET)).collect();
    let bigints: BTreeSet<i32> = (0..KEYS).map(|key| bigint_hash(&key.to_string())).collect();
    let objects: BTreeSet<i32> = (0..KEYS).map(|key| rt_object_hash(string(&key.to_string()))).collect();
    // Whole numbers that are one `f64`, and pairs of parts in both orders.
    let integers: BTreeSet<i32> = (0..KEYS).map(|key| rt_integer_hash(i64::MAX - i64::from(key), OWN_SECRET)).collect();
    let pairs: BTreeSet<i32> = (0..KEYS).map(|key| rt_hash_join(key % 2, key / 2, OWN_SECRET)).collect();
    let large = BTreeSet::from(["1", "-1", "2"].map(|end| bigint_hash(&format!("{end}{}", "0".repeat(30)))));
    assert_eq!(large.len(), 3);
    for hashes in [strings, numbers, bigints, objects, integers, pairs] {
        // Of 1000 keys, two share one of the 2^31 hashes in one process of 4300; four pairs do in none.
        assert!(hashes.len() > 996, "{} of {KEYS}", hashes.len());
        assert!(hashes.iter().all(|hash| *hash >= 0));
    }
}

#[test]
fn the_known_secret_gives_the_same_hashes_in_every_process() {
    let _core = Core::start();
    // SAFETY: live strings, and the value made from one.
    let of_objects = unsafe {
        let bigint = rt_bigint_from_string(string("7"), HEAP);
        [rt_string_hash(string("a"), KNOWN_SECRET), rt_bigint_hash(bigint, KNOWN_SECRET)]
    };
    let known = Secret::of_seed(0x7274);
    assert_eq!(of_objects, [known.hash("a".as_bytes()), known.hash(7_i64)]);
    assert_eq!(rt_number_hash(-0.0, KNOWN_SECRET), known.hash(0.0_f64.to_bits()));
    assert_eq!(rt_integer_hash(7, KNOWN_SECRET), known.hash(7_i64));
    assert_eq!(rt_hash_join(1, 2, KNOWN_SECRET), known.hash([1_i32, 2]));
}
