//! The archive of a package, and the folders where packages stay.

use std::fs;

use rt_compress::zstd;
use rt_pkg::archive::{CHECKSUM, Files, Links, MAX_ARCHIVE, checksum, pack, tree_checksum, unpack, untar};
use rt_pkg::store;

use rt_pkg_test::{Folder, files};

fn some() -> Files {
    files(&[("rt.toml", "[package]"), ("src/mod.ts", "export {};\n"), ("src/empty.ts", "")])
}

#[test]
fn an_archive_gives_its_files_back_and_is_always_the_same() {
    let archive = pack(&some()).expect("an archive");
    assert_eq!(archive, pack(&some()).expect("an archive"));
    assert_eq!(unpack(&archive).expect("the files"), some());
}

#[test]
fn a_long_path_is_cut_between_two_folders() {
    let long = format!("{}/{}", "f".repeat(150), "n".repeat(100));
    let one = Files::from([(long.clone(), vec![1])]);
    assert_eq!(unpack(&pack(&one).expect("an archive")).expect("the files"), one);
    let uncut = Files::from([("n".repeat(101), vec![1])]);
    assert!(pack(&uncut).expect_err("too long").contains("longer than an archive holds"));
}

#[test]
fn the_system_reads_an_archive() {
    let folder = Folder::new(&[]);
    let tar = zstd::decompress(&pack(&some()).expect("an archive"), 1 << 20).expect("a tar");
    fs::write(folder.0.join("one.tar"), tar).expect("the file");
    let tar = |line: &[&str]| {
        let output = std::process::Command::new("tar").current_dir(&folder.0).args(line).output().expect("tar runs");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("UTF-8")
    };
    assert_eq!(tar(&["-tf", "one.tar"]), "rt.toml\nsrc/empty.ts\nsrc/mod.ts\n");
    tar(&["-xf", "one.tar"]);
    assert_eq!(folder.read("src/mod.ts"), "export {};\n");
}

#[test]
fn a_path_that_leaves_the_package_or_that_some_system_does_not_take_is_refused() {
    for (path, why) in [
        ("../a", "leads out"),
        ("/a", "leads out"),
        ("a//b", "leads out"),
        ("a/./b", "leads out"),
        ("", "is empty"),
        ("a\\b", "not every system"),
        ("c:a", "not every system"),
        ("a\nb", "not every system"),
    ] {
        let found = pack(&Files::from([(path.to_owned(), Vec::new())])).expect_err(path);
        assert!(found.contains(why), "{path:?}: {found}");
    }
    assert!(pack(&Files::from([("a".repeat(256), Vec::new())])).is_err());
    assert!(pack(&files(&[("a/B", ""), ("A/b", "")])).expect_err("the case").contains("differ only in case"));
    assert!(pack(&files(&[("a", ""), ("A/b", "")])).expect_err("both").contains("a file and a folder"));
}

/// The tar of an archive, changed and compressed again.
fn changed(change: impl Fn(&mut Vec<u8>)) -> Result<Files, String> {
    let mut tar = zstd::decompress(&pack(&some()).expect("an archive"), 1 << 20).expect("a tar");
    change(&mut tar);
    unpack(&zstd::compress(&tar))
}

