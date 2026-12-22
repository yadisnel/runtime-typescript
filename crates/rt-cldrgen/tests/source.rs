//! The reader of ZIP archives.

use std::path::Path;

use rt_cldrgen::source::{Archive, Source as _};

/// An archive with one member of `method` and its `data`, which says it has `size` bytes when read.
fn archive(name: &str, method: u16, data: &[u8], size: u32) -> Vec<u8> {
    let (len, name_len) = (u32::try_from(data.len()).unwrap(), u16::try_from(name.len()).unwrap());
    let mut out = b"PK\x03\x04".to_vec();
    out.extend([0; 22]);
    out.extend(name_len.to_le_bytes());
    out.extend([0; 2]);
    out.extend(name.as_bytes());
    out.extend(data);
    let directory = u32::try_from(out.len()).unwrap();
    out.extend(b"PK\x01\x02\0\0\0\0\0\0");
    out.extend(method.to_le_bytes());
    out.extend([0; 8]);
    out.extend(len.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(name_len.to_le_bytes());
    out.extend([0; 16]);
    out.extend(name.as_bytes());
    out.extend(b"PK\x05\x06\0\0\0\0\0\0\x01\0\0\0\0\0");
    out.extend(directory.to_le_bytes());
    out.extend([0; 2]);
    out
}

#[test]
fn members_are_read_stored_and_compressed() {
    let stored = Archive::new(archive("a/b.txt", 0, "\u{feff}ñ".as_bytes(), 5)).unwrap();
    assert_eq!(stored.names(), ["a/b.txt"]);
    assert_eq!(stored.read("a/b.txt").unwrap(), "ñ");
    assert_eq!(stored.read("c").unwrap_err(), "no file c");
    let text = "text ".repeat(100);
    let deflated =
        Archive::new(archive("x", 8, &rt_deflate::deflate(text.as_bytes(), 6), 500)).unwrap();
    assert_eq!(deflated.read("x").unwrap(), text);
}

#[test]
fn damaged_archives_are_errors() {
    assert_eq!(Archive::new(b"text".to_vec()).unwrap_err(), "not a ZIP archive");
    let good = archive("x", 0, b"text", 4);
    for cut in 0..good.len() {
        assert!(Archive::new(good[..cut].to_vec()).is_err(), "{cut}");
    }
    for (method, data, size) in [(0, &b"text"[..], 5), (8, b"\xff\xff", 4), (12, b"text", 4)] {
        let e = Archive::new(archive("x", method, data, size)).unwrap().read("x").unwrap_err();
        assert_eq!(e, "x: the archive does not read");
    }
    let e = Archive::new(archive("x", 0, b"\xff", 1)).unwrap().read("x").unwrap_err();
    assert_eq!(e, "x: not UTF-8");
    assert!(
        Archive::open(Path::new("/no/such/archive.zip"))
            .unwrap_err()
            .starts_with("/no/such/archive.zip: ")
    );
}
