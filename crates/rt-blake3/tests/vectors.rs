//! The official test vectors of BLAKE3 (`test_vectors/test_vectors.json` of the same commit): every input length, in
//! the three modes, with the extended output of 131 bytes and its 32-byte prefix, fed at once and in pieces.

use rt_blake3::{Hasher, KEY_LEN, OUT_LEN, hash};
use rt_json_core::{Value, parse};

/// The input of a case: the repeating sequence 0, 1, …, 250.
fn input(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| u8::try_from(i % 251).expect("below 251"))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The output of `hasher` after feeding `data` in pieces of `step` bytes, `len` bytes long.
fn output(mut hasher: Hasher, data: &[u8], step: usize, len: usize) -> String {
    for piece in data.chunks(step.max(1)) {
        hasher.update(piece);
    }
    let mut out = vec![0; len];
    hasher.finalize(&mut out);
    hex(&out)
}

#[test]
fn every_official_vector_matches() {
    let text = include_bytes!("test_vectors.json");
    let doc = parse(text).expect("the vectors");
    let key: [u8; KEY_LEN] = doc
        .get("key")
        .and_then(Value::as_str)
        .expect("key")
        .as_bytes()
        .try_into()
        .expect("32");
    let context = doc
        .get("context_string")
        .and_then(Value::as_str)
        .expect("context");
    let cases = doc.get("cases").and_then(Value::as_array).expect("cases");
    assert!(cases.len() > 30);
    for case in cases {
        let len = usize::try_from(case.get("input_len").and_then(Value::as_u64).expect("len"))
            .expect("small");
        let data = input(len);
        let modes: [(&str, &dyn Fn() -> Hasher); 3] = [
            ("hash", &Hasher::new),
            ("keyed_hash", &|| Hasher::new_keyed(&key)),
            ("derive_key", &|| Hasher::new_derive_key(context)),
        ];
        for (mode, new) in modes {
            let expected = case.get(mode).and_then(Value::as_str).expect("an output");
            for step in [len, 1, 63, 1024, 1025] {
                assert_eq!(
                    output(new(), &data, step, expected.len() / 2),
                    expected,
                    "{mode} {len} by {step}"
                );
                assert_eq!(
                    output(new(), &data, step, OUT_LEN),
                    expected[..OUT_LEN * 2],
                    "{mode} {len}"
                );
            }
        }
        assert_eq!(
            hex(&hash(&data)),
            case.get("hash").and_then(Value::as_str).expect("hash")[..OUT_LEN * 2]
        );
    }
}
