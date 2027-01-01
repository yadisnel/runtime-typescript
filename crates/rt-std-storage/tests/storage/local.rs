//! The bucket of a folder.

use rt_std_storage::calls::{Operation, now};
use rt_std_storage::local::{Admission, Folder};
use rt_std_storage::s3::{Conditions, PutOptions};

use crate::buckets::{call, code, put, read, waited};

/// A folder of a test, which starts empty.
fn root(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("storage").join(name);
    if path.exists() {
        std::fs::remove_dir_all(&path).expect("an empty folder");
    }
    path.to_str().expect("a path").to_owned()
}

fn open(root: &str) -> i64 {
    now(call(Operation::OpenLocal, &[], &[root, "/_rt/storage"], b"")).expect("a bucket").numbers[0]
}

fn files(root: &str) -> usize {
    std::fs::read_dir(std::path::Path::new(root).join("data")).expect("a folder").count()
}

#[test]
fn an_object_is_kept_with_what_goes_with_it() {
    let root = root("kept");
    let bucket = open(&root);
    assert!(waited(Operation::Head, &[bucket], &["a"]).expect("no error").numbers.is_empty());
    let first = put(bucket, &["a", "text/plain", "no-store", "From", "here"], &[b"hel", b"lo"]).expect("an object");
    // A key may be the start of another one.
    put(bucket, &["a/b", "", ""], &[]).expect("an object");
    let found = waited(Operation::Get, &[bucket, -1, -1], &["a"]).expect("an object");
    assert_eq!(found.texts, ["a", &first, "text/plain", "no-store", "from", "here"]);
    let second = put(bucket, &["a", "", ""], &[b"other"]).expect("an object");
    assert_ne!(first, second);
    // Whoever was reading it has the whole one of before.
    assert_eq!((found.numbers[0], read(found.numbers[2])), (5, b"hello".to_vec()));
    let part = waited(Operation::Get, &[bucket, 1, 2], &["a"]).expect("an object");
    assert_eq!((part.numbers[0], read(part.numbers[2])), (5, b"th".to_vec()));
    assert_eq!(code(waited(Operation::Get, &[bucket, 5, 9], &["a"])), "ERR_STORAGE_OPTIONS");
    waited(Operation::Copy, &[bucket], &["a", "c"]).expect("a copy");
    assert_eq!(code(waited(Operation::Copy, &[bucket], &["none", "c"])), "ERR_STORAGE_NOT_FOUND");
    assert_eq!(files(&root), 3);
    waited(Operation::Delete, &[bucket], &["a", "none", "a/b"]).expect("no objects");
    let left = waited(Operation::Get, &[bucket, -1, -1], &["c"]).expect("an object");
    assert_eq!((read(left.numbers[2]), files(&root)), (b"other".to_vec(), 1));
}

#[test]
fn an_upload_that_does_not_end_leaves_nothing() {
    let root = root("cancelled");
    let bucket = open(&root);
    let upload = now(call(Operation::Put, &[bucket, -1], &["a", "", ""], b"")).expect("an upload").numbers[0];
    assert_eq!(files(&root), 1);
    now(call(Operation::Cancel, &[upload], &[], b"")).expect("the end");
    assert_eq!(files(&root), 0);
    for key in ["", "../a", "a/./b"] {
        assert_eq!(code(now(call(Operation::Put, &[bucket, -1], &[key, "", ""], b""))), "ERR_STORAGE_KEY");
    }
}

#[test]
fn an_object_that_cannot_be_named_leaves_no_file() {
    let root = root("unnamed");
    let bucket = open(&root);
    put(bucket, &["a", "", ""], &[b"abc"]).expect("an object");
    let objects = std::path::Path::new(&root).join("objects");
    let record = std::fs::read_dir(&objects).expect("a folder").next().expect("a record").expect("a record").path();
    let text = std::fs::read(&record).expect("a record");
    // Nobody can write a file in the place of a folder.
    std::fs::remove_dir_all(&objects).expect("no folder");
    std::fs::write(&objects, "").expect("a file");
    assert!(put(bucket, &["b", "", ""], &[b"abc"]).is_err());
    assert_eq!(files(&root), 1);
    std::fs::remove_file(&objects).expect("no file");
    std::fs::create_dir(&objects).expect("a folder");
    std::fs::write(&record, text).expect("a record");
    put(bucket, &["b", "", ""], &[b"abc"]).expect("an object");
    let others = std::fs::read_dir(&objects).expect("a folder").map(|entry| entry.expect("a record").path());
    let other = others.into_iter().find(|path| *path != record).expect("the record of `b`");
    waited(Operation::Delete, &[bucket], &["b"]).expect("no object");
    std::fs::create_dir(other).expect("a folder");
    assert!(waited(Operation::Copy, &[bucket], &["a", "b"]).is_err());
    assert_eq!(files(&root), 1);
}

