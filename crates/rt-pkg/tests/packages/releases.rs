//! The releases of the toolchain: their manifest and its signature, and the versions that a person has.

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rt_crypto::curve25519::Ed25519KeyPair;
use rt_pkg::archive::Files;
use rt_pkg::http::Client;
use rt_pkg::installed::{Done, Failure, Home, Source, Which, is_older};
use rt_pkg::release::{
    Archive, Entry, Key, MANIFEST, Manifest, SIGNATURE, archive_name, is_day, keys, keys_of, pack, unhex,
};
use rt_pkg_test::{Folder, files, serve};

const SEED: [u8; 32] = [7; 32];
const HOST: &str = "linux-arm64";
const DAY: &str = "2026-12-29";

fn key() -> Key {
    let public = Ed25519KeyPair::from_seed(&SEED).public_key();
    Key { name: "test".to_owned(), public, from: "2026-01-01".to_owned(), until: "2027-12-31".to_owned() }
}

/// The files of a toolchain, whose `rt` says its version.
fn toolchain(version: &str) -> Files {
    files(&[("bin/rt", version), ("std/http/mod.ts", "export {};\n"), ("lib/rt/linux-x64-musl/librt_runtime.a", "!")])
}

/// A release: its manifest and its archive.
fn release(version: &str) -> (Manifest, Vec<u8>) {
    let (bytes, archive) = pack(&archive_name(version, HOST), &toolchain(version)).expect("an archive");
    let text = str::to_owned;
    (Manifest { version: text(version), date: text(DAY), key: String::new(), archives: vec![archive] }, bytes)
}

/// The versions of a machine whose `rt` is `versions[0]`.
fn home(versions: &[&str]) -> (Folder, Home, PathBuf) {
    let folder = Folder::new(&[("bin/.keep", "")]);
    for version in versions {
        folder.write(&format!("{version}/bin/rt"), version);
    }
    let link = folder.0.join("bin/rt");
    symlink(format!("../{}/bin/rt", versions[0]), &link).expect("a link");
    let home = Home::of(&folder.0.join(versions[0])).expect("an installation");
    (folder, home, link)
}

/// A server with some files, which writes down the paths that it is asked for.
fn published(shelf: Vec<(String, Vec<u8>)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let address = serve(move |request| {
        let path = request.line.split(' ').nth(1).unwrap_or_default().to_owned();
        seen.lock().expect("the paths").push(path.clone());
        let found = shelf.iter().find(|(place, _)| *place == path);
        found.map_or((404, Vec::new(), Vec::new()), |(_, bytes)| (200, Vec::new(), bytes.clone()))
    });
    (address, asked)
}

/// The files of a release at a place of the server.
fn shelf(place: &str, version: &str) -> Vec<(String, Vec<u8>)> {
    let (manifest, archive) = release(version);
    let name = manifest.archives[0].name.clone();
    let (text, signature) = manifest.signed(&SEED, &key()).expect("a signature");
    let at = |name: &str| format!("{place}/{name}");
    // The archive is in the place of its version, also for a channel.
    let archive = (format!("/download/v{version}/{name}"), archive);
    vec![(at(MANIFEST), text.into_bytes()), (at(SIGNATURE), signature.to_vec()), archive]
}

fn upgrade(home: &Home, address: &str, which: &Which) -> Result<Done, Failure> {
    let keys = [key()];
    home.upgrade(&mut Client::new().expect("a client"), &Source { address, keys: &keys }, which, HOST)
}

fn changed(from: &str, to: &str) -> Done {
    Done::Changed { from: from.to_owned(), to: to.to_owned() }
}

