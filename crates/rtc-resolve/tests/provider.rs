//! The tree in memory that tests and fuzzing resolve over: files, folders and symbolic links with Linux's rules.

use rtc_resolve::provider::{Entry, MemoryProvider, SourceProvider};

fn tree() -> MemoryProvider {
    let mut p = MemoryProvider::default();
    p.insert_file("/p/src/a.ts", b"a".to_vec());
    p.insert_dir("/p/empty");
    p.insert_link("/p/rel", "src/a.ts");
    p.insert_link("/p/abs", "/p/src");
    p.insert_link("/p/up", "../q/b.ts");
    p.insert_file("/q/b.ts", b"b".to_vec());
    p.insert_link("/p/chain", "rel");
    p.insert_link("/p/loop", "loop");
    p.insert_link("/p/dangling", "nowhere");
    p
}

#[test]
fn files_read_through_links_and_dot_parts() {
    let p = tree();
    assert_eq!(p.read("/p/src/a.ts").as_deref(), Some(&b"a"[..]));
    assert_eq!(p.read("/p/rel").as_deref(), Some(&b"a"[..]));
    assert_eq!(p.read("/p/chain").as_deref(), Some(&b"a"[..]));
    assert_eq!(p.read("/p/abs/a.ts").as_deref(), Some(&b"a"[..]));
    assert_eq!(p.read("/p/./src//a.ts").as_deref(), Some(&b"a"[..]));
    assert_eq!(p.read("/p/empty/../src/a.ts").as_deref(), Some(&b"a"[..]));
    assert_eq!(p.read("/p/up").as_deref(), Some(&b"b"[..]));
    assert_eq!(p.read("/p/src"), None, "a folder is not read");
    assert_eq!(p.read("/p/src/a.ts/x"), None, "a file has no children");
    assert_eq!(p.read("/p/missing"), None);
}

#[test]
fn real_paths_follow_every_link() {
    let p = tree();
    assert_eq!(p.real_path("/p/chain").as_deref(), Some("/p/src/a.ts"));
    assert_eq!(p.real_path("/p/up").as_deref(), Some("/q/b.ts"));
    assert_eq!(p.real_path("/p/abs/a.ts").as_deref(), Some("/p/src/a.ts"));
    assert_eq!(p.real_path("/").as_deref(), Some("/"));
    assert_eq!(p.real_path("/p/loop"), None, "a loop of links ends");
    assert_eq!(p.real_path("/p/dangling"), None);
}

#[test]
fn entries_list_exact_names_and_kinds() {
    let p = tree();
    let names = |dir: &str| p.entries(dir).map(|e| e.into_iter().map(|e| e.name).collect::<Vec<_>>());
    assert_eq!(names("/p/src"), Some(vec!["a.ts".to_owned()]));
    assert_eq!(names("/p/abs"), Some(vec!["a.ts".to_owned()]), "through a link to a folder");
    assert_eq!(names("/p/empty"), Some(vec![]));
    assert_eq!(names("/"), Some(vec!["p".to_owned(), "q".to_owned()]));
    assert_eq!(p.entries("/p/src/a.ts"), None, "a file has no entries");
    assert_eq!(p.entries("/nowhere"), None);
    let entries = p.entries("/p").expect("the folder");
    assert!(entries.contains(&Entry { name: "abs".to_owned(), dir: true }));
    assert!(entries.contains(&Entry { name: "rel".to_owned(), dir: false }));
    assert!(entries.contains(&Entry { name: "loop".to_owned(), dir: false }));
}

#[test]
fn inserted_paths_take_their_normal_form() {
    let mut p = MemoryProvider::default();
    p.insert_file("/p/src/Util/./util ..til/../x.ts", b"x".to_vec());
    p.insert_file("/../../top.ts", b"t".to_vec());
    p.insert_dir("/");
    let names = |dir: &str| p.entries(dir).map(|e| e.into_iter().map(|e| e.name).collect::<Vec<_>>());
    assert_eq!(names("/p/src/Util"), Some(vec!["x.ts".to_owned()]), "the folder that `..` cancels is not made");
    assert_eq!(names("/"), Some(vec!["p".to_owned(), "top.ts".to_owned()]));
    assert_eq!(p.read("/top.ts").as_deref(), Some(&b"t"[..]));
}

#[test]
fn a_deep_tree_is_walked_in_time_linear_in_its_paths() {
    // A path of 2,000 folders: each step of a resolution is one lookup by name, where the first provider rebuilt and
    // looked up the whole path at every step and took minutes for this tree (found by the `module_resolution` fuzz
    // target as a timeout).
    const DEPTH: usize = 2_000;
    let mut provider = MemoryProvider::default();
    let folders: Vec<String> = (0..DEPTH).map(|i| format!("d{i}")).collect();
    let deepest = format!("/p/{}", folders.join("/"));
    provider.insert_file(&format!("{deepest}/f.ts"), b"x".to_vec());
    let started = std::time::Instant::now();
    let mut dir = "/p".to_owned();
    for folder in &folders {
        let listed = provider.entries(&dir).expect("a folder");
        assert_eq!(listed, vec![Entry { name: folder.clone(), dir: true }]);
        dir = format!("{dir}/{folder}");
        assert_eq!(provider.real_path(&dir).as_deref(), Some(dir.as_str()));
    }
    assert_eq!(provider.read(&format!("{deepest}/f.ts")), Some(b"x".to_vec()));
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
}

#[test]
fn a_file_or_a_link_hides_what_was_added_under_its_path_until_it_is_a_folder_again() {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/a/b", b"b".to_vec());
    provider.insert_file("/a", b"a".to_vec());
    assert_eq!(provider.read("/a/b"), None);
    assert_eq!(provider.entries("/a"), None);
    assert_eq!(provider.entries("/"), Some(vec![Entry { name: "a".to_owned(), dir: false }]));
    provider.insert_dir("/a");
    assert_eq!(provider.read("/a/b"), Some(b"b".to_vec()));
    provider.insert_dir("/t");
    provider.insert_link("/a", "/t");
    assert_eq!(provider.read("/a/b"), None);
    assert_eq!(
        provider.entries("/"),
        Some(vec![Entry { name: "a".to_owned(), dir: true }, Entry { name: "t".to_owned(), dir: true },])
    );
    assert_eq!(provider.real_path("/a/../a"), Some("/t".to_owned()));
}
