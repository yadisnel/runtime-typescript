//! The CPU path (AES instructions and carry-less multiplication) and the portable path give the
//! same results. On a CPU without the instructions both runs take the portable path.

use rt_crypto::aes::Aes;
use rt_crypto::modes::{AesGcm, DecryptError, ctr_xor};
use rt_crypto::{accelerated, force_portable};

fn run(keys: &[Vec<u8>], data: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for key in keys {
        let aes = Aes::new(key).expect("key");
        let mut block = [0u8; 16];
        block.copy_from_slice(&data[..16]);
        aes.encrypt_block(&mut block);
        out.push(block.to_vec());
        aes.decrypt_block(&mut block);
        out.push(block.to_vec());
        // The counters come back to zero in the first block, inside a group, between two and never.
        for last in [0xffu8, 0xfb, 0xf8, 0xf0, 0] {
            let mut iv = [0xffu8; 16];
            iv[15] = last;
            iv[3] = last;
            for len in LENGTHS {
                let mut text = data[..len].to_vec();
                ctr_xor(&aes, &iv, &mut text);
                out.push(text);
            }
        }
        let gcm = AesGcm::new(aes);
        for len in LENGTHS {
            out.push(sealed_and_opened(&gcm, &data[..12], &data[..len]));
            // With a nonce of another length the counter begins anywhere.
            out.push(sealed_and_opened(&gcm, &data[..33], &data[..len]));
        }
        out.push(gcm.seal(&data[..12], &data[..37], data));
        out.push(gcm.seal(&data[..7], &[], &data[..100]));
    }
    out
}

/// Around the groups of eight blocks and the least data that uses them.
const LENGTHS: [usize; 12] = [0, 1, 16, 127, 128, 129, 255, 256, 257, 383, 384, 1000];

/// `text` sealed, which opens again, and which stays as it was with another tag.
fn sealed_and_opened(gcm: &AesGcm, nonce: &[u8], text: &[u8]) -> Vec<u8> {
    let aad = &nonce[..5];
    let sealed = gcm.seal(nonce, aad, text);
    assert_eq!(gcm.open(nonce, aad, &sealed).as_deref(), Ok(text));
    let (body, tag) = sealed.split_at(text.len());
    let mut data = body.to_vec();
    let mut wrong = tag.to_vec();
    wrong[0] ^= 1;
    assert_eq!(gcm.open_in_place(nonce, aad, &mut data, &wrong), Err(DecryptError));
    assert_eq!(data, body);
    sealed
}

#[test]
fn the_cpu_path_matches_the_portable_path() {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x.to_le_bytes()[0]
    };
    let keys: Vec<Vec<u8>> =
        [16, 24, 32, 16, 32].iter().map(|&n| (0..n).map(|_| next()).collect()).collect();
    let data: Vec<u8> = (0..1000).map(|_| next()).collect();
    let fast = run(&keys, &data);
    let detected = accelerated();
    force_portable(true);
    assert!(!accelerated());
    let slow = run(&keys, &data);
    force_portable(false);
    assert_eq!(accelerated(), detected);
    assert_eq!(fast, slow);
}
