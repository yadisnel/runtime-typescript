//! The SHA-1 and base64 of the WebSocket handshake, written in Rust when gnutls left the engine (002 FR-003): the
//! FIPS 180 vectors of SHA-1, the RFC 4648 vectors of base64 and the accept key of the RFC 6455 example.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use rt_engine::engine::websocket::common::websocket::{encode_base64, sha1, sha1_base64};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn sha1_matches_the_fips_vectors() {
    assert_eq!(hex(&sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    assert_eq!(hex(&sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(
        hex(&sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
        "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
    );
    assert_eq!(hex(&sha1(&vec![b'a'; 1_000_000])), "34aa973cd4c4daa4f61eeb2bdbad27316534016f");
}

#[test]
fn base64_matches_the_rfc_4648_vectors() {
    for (input, output) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(
            encode_base64(input.as_bytes()).expect("encode"),
            output.as_bytes(),
            "{input:?}"
        );
    }
    assert_eq!(encode_base64(&[0xfb, 0xff]).expect("encode"), b"+/8=");
}

#[test]
fn the_accept_key_of_the_rfc_6455_example() {
    let key = b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    assert_eq!(sha1_base64(key).expect("accept key"), b"s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
}
