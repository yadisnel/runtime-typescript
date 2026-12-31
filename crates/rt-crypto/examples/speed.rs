//! The hash and the ciphers with a text of 1 MiB: the nanoseconds of a byte in each round, for `bench/micro/crypto`, whose
//! program does the same work through `rt:crypto`.

use std::hint::black_box;
use std::time::Instant;

use rt_crypto::aes::Aes;
use rt_crypto::chacha20poly1305::ChaCha20Poly1305;
use rt_crypto::digest::HashAlgorithm;
use rt_crypto::modes::AesGcm;

const ROUNDS: usize = 7;
const SIZE: u32 = 1 << 20;
const CALLS: u32 = 200;

fn rounds<T>(work: impl Fn() -> T) -> String {
    black_box(work());
    let times = (0..ROUNDS).map(|_| {
        let begin = Instant::now();
        for _ in 0..CALLS {
            black_box(work());
        }
        (begin.elapsed().as_secs_f64() * 1e9 / f64::from(CALLS) / f64::from(SIZE)).to_string()
    });
    times.collect::<Vec<_>>().join(",")
}

fn main() {
    let text: Vec<u8> = (0..SIZE).map(|place| (place * 31 % 251).to_le_bytes()[0]).collect();
    let key: [u8; 32] = std::array::from_fn(|place| place.to_le_bytes()[0]);
    let nonce: [u8; 12] = std::array::from_fn(|place| place.to_le_bytes()[0]);
    let sha256 = rounds(|| HashAlgorithm::Sha256.hash(black_box(&text)));
    let gcm = rounds(|| AesGcm::new(Aes::new_256(&key)).seal(&nonce, &[], black_box(&text)));
    let chacha = rounds(|| ChaCha20Poly1305::new(&key).seal(&nonce, &[], black_box(&text)));
    println!("{{\"sha256\":[{sha256}],\"gcm\":[{gcm}],\"chacha\":[{chacha}]}}");
}
