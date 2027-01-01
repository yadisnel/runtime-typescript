//! The memory that the operations of a private key give back to the allocator has no part of the key in it, nor of the
//! number that gives the key away in a signature.
#![expect(
    unsafe_code,
    reason = "an allocator that reads each block before the system takes it back"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use rt_crypto::HashAlgorithm;
use rt_crypto::aes::Aes;
use rt_crypto::ec::{EcPrivateKey, NamedCurve};
use rt_crypto::modes::AesGcm;
use rt_crypto::rsa::{Oaep, RsaPrivateKey};

/// The bytes that are enough to know a secret by.
const PART: usize = 16;
type Parts = [[u8; PART]; 6];

thread_local! {
    /// What this thread looks for; zeros look for nothing.
    static WANTED: Cell<Parts> = const { Cell::new([[0; PART]; 6]) };
    static FOUND: Cell<usize> = const { Cell::new(0) };
}

struct Reading;

// SAFETY: every block is one of the system's, with the layout that the caller gives.
unsafe impl GlobalAlloc for Reading {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the rules of `alloc`, which are those of `alloc_zeroed`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: `alloc` gave the block with these bytes, all of them written.
        let bytes = unsafe { std::slice::from_raw_parts(block, layout.size()) };
        let wanted = WANTED.try_with(Cell::get).unwrap_or_default();
        let has =
            |part: &[u8; PART]| *part != [0; PART] && bytes.windows(PART).any(|at| at == part);
        if wanted.iter().any(has) {
            let _ = FOUND.try_with(|found| found.set(found.get() + 1));
        }
        // SAFETY: the block and its layout are those of `alloc`.
        unsafe { System.dealloc(block, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Reading = Reading;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

/// How many blocks that `run` frees have the first bytes of one of `secrets`, in the order of its text or in that of a
/// number in memory.
fn freed_with(secrets: &[&[u8]], run: impl FnOnce()) -> usize {
    let mut parts = Parts::default();
    for (two, secret) in parts.chunks_mut(2).zip(secrets) {
        two[0].copy_from_slice(&secret[..PART]);
        two[1] = two[0];
        two[1].reverse();
    }
    FOUND.set(0);
    WANTED.set(parts);
    run();
    WANTED.set(Parts::default());
    FOUND.get()
}

#[test]
fn the_allocator_finds_a_key_that_is_freed_as_it_is() {
    let key = [0x3c; 32];
    assert_eq!(freed_with(&[&key], || drop(key.to_vec())), 1);
    assert_eq!(freed_with(&[&key], || drop(vec![0x3d_u8; 32])), 0);
}

#[test]
fn a_cipher_neither_leaves_nor_shows_the_key_of_its_hash() {
    let aes = Aes::new(&[7; 16]).expect("key");
    let mut key = [0; 16];
    aes.encrypt_block(&mut key);
    let cipher = Box::new(AesGcm::new(aes));
    let text = format!("{cipher:?}");
    assert!(!text.contains(&u128::from_be_bytes(key).to_string()), "{text}");
    assert_eq!(freed_with(&[&key], || drop(cipher)), 0);
}

#[test]
fn the_operations_of_an_elliptic_key_leave_neither_the_key_nor_the_nonce() {
    // RFC 6979, appendix A.2.5: the key, and the nonce of the signature of "sample" with SHA-256.
    let secret = hex("C9AFA9D845BA75166B5C215767B1D6934E50C3DB36E89B127B8A622B120F6721");
    let nonce = hex("A6E3C57DD01ABE90086538398355DD4C3B17AA873382B0F24D6129493D8AAD60");
    let peer = EcPrivateKey::from_bytes(NamedCurve::P256, &[7; 32]).expect("key").public_key();
    let mut signature = Vec::new();
    let left = freed_with(&[&secret, &nonce], || {
        let key = EcPrivateKey::from_bytes(NamedCurve::P256, &secret).expect("key");
        signature = key.sign(b"sample");
        drop(key.public_key());
        drop(key.agree(&peer));
    });
    let r = hex("EFD48B2AACB6A8FD1140DD9CD45E81D69D2C877B56AAF991C34D0EA84EAF3716");
    assert_eq!(signature[..32], r, "the nonce is the one of the signature");
    assert_eq!(left, 0);
}

#[test]
fn the_operations_of_an_rsa_key_leave_neither_its_primes_nor_its_exponent() {
    let json = include_str!("data/rsa_crt_2048.json");
    let field = |name: &str| {
        let key = format!("\"{name}\": \"");
        let start = json.find(&key).expect(name) + key.len();
        let end = start + json[start..].find('"').expect(name);
        let bytes = hex(&json[start..end]);
        let zeros = bytes.iter().take_while(|&&byte| byte == 0).count();
        bytes[zeros..].to_vec()
    };
    let [modulus, public, exponent, first, second] = ["n", "e", "d", "p", "q"].map(field);
    let oaep = Oaep::new(HashAlgorithm::Sha256, b"");
    let left = freed_with(&[&exponent, &first, &second], || {
        let key = RsaPrivateKey::with_primes(&modulus, &public, &exponent, &first, &second);
        let key = key.expect("key with its primes");
        key.sign_pkcs1v15(HashAlgorithm::Sha256, b"m").expect("signature");
        let sealed = key.public_key().encrypt_oaep(&oaep, &[5; 32], b"m").expect("sealed");
        assert_eq!(key.decrypt_oaep(&oaep, &sealed).as_deref(), Ok(&b"m"[..]));
        assert!(RsaPrivateKey::with_primes(&modulus, &public, &exponent, &first, &first).is_err());
    });
    assert_eq!(left, 0);
}
