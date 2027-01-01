//! The packages of git: the commit that each reference names, and its files.

use rt_pkg::git::Repositories;
use rt_pkg::wanted::Reference;

use rt_pkg_test::{Folder, told};

struct Repository {
    folder: Folder,
    address: String,
    first: String,
    second: String,
}

fn repository() -> Repository {
    let folder = Folder::new(&[("one/rt.toml", "first"), ("one/src/mod.ts", "a\r\n")]);
    let first = folder.commit("one");
    folder.git("one", &["tag", "--annotate", "v1", "--message", "one"]);
    folder.write("one/rt.toml", "second");
    std::os::unix::fs::symlink("rt.toml", folder.0.join("one/link")).expect("a link");
    let second = folder.commit("one");
    folder.git("one", &["branch", "next"]);
    let address = format!("file://{}", folder.0.join("one").display());
    Repository { folder, address, first, second }
}

impl Repository {
    fn open(&self, is_offline: bool) -> Repositories {
        Repositories::new(self.folder.options().cache, is_offline)
    }
}

#[test]
fn each_reference_names_a_commit() {
    let one = repository();
    let open = one.open(false);
    let commit = |reference: Reference| open.commit(&one.address, &reference).map_err(|trouble| told(&trouble));
    assert_eq!(commit(Reference::Head), Ok(one.second.clone()));
    assert_eq!(commit(Reference::Tag("v1".to_owned())), Ok(one.first.clone()));
    assert_eq!(commit(Reference::Branch("next".to_owned())), Ok(one.second.clone()));
    assert_eq!(commit(Reference::Revision(one.first[..9].to_owned())), Ok(one.first.clone()));
    assert!(commit(Reference::Tag("v2".to_owned())).expect_err("no tag").contains("v2"));
    assert!(commit(Reference::Revision("f".repeat(40))).expect_err("no commit").contains("it does not have `ffff"));
    assert!(commit(Reference::Revision("abc".to_owned())).expect_err("short").contains("fewer than 7 digits"));
    assert!(commit(Reference::Revision("--all --x".to_owned())).is_err());
}

#[test]
fn a_commit_gives_its_files_without_links_and_as_they_are() {
    let one = repository();
    let open = one.open(false);
    let files = open.files(&one.address, &one.second).expect("the files");
    let list: Vec<(&str, &[u8])> = files.iter().map(|(path, bytes)| (path.as_str(), bytes.as_slice())).collect();
    assert_eq!(list, [("rt.toml", b"second".as_slice()), ("src/mod.ts", b"a\r\n")]);

    // The copy of the cache has the first commit only when somebody asks for it.
    assert!(one.open(true).files(&one.address, &one.first).is_err());
    assert_eq!(open.files(&one.address, &one.first).expect("the files")["rt.toml"], b"first");
    assert_eq!(one.open(true).files(&one.address, &one.first).expect("the cache")["rt.toml"], b"first");
}

#[test]
fn a_moved_branch_names_another_commit() {
    let one = repository();
    let branch = Reference::Branch("next".to_owned());
    assert_eq!(one.open(false).commit(&one.address, &branch).expect("a commit"), one.second);
    one.folder.git("one", &["branch", "--force", "next", &one.first]);
    assert_eq!(one.open(true).commit(&one.address, &branch).expect("the cache"), one.second);
    assert_eq!(one.open(false).commit(&one.address, &branch).expect("a commit"), one.first);
}

#[test]
fn an_address_that_runs_something_is_refused() {
    let folder = Folder::new(&[]);
    let mark = folder.0.join("ran");
    let open = Repositories::new(folder.options().cache, false);
    for address in [format!("ext::touch {}", mark.display()), "--upload-pack=touch".to_owned()] {
        let found = told(&open.commit(&address, &Reference::Head).expect_err("refused"));
        assert!(found.contains("it is not the address of a repository"), "{found}");
    }
    let nobody = format!("file://{}", folder.0.join("none").display());
    assert!(told(&open.commit(&nobody, &Reference::Head).expect_err("none")).starts_with("dep::source: "));
    let offline = Repositories::new(folder.0.join("other"), true);
    assert!(told(&offline.commit(&nobody, &Reference::Head).expect_err("none")).contains("`--offline` was given"));
    assert!(!mark.exists());
}

#[test]
fn a_folder_with_a_long_name_keeps_it_for_itself() {
    let one = repository();
    let long = "n".repeat(120);
    one.folder.write(&format!("one/{long}/a.ts"), "a");
    one.folder.write("one/z.ts", "z");
    let commit = one.folder.commit("one");
    let files = one.open(false).files(&one.address, &commit).expect("the files");
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    assert_eq!(names, [&format!("{long}/a.ts"), "rt.toml", "src/mod.ts", "z.ts"]);
}

#[test]
fn the_files_of_a_commit_do_not_change_with_the_names_that_it_gets() {
    let one = repository();
    one.folder.write("one/.gitattributes", "v.ts export-subst\n");
    one.folder.write("one/v.ts", "// $Format:%h %D$\n");
    let commit = one.folder.commit("one");
    let open = one.open(false);
    let before = open.files(&one.address, &commit).expect("the files");
    one.folder.git("one", &["tag", "v3"]);
    open.commit(&one.address, &Reference::Tag("v3".to_owned())).expect("the tag");
    assert_eq!(open.files(&one.address, &commit).expect("the files"), before);
    assert_eq!(before["v.ts"], b"// $Format:%h %D$\n");
}

#[test]
fn an_address_may_have_a_host_of_ipv6() {
    let folder = Folder::new(&[]);
    let open = Repositories::new(folder.options().cache, true);
    let found = told(&open.commit("http://[::1]:1/a.git", &Reference::Head).expect_err("nothing there"));
    assert!(found.contains("it is not in the cache"), "{found}");
}
