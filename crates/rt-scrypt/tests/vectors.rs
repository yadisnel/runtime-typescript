//! The vectors of RFC 7914 (section 12), but the one of 1 GiB, and the limits of the parameters.

use rt_scrypt::{Params, scrypt};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |hex, b| hex + &format!("{b:02x}"))
}

#[test]
fn the_vectors_of_rfc_7914_match() {
    let vectors = [
        (
            "",
            "",
            Params { log_n: 4, r: 1, p: 1 },
            "77d6576238657b203b19ca42c18a0497f16b4844e3074ae8dfdffa3fede21442\
             fcd0069ded0948f8326a753a0fc81f17e8d3e0fb2e0d3628cf35e20c38d18906",
        ),
        (
            "password",
            "NaCl",
            Params { log_n: 10, r: 8, p: 16 },
            "fdbabe1c9d3472007856e7190d01e9fe7c6ad7cbc8237830e77376634b373162\
             2eaf30d92e22a3886ff109279d9830dac727afb94a83ee6d8360cbdfa2cc0640",
        ),
        (
            "pleaseletmein",
            "SodiumChloride",
            Params { log_n: 14, r: 8, p: 1 },
            "7023bdcb3afd7348461c06cd81fd38ebfda8fbba904f8e3ea9b543f6545da1f2\
             d5432955613f0fcf62d49705242a9af9e61e85dc0d651e40dfcf017b45575887",
        ),
    ];
    for (password, salt, params, expected) in vectors {
        let mut out = [0; 64];
        assert!(scrypt(password.as_bytes(), salt.as_bytes(), params, &mut out));
        assert_eq!(hex(&out), expected, "{password}");
    }
}

#[test]
fn a_parameter_out_of_range_is_refused() {
    let good = Params { log_n: 4, r: 1, p: 1 };
    // 19 blocks of 128 bytes.
    assert_eq!(good.memory_kib(), Some(3));
    let refused = [
        Params { log_n: 0, ..good },
        Params { log_n: 16, ..good },
        Params { r: 0, ..good },
        Params { p: 0, ..good },
        Params { log_n: 60, r: 8, p: 1 },
        Params { log_n: 4, r: 1 << 15, p: 1 << 15 },
    ];
    for params in refused {
        assert_eq!(params.memory_kib(), None, "{params:?}");
        assert!(!scrypt(b"p", b"s", params, &mut [0; 32]), "{params:?}");
    }
    assert!(!scrypt(b"p", b"s", good, &mut []));
}
