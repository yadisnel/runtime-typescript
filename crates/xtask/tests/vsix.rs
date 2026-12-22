//! `cargo xtask vsix` over a small extension (064 FR-005).

use std::path::PathBuf;

use xtask::vsix::pack;

const MANIFEST: &str = r#"{"name":"rt","displayName":"rt & more","description":"Checks","version":"0.1.0","publisher":"yadisnel","engines":{"vscode":"^1.90.0"},"main":"./extension.js"}"#;

/// A repository with an extension; removed at the end of the test.
struct Repository(PathBuf);

impl Repository {
    fn new(name: &str, manifest: &str, script: &str) -> Self {
        let repository = Self(std::env::temp_dir().join(format!("rt-vsix-{}-{name}", std::process::id())));
        repository.write("LICENSE", "MIT\n");
        repository.write("editors/vscode/package.json", manifest);
        repository.write("editors/vscode/extension.js", script);
        repository.write("editors/vscode/syntaxes/sql.json", "{}");
        repository.write("editors/vscode/.hidden", "no");
        repository
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(path, text).expect("the file");
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A little-endian number of `N` bytes.
fn number<const N: usize>(bytes: &[u8], at: usize) -> usize {
    bytes[at..at + N].iter().rev().fold(0, |n, byte| n << 8 | usize::from(*byte))
}

/// The names and the contents of an archive, read from its directory at the end as a reader does.
fn unpacked(zip: &[u8]) -> Vec<(String, String)> {
    let end = zip.len() - 22;
    assert_eq!(&zip[end..end + 4], b"PK\x05\x06");
    let mut at = number::<4>(zip, end + 16);
    (0..number::<2>(zip, end + 10))
        .map(|_| {
            assert_eq!(&zip[at..at + 4], b"PK\x01\x02");
            let (crc, size, name) = (number::<4>(zip, at + 16), number::<4>(zip, at + 24), number::<2>(zip, at + 28));
            let local = number::<4>(zip, at + 42);
            let text = |from: usize, length: usize| String::from_utf8(zip[from..from + length].to_vec()).expect("text");
            let found = text(at + 46, name);
            assert_eq!((&zip[local..local + 4], text(local + 30, name)), (&b"PK\x03\x04"[..], found.clone()));
            let contents = text(local + 30 + name, size);
            assert_eq!(rt_hash::crc32(contents.as_bytes()) as usize, crc);
            at += 46 + name;
            (found, contents)
        })
        .collect()
}

#[test]
fn the_package_has_the_files_and_what_the_editor_reads_of_them() {
    let repository = Repository::new("right", MANIFEST, "const vscode = require(\"vscode\");\n");
    let packed = pack(&repository.0, "0.1.0").expect("a package");
    assert_eq!(packed, repository.0.join("target/vsix/rt-0.1.0.vsix"));
    let zip = std::fs::read(&packed).expect("the package");
    let files = unpacked(&zip);
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    let expected = [
        "[Content_Types].xml",
        "extension.vsixmanifest",
        "extension/LICENSE.txt",
        "extension/extension.js",
        "extension/package.json",
        "extension/syntaxes/sql.json",
    ];
    assert_eq!(names, expected);
    assert!(files[1].1.contains(r#"<Identity Language="en-US" Id="rt" Version="0.1.0" Publisher="yadisnel"/>"#));
    assert!(files[1].1.contains("<DisplayName>rt &amp; more</DisplayName>"));
    assert!(files[1].1.contains(r#"Id="Microsoft.VisualStudio.Code.Engine" Value="^1.90.0""#));
    assert_eq!(files[4].1, MANIFEST);
    pack(&repository.0, "0.1.0").expect("a package");
    assert_eq!(std::fs::read(&packed).expect("the package"), zip, "the same files give the same bytes");
}

#[test]
fn an_extension_that_needs_npm_is_not_packed() {
    let needs = MANIFEST.replace("\"main\"", "\"dependencies\":{},\"main\"");
    let wrong = [
        ("manifest", needs.as_str(), "", "package.json"),
        ("script", MANIFEST, "require('left-pad')", "extension.js"),
        ("version", &MANIFEST.replace("0.1.0", "0.2.0"), "", "0.2.0"),
        ("field", &MANIFEST.replace("publisher", "author"), "", "publisher"),
        ("json", "{", "", "JSON"),
    ];
    for (name, manifest, script, shown) in wrong {
        let repository = Repository::new(name, manifest, script);
        let error = pack(&repository.0, "0.1.0").expect_err(name);
        assert!(error.contains(shown), "{name}: {error}");
    }
}
