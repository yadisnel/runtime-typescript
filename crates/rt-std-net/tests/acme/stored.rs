//! The sealed records.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use rt_random::Source;
use rt_std_crypto::random::Pool;
use rt_std_net::acme::store::{Error, Folder, StorageKey};

use crate::authority::pool;

/// A folder of the test that is removed at its end.
pub struct Place(pub PathBuf);

impl Place {
    pub fn new() -> Self {
        let name = pool().token(12).expect("a name");
        Self(std::env::temp_dir().join(format!("rt-acme-{name}")))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn storage_key(byte: char) -> StorageKey {
    StorageKey::parse(&format!("{}=", byte.to_string().repeat(43).replace('B', "A"))).expect("a key")
}

#[test]
fn a_record_is_read_with_its_key_and_its_name_only() {
    let place = Place::new();
    let folder = Folder::open(&place.0.join("a/b"), storage_key('A')).expect("a folder");
    assert_eq!(folder.read("shop.example.key"), Ok(None));
    for record in [&b"-----BEGIN PRIVATE KEY-----"[..], b"", &[7; 5000]] {
        folder.write("shop.example.key", record, &mut pool()).expect("written");
        assert_eq!(folder.read("shop.example.key").expect("a record").as_deref(), Some(record));
    }
    let file = place.0.join("a/b/shop.example.key");
    fs::copy(&file, place.0.join("a/b/other.key")).expect("copied");
    assert_eq!(folder.read("other.key"), Err(Error::Sealed));
    let other = Folder::open(&place.0.join("a/b"), StorageKey::parse(&"0".repeat(43)).expect("a key"));
    assert_eq!(other.expect("a folder").read("shop.example.key"), Err(Error::Sealed));
}

#[test]
fn the_files_have_no_secret_and_are_of_the_user() {
    let place = Place::new();
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    let secret = b"-----BEGIN PRIVATE KEY----- the secret";
    folder.write("account", secret, &mut pool()).expect("written");
    let mut count = 0;
    for entry in fs::read_dir(&place.0).expect("the folder") {
        let entry = entry.expect("a file");
        let bytes = fs::read(entry.path()).expect("its bytes");
        assert!(bytes.windows(10).all(|part| !secret.windows(10).any(|other| part == other)));
        assert_eq!(entry.metadata().expect("its mode").permissions().mode() & 0o777, 0o600);
        count += 1;
    }
    assert_eq!(count, 1);
    assert_eq!(fs::metadata(&place.0).expect("the folder").permissions().mode() & 0o777, 0o700);
}

#[test]
fn a_changed_record_is_not_read() {
    let key = storage_key('A');
    let sealed = key.seal("name", b"secret", &mut pool()).expect("sealed");
    assert_eq!(key.open("name", &sealed).as_deref().map(<[u8]>::to_vec), Ok(b"secret".to_vec()));
    assert_ne!(key.seal("name", b"secret", &mut pool()), Ok(sealed.clone()), "each one has its nonce");
    for at in 0..sealed.len() {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(key.open("name", &changed), Err(Error::Sealed), "{at}");
        assert_eq!(key.open("name", &sealed[..at]), Err(Error::Sealed), "{at}");
    }
}

#[test]
fn a_storage_key_is_the_base64_of_32_bytes() {
    let bytes = [0xfb; 32];
    for (url, end) in [(false, "\n"), (true, "")] {
        let text = rt_std_encoding::base64::encode(&bytes, url, !url).into_iter().map(char::from).collect::<String>();
        let key = StorageKey::parse(&(text + end)).expect("a key");
        assert_eq!(format!("{key:?}"), "StorageKey(Secret(32 bytes))");
    }
    for text in ["", "secret", "not base64!", &"A".repeat(42), &"A".repeat(64)] {
        assert_eq!(StorageKey::parse(text).unwrap_err(), Error::Key, "{text}");
    }
}

#[test]
fn a_name_stays_in_the_folder() {
    let place = Place::new();
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    for name in ["", ".", "..", "../x", "a/b", ".hidden", "a\0b", "a b", "ñ", &"a".repeat(256)] {
        assert_eq!(folder.write(name, b"", &mut pool()), Err(Error::Name), "{name}");
        assert_eq!(folder.read(name), Err(Error::Name), "{name}");
    }
}

#[test]
fn the_errors_of_the_system_have_their_text() {
    let place = Place::new();
    let folder = Folder::open(&place.0, storage_key('A')).expect("a folder");
    let mut empty = Pool::over(Source::from_call(|_| Err(std::io::ErrorKind::PermissionDenied.into())));
    assert_eq!(folder.write("name", b"", &mut empty), Err(Error::Random));
    fs::create_dir(place.0.join("folder")).expect("a folder");
    let error = folder.read("folder").unwrap_err();
    assert!(matches!(&error, Error::File(error) if error.code() == "EISDIR"), "{error:?}");
    assert!(error.to_string().starts_with("EISDIR"));
    fs::write(place.0.join("file"), b"").expect("a file");
    assert!(matches!(Folder::open(&place.0.join("file"), storage_key('A')), Err(Error::File(_))));
    let texts = [Error::Key, Error::Name, Error::Sealed, Error::Random].map(|error| error.to_string());
    assert!(texts.iter().all(|text| !text.is_empty()) && texts[0].contains("32 bytes"));
}
