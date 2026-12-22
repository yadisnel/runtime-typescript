//! OpenSSL's legacy PEM encryption: `Proc-Type: 4,ENCRYPTED` and `DEK-Info:
//! <cipher>,<IV>`, the key from `EVP_BytesToKey` with MD5, one iteration and the first eight
//! bytes of the IV as salt.

use rt_crypto::aes::Aes;
use rt_crypto::{des, md5, modes};

use super::{PrivateKey, Secret};
use crate::Error;
use crate::pem::{self, Block};

const PROC_TYPE_ENCRYPTED: &str = "4,ENCRYPTED";
const SALT_LEN: usize = 8;

/// `EVP_BytesToKey(MD5, count 1)`: D1 = MD5(password ‖ salt), Di = MD5(Di−1 ‖ password ‖ salt).
fn bytes_to_key(password: &[u8], salt: &[u8], len: usize) -> Secret {
    let mut out = Vec::with_capacity(len + 16);
    let mut prev: Vec<u8> = Vec::new();
    while out.len() < len {
        let d = md5(&[prev.as_slice(), password, salt].concat());
        out.extend_from_slice(&d);
        prev = d.to_vec();
    }
    out.truncate(len);
    Secret(out)
}

fn hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

pub(super) fn decrypt(block: &Block, password: Option<&[u8]>) -> Result<PrivateKey, Error> {
    if block.header("Proc-Type") != Some(PROC_TYPE_ENCRYPTED) {
        return Err(Error::Pem);
    }
    let (cipher, iv_hex) =
        block.header("DEK-Info").and_then(|v| v.split_once(',')).ok_or(Error::Pem)?;
    let iv = hex(iv_hex.trim()).ok_or(Error::Pem)?;
    let password = password.ok_or(Error::Decrypt)?;
    let (key_len, iv_len) = match cipher.trim() {
        "AES-128-CBC" => (16, 16),
        "AES-192-CBC" => (24, 16),
        "AES-256-CBC" => (32, 16),
        "DES-EDE3-CBC" => (24, des::BLOCK_LEN),
        _ => return Err(Error::UnsupportedAlgorithm),
    };
    if iv.len() != iv_len {
        return Err(Error::Pem);
    }
    let key = bytes_to_key(password, &iv[..SALT_LEN], key_len);
    let plain = if iv_len == des::BLOCK_LEN {
        let k = des::TripleDes::new(&key.0).ok().ok_or(Error::Decrypt)?;
        let mut iv8 = [0u8; des::BLOCK_LEN];
        iv8.copy_from_slice(&iv);
        des::cbc_decrypt(&k, &iv8, &block.der)
    } else {
        let aes = Aes::new(&key.0).ok().ok_or(Error::Decrypt)?;
        let mut iv16 = [0u8; 16];
        iv16.copy_from_slice(&iv);
        modes::cbc_decrypt(&aes, &iv16, &block.der)
    };
    let plain = Secret(plain.ok().ok_or(Error::Decrypt)?);
    // A wrong password that happens to leave valid padding still fails to parse.
    let key = match block.label.as_str() {
        pem::label::RSA_PRIVATE_KEY => PrivateKey::from_pkcs1(&plain.0),
        pem::label::EC_PRIVATE_KEY => PrivateKey::from_sec1(&plain.0),
        pem::label::PRIVATE_KEY => PrivateKey::from_pkcs8(&plain.0),
        _ => return Err(Error::Pem),
    };
    key.ok().ok_or(Error::Decrypt)
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    fn block(headers: &[(&str, &str)], label: &str) -> Block {
        Block {
            label: label.into(),
            der: vec![0; 32],
            headers: headers.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }

    #[test]
    fn malformed_headers() {
        let iv16 = "00112233445566778899AABBCCDDEEFF";
        let pw = Some(&b"pw"[..]);
        let case = |h: &[(&str, &str)], label: &str| decrypt(&block(h, label), pw).err();
        assert_eq!(case(&[("Proc-Type", "4,MIC-ONLY")], "RSA PRIVATE KEY"), Some(Error::Pem));
        assert_eq!(case(&[("Proc-Type", "4,ENCRYPTED")], "RSA PRIVATE KEY"), Some(Error::Pem));
        let dek = |v: &'static str| [("Proc-Type", "4,ENCRYPTED"), ("DEK-Info", v)];
        assert_eq!(case(&dek("AES-128-CBC,0G"), "RSA PRIVATE KEY"), Some(Error::Pem));
        assert_eq!(case(&dek("AES-128-CBC,001"), "RSA PRIVATE KEY"), Some(Error::Pem));
        assert_eq!(case(&dek("AES-128-CBC,0011"), "RSA PRIVATE KEY"), Some(Error::Pem));
        assert_eq!(
            case(&dek("DES-CBC,0011223344556677"), "RSA PRIVATE KEY"),
            Some(Error::UnsupportedAlgorithm)
        );
        let aes = format!("AES-128-CBC,{iv16}");
        let h = [("Proc-Type", "4,ENCRYPTED"), ("DEK-Info", aes.as_str())];
        assert_eq!(decrypt(&block(&h, "RSA PRIVATE KEY"), None).err(), Some(Error::Decrypt));
        // Garbage decrypts to bad padding or to something that is not a key, whatever the label.
        for label in ["RSA PRIVATE KEY", "EC PRIVATE KEY", "PRIVATE KEY"] {
            assert_eq!(case(&h, label), Some(Error::Decrypt));
        }
        // Padding that happens to be valid under an unknown label.
        let key = bytes_to_key(b"pw", &[0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77], 16);
        let aes_c = Aes::new(&key.0).expect("the test input is valid");
        let iv: [u8; 16] = hex(iv16)
            .expect("the test input is valid")
            .try_into()
            .expect("the test input is valid");
        let mut b = block(&h, "OTHER KEY");
        b.der = modes::cbc_encrypt(&aes_c, &iv, b"x");
        assert_eq!(decrypt(&b, pw).err(), Some(Error::Pem));
        assert_eq!(bytes_to_key(b"", b"", 40).0.len(), 40);
    }
}
