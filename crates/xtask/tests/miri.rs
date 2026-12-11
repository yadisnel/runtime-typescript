//! FR-012 with the real tool: Miri, on the pinned nightly, reports an out-of-bounds read in a fixture crate, and
//! passes the fixed version.

use std::fs;
use std::path::PathBuf;

use xtask::gates::{self, Step, System};

fn fixture(tag: &str, body: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-miri-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("dir");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .expect("toml");
    let lib = format!("#[cfg(test)]\nmod tests {{\n    #[test]\n    fn read() {{\n{body}\n    }}\n}}\n");
    fs::write(root.join("src/lib.rs"), lib).expect("lib");
    root
}

fn miri(root: &std::path::Path) -> Result<(), String> {
    let toolchain = format!("+{}", gates::NIGHTLY);
    gates::run_all(&mut System, &[Step::new("cargo", &[&toolchain, "miri", "test", "--lib"], root)])
}

#[test]
fn miri_catches_an_out_of_bounds_read() {
    let bad = fixture(
        "bad",
        "        let v = [1u8, 2, 3];\n        let p = v.as_ptr();\n        let _x = unsafe { *p.add(3) };",
    );
    assert!(miri(&bad).is_err());
    let good = fixture(
        "good",
        "        let v = [1u8, 2, 3];\n        let p = v.as_ptr();\n        assert_eq!(unsafe { *p.add(2) }, 3);",
    );
    assert_eq!(miri(&good), Ok(()));
    let _ = fs::remove_dir_all(bad);
    let _ = fs::remove_dir_all(good);
}