fn refused(done: Result<Done, Failure>) -> String {
    match done {
        Err(Failure::Refused(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_same_files_are_the_same_archive_with_programs_that_run() {
    let (one, two) = (release("0.2.0"), release("0.2.0"));
    assert_eq!((&one.0, &one.1), (&two.0, &two.1));
    let tar = rt_compress::zstd::decompress(&one.1, 1 << 20).expect("a tar file");
    let mode = |path: &str| {
        let at = tar.windows(path.len()).position(|bytes| bytes == path.as_bytes()).expect("the file");
        String::from_utf8_lossy(&tar[at + 100..at + 107]).into_owned()
    };
    assert_eq!((mode("bin/rt"), mode("std/http/mod.ts")), ("0000755".to_owned(), "0000644".to_owned()));
}

#[test]
fn a_manifest_reads_back_and_has_one_line_for_each_file() {
    let (manifest, _) = release("0.2.0");
    let text = manifest.text();
    assert_eq!(Manifest::parse(text.as_bytes()), Ok(manifest.clone()));
    let archive = &manifest.archives[0];
    let line =
        format!("{{\"name\": \"{}\", \"sha256\": \"{}\", \"size\": {}, ", archive.name, archive.sum, archive.size);
    assert!(text.lines().any(|found| found.trim_start().starts_with(&line)), "{text}");
    assert_eq!(text.matches("\"path\": ").count(), 3);
    assert_eq!(manifest.archive(HOST), Some(archive));
    assert_eq!(manifest.archive("linux-x64"), None);
}

#[test]
fn a_wrong_manifest_says_what_is_wrong() {
    let (manifest, _) = release("0.2.0");
    let text = manifest.text();
    let told = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        Manifest::parse(text.replace(from, to).as_bytes()).expect_err("an error")
    };
    assert_eq!(told("\"version\": \"0.2.0\"", "\"version\": \"new\\n\""), "the manifest has a wrong version: `new\\n`");
    assert_eq!(told("\"version\"", "\"v\""), "the manifest has no text in `version`");
    assert_eq!(told(DAY, "29-12-2026"), "the manifest has a wrong date");
    assert_eq!(told("\"archives\"", "\"a\""), "the manifest has no list in `archives`");
    assert_eq!(told("\"files\"", "\"f\""), "the manifest has no list in `files`");
    assert_eq!(told("\"size\"", "\"s\""), "the manifest has no number in `size`");
    assert_eq!(told("\"path\"", "\"p\""), "the manifest has no text in `path`");
    assert!(told("{", "").starts_with("the manifest is not JSON: "));
}

#[test]
fn every_changed_byte_of_a_manifest_or_its_signature_is_noticed() {
    let (text, signature) = release("0.2.0").0.signed(&SEED, &key()).expect("a signature");
    let keys = [key()];
    let manifest = Manifest::verified(text.as_bytes(), &signature, &keys).expect("a manifest");
    assert_eq!((manifest.version.as_str(), manifest.key.as_str()), ("0.2.0", "test"));
    for at in 0..text.len() {
        let mut other = text.clone().into_bytes();
        other[at] ^= 1;
        assert!(Manifest::verified(&other, &signature, &keys).is_err(), "byte {at}");
    }
    for at in 0..signature.len() {
        let mut other = signature;
        other[at] ^= 1;
        assert!(Manifest::verified(text.as_bytes(), &other, &keys).is_err(), "byte {at} of the signature");
    }
}

#[test]
fn a_key_signs_only_its_days_and_only_its_own_name() {
    let sign = |key: &Key| release("0.2.0").0.signed(&SEED, key).map(|_| ());
    let first = Key { from: DAY.to_owned(), until: DAY.to_owned(), ..key() };
    assert_eq!(sign(&first), Ok(()));
    let days = |from: &str, until: &str| Key { from: from.to_owned(), until: until.to_owned(), ..key() };
    let why = Err(format!("the key `test` does not sign releases of {DAY}"));
    assert_eq!(sign(&days("2026-12-30", "2027-12-31")), why);
    assert_eq!(sign(&days("2026-01-01", "2026-12-28")), why);
    assert_eq!(sign(&Key { public: [1; 32], ..key() }), Err("the signature of the manifest is wrong".to_owned()));
    let (text, signature) = release("0.2.0").0.signed(&SEED, &key()).expect("a signature");
    let other = Key { name: "other".to_owned(), ..key() };
    let told = Manifest::verified(text.as_bytes(), &signature, &[other]);
    assert_eq!(told, Err("no key of this rt is `test`, the one of the manifest".to_owned()));
}

#[test]
fn a_list_of_keys_has_a_line_for_each_one() {
    let line = key().line();
    assert_eq!(keys_of(&format!("# a comment\n\n{line}\n")), Ok(vec![key()]));
    let sum = "0".repeat(64);
    let wrong = [
        "test".to_owned(),
        format!("{line} more"),
        format!("test {} 2026-01-01 2026-12-31", &sum[1..]),
        format!("test {}g 2026-01-01 2026-12-31", &sum[1..]),
        format!("test {sum} 2026-01-01 31-12-2026"),
        format!("test {sum} 01-01-2026 2026-12-31"),
        format!("test {sum} 2027-01-01 2026-12-31"),
    ];
    for line in wrong {
        assert_eq!(keys_of(&line), Err(format!("`{line}` is not a key of a release")));
    }
    assert!(keys().is_ok());
    assert_eq!(unhex::<2>("0aFf"), Some([10, 255]));
    assert_eq!([is_day("2026-1-01"), is_day("2026/01/01"), is_day("2026-01-01")], [false, false, true]);
}

#[test]
fn an_archive_has_only_the_files_of_the_manifest() {
    let (manifest, bytes) = release("0.2.0");
    let archive = &manifest.archives[0];
    assert_eq!(archive.unpack(&bytes), Ok(toolchain("0.2.0")));
    let why = |archive: &Archive, bytes: &[u8]| archive.unpack(bytes).expect_err("an error");
    let mut other = bytes.clone();
    other[20] ^= 1;
    let name = &archive.name;
    assert_eq!(why(archive, &other), format!("`{name}` is not the file of the manifest: its SHA-256 is another one"));
    let without = Archive { files: archive.files[1..].to_vec(), ..archive.clone() };
    assert_eq!(why(&without, &bytes), format!("`{name}` has a file that the manifest does not list: `bin/rt`"));
    let more = Entry { path: "bin/more".to_owned(), ..archive.files[0].clone() };
    let with = Archive { files: archive.files.iter().cloned().chain([more]).collect(), ..archive.clone() };
    assert_eq!(why(&with, &bytes), format!("`{name}` lacks files of the manifest"));
}

/// An archive with these bytes and the entry that describes it.
fn described(bytes: &[u8], files: &Files) -> Archive {
    let sum = rt_pkg::archive::hex(&rt_hash::sha256(bytes));
    let entry = |(path, content): (&String, &Vec<u8>)| Entry {
        path: path.clone(),
        sum: rt_pkg::archive::hex(&rt_hash::sha256(content)),
        size: content.len() as u64,
    };
    Archive { name: "a".to_owned(), sum, size: 0, files: files.iter().map(entry).collect() }
}

#[test]
fn a_file_of_an_archive_never_leaves_the_folder() {
    // The tar file is made with a path of the same length, and then changed.
    let honest = files(&[("aa/bad", "x")]);
    let tar = rt_pkg::archive::tar(&honest, |_| false).expect("a tar file");
    let mut tar = tar;
    tar[..6].copy_from_slice(b"../bad");
    let sum: u32 =
        tar[..512].iter().enumerate().map(|(at, b)| if (148..156).contains(&at) { 32 } else { u32::from(*b) }).sum();
    tar[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let bytes = rt_compress::zstd::compress(&tar);
    let archive = described(&bytes, &files(&[("../bad", "x")]));
    let why = archive.unpack(&bytes);
    assert_eq!(why, Err("`a` has a file that the manifest does not list: `../bad`".to_owned()));
    let garbage = described(b"not an archive", &honest);
    assert!(garbage.unpack(b"not an archive").is_err_and(|why| why.starts_with("`a` cannot be read: ")));
    let short = rt_compress::zstd::compress(b"short");
    let why = described(&short, &honest).unpack(&short);
    assert_eq!(why, Err("`a` has a wrong archive: it ends too soon".to_owned()));
    let twice = files(&[("a", ""), ("A", "")]);
    assert_eq!(pack("a", &twice), Err("has two files whose names differ only in case: `a`".to_owned()));
}

#[test]
fn an_upgrade_installs_the_release_and_a_rollback_goes_back() {
    let (folder, home, link) = home(&["0.1.0"]);
    let (address, asked) = published(shelf("/latest/download", "0.2.0"));
    assert_eq!(home.previous(), None);
    assert_eq!(refused(home.roll_back()), "there is no version to go back to");
    assert_eq!(upgrade(&home, &address, &Which::Stable), Ok(changed("0.1.0", "0.2.0")));
    assert_eq!(fs::read_to_string(&link).expect("rt"), "0.2.0");
    let mode = |path: &str| fs::metadata(folder.0.join(path)).expect("a file").permissions().mode() & 0o111;
    assert_eq!((mode("0.2.0/bin/rt"), mode("0.2.0/std/http/mod.ts")), (0o111, 0));
    assert_eq!((home.current(), home.previous()), (Some("0.2.0".to_owned()), Some("0.1.0".to_owned())));
    assert_eq!(upgrade(&home, &address, &Which::Stable), Ok(Done::Same("0.2.0".to_owned())));
    assert_eq!(home.roll_back(), Ok(changed("0.2.0", "0.1.0")));
    assert_eq!(fs::read_to_string(&link).expect("rt"), "0.1.0");
    // The version is here, so only the manifest is asked for.
    asked.lock().expect("the paths").clear();
    assert_eq!(upgrade(&home, &address, &Which::Stable), Ok(changed("0.1.0", "0.2.0")));
    let paths = asked.lock().expect("the paths").clone();
    assert_eq!(paths, ["/latest/download/manifest.json", "/latest/download/manifest.json.sig"]);
    assert_eq!(home.roll_back(), Ok(changed("0.2.0", "0.1.0")));
    assert_eq!(home.roll_back(), Ok(changed("0.1.0", "0.2.0")));
}

#[test]
fn a_version_in_use_that_lost_files_is_installed_again() {
    let (folder, home, link) = home(&["0.2.0", "0.1.0"]);
    let keys = [key()];
    let again =
        |address: &str| home.reinstall(&mut Client::new().expect("a client"), &Source { address, keys: &keys }, HOST);
    let library = folder.0.join("0.2.0/std/http/mod.ts");
    let (address, _) = published(shelf("/download/v0.2.0", "0.2.0"));
    // An upgrade only looks at the number of the version.
    assert_eq!(upgrade(&home, &address, &Which::Version("0.2.0".to_owned())), Ok(Done::Same("0.2.0".to_owned())));
    assert!(!library.exists());
    let (nothing, _) = published(Vec::new());
    assert_eq!(again(&nothing), Err(Failure::Refused("there is no release 0.2.0".to_owned())));
    assert_eq!(fs::read_to_string(&link).expect("rt"), "0.2.0");
    assert_eq!(again(&address), Ok(Done::Again("0.2.0".to_owned())));
    assert!(library.is_file());
    assert_eq!((home.current(), home.previous()), (Some("0.2.0".to_owned()), None));
    let entries = fs::read_dir(&folder.0).expect("the folder").flatten();
    let hidden = entries.filter(|entry| entry.file_name().to_string_lossy().starts_with('.'));
    assert_eq!(hidden.count(), 0);
}

#[test]
fn a_version_and_the_channel_nightly_have_their_own_places() {
    let (_folder, home, _) = home(&["0.3.0", "0.1.0"]);
    let places =
        [("/download/v0.2.0", "0.2.0"), ("/download/nightly", "0.4.0-nightly.1"), ("/download/v0.9.0", "0.2.0")];
    let (address, asked) = published(places.iter().flat_map(|(place, version)| shelf(place, version)).collect());
    let version = |text: &str| Which::Version(text.to_owned());
    // An older version is installed when it is asked for by its number.
    assert_eq!(upgrade(&home, &address, &version("0.2.0")), Ok(changed("0.3.0", "0.2.0")));
    assert_eq!(upgrade(&home, &address, &Which::Nightly), Ok(changed("0.2.0", "0.4.0-nightly.1")));
    asked.lock().expect("the paths").clear();
    assert_eq!(upgrade(&home, &address, &version("0.1.0")), Ok(changed("0.4.0-nightly.1", "0.1.0")));
    assert!(asked.lock().expect("the paths").is_empty());
    let why = refused(upgrade(&home, &address, &version("0.9.0")));
    assert_eq!(why, "the release 0.9.0 has the manifest of 0.2.0");
    assert_eq!(refused(upgrade(&home, &address, &version("0.8.0"))), "there is no release 0.8.0");
}

#[test]
fn a_channel_never_goes_back_to_an_older_version() {
    let (_folder, home, _) = home(&["0.3.0"]);
    let (address, _) = published(shelf("/latest/download", "0.2.0"));
    let why = "the channel has 0.2.0, which is older than 0.3.0; `--version 0.2.0` installs it";
    assert_eq!(refused(upgrade(&home, &address, &Which::Stable)), why);
    assert_eq!(refused(upgrade(&home, &address, &Which::Nightly)), "there is no release in the channel");
    let manifest = release("0.2.0").0;
    assert_eq!([is_older(&manifest, "0.2.0"), is_older(&manifest, "")], [false, false]);
}

#[test]
fn a_release_that_is_not_right_changes_nothing() {
    let (folder, home, _) = home(&["0.1.0"]);
    let good = shelf("/latest/download", "0.2.0");
    let names = || {
        let entries = fs::read_dir(&folder.0).expect("the folder").flatten();
        let mut names: Vec<_> = entries.map(|entry| entry.file_name().into_string().expect("a name")).collect();
        names.sort();
        names
    };
    let before = names();
    for at in 0..good.len() {
        let mut bad = good.clone();
        bad[at].1[30] ^= 1;
        let (address, _) = published(bad);
        refused(upgrade(&home, &address, &Which::Stable));
        assert_eq!((home.current().as_deref(), names()), (Some("0.1.0"), before.clone()));
    }
    let address = serve(|_| (500, Vec::new(), Vec::new()));
    let why = format!("`{address}/latest/download/manifest.json` answered 500");
    assert_eq!(upgrade(&home, &address, &Which::Stable), Err(Failure::Machine(why)));
    let (address, _) = published(good);
    let keys = [key()];
    let source = Source { address: &address, keys: &keys };
    let other = home.upgrade(&mut Client::new().expect("a client"), &source, &Which::Stable, "linux-x64");
    assert_eq!(refused(other), "the release 0.2.0 has nothing for linux-x64");
}

#[test]
fn a_disk_that_fails_leaves_the_version_in_use() {
    let (folder, home, link) = home(&["0.1.0"]);
    // Something that is no installation is in the place of the version.
    folder.write("0.2.0/half", "");
    assert!(!home.has("0.2.0"));
    assert_eq!(home.add("0.2.0", &toolchain("0.2.0")), Ok(()));
    assert!(home.has("0.2.0") && !folder.0.join("0.2.0/half").exists());
    // A folder and a file with the same name.
    let clash = files(&[("bin", ""), ("bin/rt", "")]);
    assert!(matches!(home.add("0.3.0", &clash), Err(Failure::Machine(_))));
    let is_left = fs::read_dir(&folder.0).expect("the folder").flatten();
    assert!(is_left.into_iter().all(|entry| !entry.file_name().to_string_lossy().starts_with(".new-")));
    assert_eq!(fs::read_to_string(link).expect("rt"), "0.1.0");
}

#[test]
fn only_what_the_installer_put_there_changes() {
    let folder = Folder::new(&[("target/bin/rt", "")]);
    let why = Home::of(&folder.0.join("target")).expect_err("an error");
    let place = folder.0.join("target");
    let told = format!("`{}` was not installed by `install.sh`, so rt cannot change its version", place.display());
    assert_eq!(why, Failure::Refused(told));
    fs::create_dir(folder.0.join("bin")).expect("a folder");
    symlink("../target/bin/rt", folder.0.join("bin/rt")).expect("a link");
    assert!(Home::of(&place).is_err());
}
