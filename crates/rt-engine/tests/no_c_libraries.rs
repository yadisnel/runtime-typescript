//! The engine links no C library besides the libc and keeps none of the modules removed from the
//! copy (002 FR-003, FR-004): no `#[link]` attribute, no C function of gnutls, c-ares, DPDK or
//! hwloc, no `pkg-config` in the build script, and no file of the native network stack, the RPC,
//! LZ4 or scollectd. Comments may still name those libraries; the checks read code only.

rt_engine::use_engine_allocator!();

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("readable source tree").flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The text of a Rust file with its `//` comments removed (enough for these patterns, which never
/// appear inside string literals of the engine).
fn code(path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("readable file");
    text.lines().map(|line| line.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn no_link_attribute_and_no_c_function_of_a_removed_library() {
    let mut files = Vec::new();
    for dir in ["src", "tests", "benches", "examples"] {
        rust_files(&crate_root().join(dir), &mut files);
    }
    let mut found = Vec::new();
    // This file names the patterns it looks for.
    for file in files.iter().filter(|f| !f.ends_with("tests/no_c_libraries.rs")) {
        let code = code(file);
        if code.contains("#[link(") {
            found.push(format!("{}: #[link]", file.display()));
        }
        for prefix in ["fn gnutls_", "fn ares_", "fn rte_", "fn hwloc_"] {
            if code.contains(prefix) {
                found.push(format!("{}: {prefix}", file.display()));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_build_script_runs_no_pkg_config() {
    assert!(!code(&crate_root().join("build.rs")).contains("pkg-config"));
}

#[test]
fn the_removed_modules_are_gone() {
    let engine = crate_root().join("src/engine");
    for module in [
        "net/native_stack.rs",
        "net/tcp.rs",
        "net/ip.rs",
        "net/arp.rs",
        "net/dhcp.rs",
        "net/ethernet.rs",
        "net/virtio.rs",
        "net/dpdk.rs",
        "net/tls.rs",
        "net/dns.rs",
        "net/md5.rs",
        "core/dpdk_rte.rs",
        "core/scollectd.rs",
        "rpc",
        "lz4",
        "lz4.rs",
    ] {
        assert!(!engine.join(module).exists(), "{module} is still in the engine");
    }
}