/// Writes the sum of the first header again.
fn sum(tar: &mut [u8]) {
    tar[148..156].copy_from_slice(b"        ");
    let sum: u32 = tar[..512].iter().map(|byte| u32::from(*byte)).sum();
    tar[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}

#[test]
fn a_wrong_archive_says_what_is_wrong() {
    let kind = |kind: u8| {
        changed(|tar| {
            tar[156] = kind;
            sum(tar);
        })
    };
    assert_eq!(kind(b'2'), Err("has something that is not a file: `rt.toml`".to_owned()));
    assert_eq!(kind(b'1'), Err("has something that is not a file: `rt.toml`".to_owned()));
    assert_eq!(kind(0), Ok(some()));
    assert!(changed(|tar| tar[0] = b'R').expect_err("the sum").contains("sum of a header"));
    assert!(changed(|tar| tar.truncate(700)).expect_err("cut").contains("ends too soon"));
    assert!(changed(|tar| tar.truncate(100)).expect_err("cut").contains("ends too soon"));
    let size = changed(|tar| {
        tar[124] = b'9';
        sum(tar);
    });
    assert!(size.expect_err("the size").contains("not a number"));
    let twice = changed(|tar| {
        let first = tar[..1024].to_vec();
        tar.splice(0..0, first);
    });
    assert_eq!(twice, Err("has the file `rt.toml` twice".to_owned()));
    let name = changed(|tar| {
        tar[0] = 0xff;
        sum(tar);
    });
    assert!(name.expect_err("the name").contains("not UTF-8"));
    assert!(unpack(b"text").expect_err("not zstd").contains("wrong archive"));
    assert!(unpack(&vec![0; MAX_ARCHIVE + 1]).expect_err("too big").contains("20 MiB"));
}

#[test]
fn an_extended_header_gives_the_path_of_the_next_file() {
    let with = |records: &[u8]| {
        let mut tar = zstd::decompress(&pack(&some()).expect("an archive"), 1 << 20).expect("a tar");
        let mut extended = tar[..512].to_vec();
        extended[156] = b'x';
        extended[124..136].copy_from_slice(format!("{:011o}\0", records.len()).as_bytes());
        sum(&mut extended);
        extended.extend_from_slice(records);
        extended.resize(1024, 0);
        tar.splice(0..0, extended);
        untar(&tar, Links::Refused).map(|files| files.into_keys().collect::<Vec<_>>())
    };
    let wanted = ["long/one", "src/empty.ts", "src/mod.ts"].map(str::to_owned).to_vec();
    assert_eq!(with(b"17 path=long/one\n"), Ok(wanted.clone()));
    assert_eq!(with(b"7 x=\xff\xfe\n17 path=long/one\n"), Ok(wanted), "the value of another key may be any bytes");
    for wrong in [b"17 path=long/one ".as_slice(), b"99 path=a\n", b"path=a\n", b"1 path=a\n", b"10 path=\xff\n"] {
        assert!(with(wrong).expect_err("a wrong header").contains("an extended header"), "{wrong:?}");
    }
}

#[test]
fn a_checksum_tells_every_tree_from_the_others() {
    let sum = checksum(b"abc");
    assert_eq!(sum, format!("{CHECKSUM}ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    let trees = [files(&[("a", "bc")]), files(&[("ab", "c")]), files(&[("a", "b"), ("c", "")]), files(&[])];
    let sums: std::collections::BTreeSet<String> = trees.iter().map(tree_checksum).collect();
    assert_eq!(sums.len(), trees.len());
}

#[test]
fn a_stored_package_is_known_to_be_whole() {
    let folder = Folder::new(&[]);
    let place = store::folder(&folder.0, "sha256:abc");
    assert_eq!(place, folder.0.join("packages/abc"));
    assert!(!store::holds(&place, "sha256:abc"));
    store::put(&place, "sha256:abc", &some()).expect("it is stored");
    assert!(store::holds(&place, "sha256:abc") && !store::holds(&place, "sha256:abd"));
    assert_eq!(store::files(&place).expect("the files"), some());

    fs::write(place.join("src/mod.ts"), "changed").expect("the file");
    assert!(!store::holds(&place, "sha256:abc"));
    store::put(&place, "sha256:abc", &some()).expect("it is stored again");
    assert!(store::holds(&place, "sha256:abc"));
    fs::write(place.join("more.ts"), "").expect("the file");
    assert!(!store::holds(&place, "sha256:abc"));
    std::os::unix::fs::symlink("rt.toml", place.join("link")).expect("a link");
    assert!(store::files(&place).expect_err("a link").to_string().contains("is not a file"));
    assert_eq!(fs::read_dir(folder.0.join("packages")).expect("the folder").count(), 1);
}

#[test]
fn a_package_that_cannot_be_stored_leaves_nothing() {
    let folder = Folder::new(&[("packages", "a file")]);
    assert!(store::put(&store::folder(&folder.0, "sha256:abc"), "sha256:abc", &some()).is_err());
    assert_eq!(fs::read_dir(&folder.0).expect("the folder").count(), 1);
}

#[test]
fn a_package_that_brings_the_mark_of_the_store_is_stored() {
    let folder = Folder::new(&[]);
    let place = store::folder(&folder.0, "sha256:abc");
    store::put(&place, "sha256:abc", &files(&[("rt.toml", "a"), (".rt-package", "of another")])).expect("it is stored");
    assert!(store::holds(&place, "sha256:abc"));
}