#[test]
fn a_list_has_pages_and_groups() {
    let bucket = open(&root("list"));
    let list = |texts: &[&str; 3]| waited(Operation::List, &[bucket], texts).expect("a page");
    assert_eq!(list(&["", "", ""]).numbers, [0]);
    for at in 0..1002 {
        put(bucket, &[&format!("n/{at:04}"), "", ""], &[]).expect("an object");
    }
    put(bucket, &["m", "", ""], &[b"abc"]).expect("an object");
    let first = list(&["", "", ""]);
    assert_eq!((first.numbers[0], first.numbers[1], &*first.texts[0]), (1000, 3, "n/0998"));
    let second = list(&["", "", "n/0998"]);
    assert_eq!((second.numbers[0], &*second.texts[0], &*second.texts[1]), (3, "", "n/0999"));
    let groups = list(&["", "/", ""]);
    assert_eq!((groups.numbers[0], &*groups.texts[1], groups.texts[3..].to_vec()), (1, "m", vec!["n/".to_owned()]));
}

fn query(url: &str) -> Vec<(String, String)> {
    let query = url.split_once('?').expect("a query").1;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.replace("%2F", "/")))
        .collect()
}

#[test]
fn a_signed_address_is_good_for_its_request_and_its_time() {
    let folder = Folder::new(&root("signed"), "/files/");
    let limits = Admission { content_type: Some("image/png".to_owned()), size: Some(5) };
    let url = folder.presign("PUT", "a b/c", 60, &limits, 1000).expect("an address");
    assert!(url.starts_with("/files/a%20b/c?expires=1060&type=image%2Fpng&size=5&signature="), "{url}");
    let signed = query(&url);
    assert_eq!(folder.admits("PUT", "a b/c", &signed, 1059), Ok(limits));
    let refusal = |method: &str, key: &str, query: &[(String, String)], now| {
        folder.admits(method, key, query, now).expect_err("a refusal").code
    };
    assert_eq!(refusal("PUT", "a b/c", &signed, 1060), "ERR_STORAGE_SIGNATURE");
    assert_eq!(refusal("GET", "a b/c", &signed, 1000), "ERR_STORAGE_SIGNATURE");
    assert_eq!(refusal("PUT", "a b/d", &signed, 1000), "ERR_STORAGE_SIGNATURE");
    let longer: Vec<_> = signed.iter().cloned().map(|(name, value)| (name, value.replace("1060", "9999"))).collect();
    assert_eq!(refusal("PUT", "a b/c", &longer, 1000), "ERR_STORAGE_SIGNATURE");
    assert_eq!(refusal("PUT", "a b/c", &signed[..3], 1000), "ERR_STORAGE_SIGNATURE");
    assert_eq!(folder.presign("GET", "a", 0, &Admission::default(), 0).unwrap_err().code, "ERR_STORAGE_OPTIONS");
}

#[test]
fn a_form_has_the_limits_that_were_signed() {
    let folder = Folder::new(&root("forms"), "/files");
    let limits = Conditions { max_size: Some(9), content_type_prefix: Some("image/".to_owned()) };
    let form = folder.presign_post("a", 60, &limits, 1000).expect("a form");
    assert_eq!((&*form.url, &*form.fields[0].1), ("/files/", "a"));
    let (policy, signature) = (&form.fields[1].1, &form.fields[2].1);
    let admission = Admission { content_type: Some("image/".to_owned()), size: Some(9) };
    assert_eq!(folder.admits_form(policy, signature, 1000), Ok(("a".to_owned(), admission)));
    assert_eq!(folder.admits_form(policy, signature, 1060).unwrap_err().code, "ERR_STORAGE_SIGNATURE");
    assert_eq!(folder.admits_form("e30", signature, 1000).unwrap_err().code, "ERR_STORAGE_SIGNATURE");
    assert!(folder.put("a", PutOptions { content_type: Some("ñ".to_owned()), ..PutOptions::default() }).is_err());
}

#[test]
fn many_uploads_of_a_key_at_once_leave_one_file() {
    let root = root("at-once");
    let uploads: Vec<_> = (0..8)
        .map(|at| {
            let root = root.clone();
            std::thread::spawn(move || {
                let bucket = open(&root);
                for _ in 0..50 {
                    put(bucket, &["a", "", ""], &[&[at]]).expect("an object");
                }
            })
        })
        .collect();
    for upload in uploads {
        upload.join().expect("no panic");
    }
    assert_eq!(files(&root), 1);
}
