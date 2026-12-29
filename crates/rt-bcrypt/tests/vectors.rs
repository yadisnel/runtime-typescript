//! The vectors of `rust-bcrypt`, which are hashes that other implementations made, and the limits of the function.

use rt_bcrypt::bcrypt;

const LETTERS: &[u8; 64] = b"./ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// `bytes` in the base64 of bcrypt, without padding.
fn encoded(bytes: &[u8]) -> String {
    let mut text = String::new();
    for part in bytes.chunks(3) {
        let group = part.iter().fold(0_usize, |group, byte| (group << 8) | usize::from(*byte));
        let bits = group << (8 * (3 - part.len()));
        text.extend((0..=part.len()).map(|at| char::from(LETTERS[(bits >> (18 - 6 * at)) & 63])));
    }
    text
}

fn decoded(text: &str) -> Vec<u8> {
    let letter = |byte: &u8| LETTERS.iter().position(|letter| letter == byte).expect("a letter of bcrypt");
    let digits: Vec<usize> = text.as_bytes().iter().map(letter).collect();
    let group = |part: &[usize]| {
        let bits = part.iter().fold(0, |bits, digit| (bits << 6) | digit) << (6 * (4 - part.len()));
        [bits >> 16, bits >> 8, bits].map(|byte| u8::try_from(byte & 255).expect("a byte"))[..part.len() - 1].to_vec()
    };
    digits.chunks(4).flat_map(group).collect()
}

/// The text of the hash of `password` with the cost and the salt of `stored`.
fn again(password: &[u8], stored: &str) -> String {
    let cost = stored[4..6].parse().expect("a cost");
    let salt: [u8; 16] = decoded(&stored[7..29]).try_into().expect("a salt");
    let hash = bcrypt(cost, &salt, password).expect("a hash");
    format!("{}{}{}", &stored[..7], encoded(&salt), encoded(&hash))
}

#[test]
fn the_hashes_of_other_implementations_match() {
    let binary = [
        29, 225, 195, 167, 223, 236, 85, 195, 114, 227, 7, 0, 209, 239, 189, 24, 51, 105, 124, 168, 151, 75, 144, 64,
        198, 197, 196, 4, 241, 97, 110, 135,
    ];
    let cases: [(&[u8], &str); 9] = [
        (b"", "$2a$06$DCq7YPn5Rq63x1Lad4cll.TV4S6ytwfsfvkgY8jIucDrjc8deX1s."),
        (b"a", "$2a$06$m0CrhHm10qJ3lXRY.5zDGO3rS2KdeeWLuGmsfGlMfOxih58VYVfxe"),
        (b"abcdefghijklmnopqrstuvwxyz", "$2a$08$aTsUwsyowQuzRrDqFflhgekJ8d9/7Z3GV3UcgvzQW3J5zMyrTvlz."),
        (b"password", "$2a$04$UuTkLRZZ6QofpDOlMz32MuuxEHA43WOemOYHPz6.SjsVsyO1tDU96"),
        (b"correctbatteryhorsestapler", "$2b$04$EGdrhbKUv8Oc9vGiXX0HQOxSg445d458Muh7DAHskb6QbtCvdxcie"),
        (b"correctbatteryhorsestapler", "$2a$04$n4Uy0eSnMfvnESYL.bLwuuj0U/ETSsoTpRT9GVk5bektyVVa5xnIi"),
        (&binary, "$2a$04$tjARW6ZON3PhrAIRW2LG/u9aDw5eFdstYLR8nFCNaOQmsH9XD23w."),
        (&[b'x'; 100], "$2a$05$......................YgIDy4hFBdVlc/6LHnD9mX488r9cLd2"),
        (b"My S3cre7 P@55w0rd!", "$2b$05$HlFShUxTu4ZHHfOLJwfmCeDj/kuKFKboanXtDJXxCC7aIPTUgxNDe"),
    ];
    for (password, stored) in cases {
        assert_eq!(again(password, stored), stored);
    }
}

#[test]
fn a_password_counts_up_to_72_bytes_and_its_zeros_count() {
    let hash = |password: &[u8]| bcrypt(4, &[7; 16], password);
    assert_eq!(hash(&[b'x'; 72]), hash(&[b'x'; 90]));
    assert_ne!(hash(&[b'x'; 71]), hash(&[b'x'; 72]));
    assert_ne!(hash(b"a"), hash(b"a\0b"));
}

#[test]
fn a_cost_out_of_range_is_refused() {
    assert_eq!([0, 3, 32].map(|cost| bcrypt(cost, &[0; 16], b"p")), [None; 3]);
}
