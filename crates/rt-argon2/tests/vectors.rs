//! The vector of RFC 9106, cases answered by OpenSSL and the limits of the parameters.

use rt_argon2::{Blake2b, Error, Input, MAX_PARALLELISM, Params, argon2id};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |hex, b| hex + &format!("{b:02x}"))
}

fn bytes(text: &str) -> Vec<u8> {
    let digits = text.trim_start_matches('-').as_bytes().chunks(2);
    digits.map(|pair| u8::from_str_radix(std::str::from_utf8(pair).expect("ASCII"), 16).expect("hex")).collect()
}

const SMALL: Params = Params { memory_kib: 32, iterations: 3, parallelism: 4 };

#[test]
fn the_vector_of_rfc_9106_matches() {
    let input = Input { password: &[1; 32], salt: &[2; 16], secret: &[3; 8], associated_data: &[4; 12] };
    let mut out = [0; 32];
    argon2id(&input, SMALL, &mut out).expect("a hash");
    assert_eq!(hex(&out), "0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659");
}

#[test]
fn the_answers_of_openssl_match() {
    let mut count = 0;
    for line in include_str!("openssl.txt").lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(' ').collect();
        let [memory_kib, iterations, parallelism] = [0, 1, 2].map(|i| fields[i].parse().expect("a number"));
        let [password, salt, secret, associated_data] = [3, 4, 5, 6].map(|i| bytes(fields[i]));
        let input = Input { password: &password, salt: &salt, secret: &secret, associated_data: &associated_data };
        let mut out = vec![0; fields[7].len() / 2];
        argon2id(&input, Params { memory_kib, iterations, parallelism }, &mut out).expect("a hash");
        assert_eq!(hex(&out), fields[7], "{line}");
        count += 1;
    }
    assert_eq!(count, 80);
}

#[test]
fn parameters_outside_the_limits_are_errors() {
    let hash = |params, len| argon2id(&Input::default(), params, &mut vec![0; len]).err();
    let with = |memory_kib, iterations, parallelism| Params { memory_kib, iterations, parallelism };
    let cases = [
        (with(8, 1, 1), 4, None),
        (with(8, 1, 1), 3, Some(Error::OutputLength)),
        (with(7, 1, 1), 32, Some(Error::Memory)),
        (with(31, 1, 4), 32, Some(Error::Memory)),
        (with(8, 0, 1), 32, Some(Error::Iterations)),
        (with(8, 1, 0), 32, Some(Error::Parallelism)),
        (with(u32::MAX, 1, MAX_PARALLELISM + 1), 32, Some(Error::Parallelism)),
    ];
    for (params, len, wanted) in cases {
        assert_eq!(hash(params, len), wanted, "{params:?}");
        assert!(wanted.is_none_or(|error| !error.to_string().is_empty()));
    }
    assert_eq!(Params::default(), with(65_536, 3, 4), "the second option of RFC 9106");
}

#[test]
fn every_error_has_its_text() {
    let all = [
        Error::OutputLength,
        Error::InputLength,
        Error::Memory,
        Error::Iterations,
        Error::Parallelism,
        Error::OutOfMemory,
    ];
    let texts: std::collections::BTreeSet<String> = all.iter().map(ToString::to_string).collect();
    assert_eq!(texts.len(), all.len());
}

#[test]
fn blake2b_gives_the_vector_of_rfc_7693_and_takes_pieces() {
    let mut hash = Blake2b::new(64);
    hash.update(b"abc");
    let wanted = "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1\
                  7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923";
    assert_eq!(hex(&hash.finish()), wanted);
    for len in [0, 1, 127, 128, 129, 256, 1000] {
        let data: Vec<u8> = (0..len).map(|i| u8::try_from(i % 251).expect("a byte")).collect();
        let mut whole = Blake2b::new(32);
        whole.update(&data);
        for size in [1, 100, 128, 129] {
            let mut pieces = Blake2b::new(32);
            data.chunks(size).for_each(|piece| pieces.update(piece));
            assert_eq!(pieces.finish(), whole.clone().finish(), "{len} by {size}");
        }
    }
}
