//! The operations of the buckets, with a server and with a folder.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::pin::pin;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Answer, Asked, Buffer, Ended};
use rt_crypto::sha256;
use rt_std_net::link::patiently;
use rt_std_storage::calls::{Operation, now, serve};
use rt_std_storage::multipart::PART;

use crate::calls::served;
use crate::server::{Reply, Request, Server};

pub fn call(operation: Operation, numbers: &[i64], texts: &[&str], bytes: &[u8]) -> Asked {
    let texts = texts.iter().map(ToString::to_string).collect();
    Asked { id: 1, operation: operation as i64, numbers: numbers.to_vec(), texts, bytes: vec![bytes.to_vec()] }
}

/// What an operation that waits gives.
pub fn waited(operation: Operation, numbers: &[i64], texts: &[&str]) -> Ended {
    served(call(operation, numbers, texts, b""))
}

pub fn code(ended: Ended) -> String {
    ended.expect_err("an error").texts[1].clone()
}

fn bucket_of(server: &Server) -> i64 {
    let texts = ["photos", "", &server.url(), "key", "secret", ""];
    now(call(Operation::OpenRemote, &[-1], &texts, b"")).expect("a bucket").numbers[0]
}

/// Uploads `parts` and gives the tag.
pub fn put(bucket: i64, texts: &[&str], parts: &[&[u8]]) -> Result<String, Answer> {
    let upload = now(call(Operation::Put, &[bucket, -1], texts, b""))?.numbers[0];
    for part in parts {
        served(call(Operation::Write, &[upload], &[], part))?;
    }
    Ok(waited(Operation::Finish, &[upload], &[])?.texts[0].clone())
}

/// The bytes that an object has left.
pub fn read(object: i64) -> Vec<u8> {
    let mut all = Vec::new();
    loop {
        let part = waited(Operation::Read, &[object], &[]).expect("some bytes");
        let Buffer::Outside(bytes) = &part.bytes[0] else { panic!("bytes out of the heap") };
        if bytes.is_empty() {
            return all;
        }
        all.extend(bytes);
    }
}

fn xml(text: &str) -> Reply {
    (200, Vec::new(), text.as_bytes().to_vec())
}

fn failure(status: u16, name: &str) -> Reply {
    (status, Vec::new(), format!("<Error><Code>{name}</Code><Message>why</Message></Error>").into_bytes())
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(|digit| char::from_digit(digit.into(), 16))
        .collect()
}

#[test]
fn an_object_goes_and_comes_with_its_headers() {
    let server = Server::start(|request: &Request| match &*request.method {
        "PUT" => (200, vec![("ETag", "\"tag\"".to_owned())], Vec::new()),
        "HEAD" if request.path.ends_with("none") => (404, Vec::new(), Vec::new()),
        "HEAD" => (200, vec![("content-length", "9".to_owned()), ("etag", "\"tag\"".to_owned())], Vec::new()),
        _ if request.path.ends_with("none") => failure(404, "NoSuchKey"),
        _ if request.path.ends_with("lost") => failure(404, "NoSuchBucket"),
        _ => {
            let headers = vec![
                ("content-type", "text/plain".to_owned()),
                ("content-range", "bytes 1-3/9".to_owned()),
                ("x-amz-meta-from", "here".to_owned()),
                ("last-modified", "Thu, 01 Jan 1970 00:00:07 GMT".to_owned()),
            ];
            (206, headers, b"abc".to_vec())
        }
    });
    let bucket = bucket_of(&server);
    let texts = ["a b/ñ", "text/plain", "no-store", "From", "here"];
    assert_eq!(put(bucket, &texts, &[b"hel", b"lo"]).expect("an object"), "tag");
    let [sent] = &server.take()[..] else { panic!("one request") };
    assert_eq!((&*sent.path, &*sent.body), ("/photos/a%20b/%C3%B1", &b"hello"[..]));
    assert_eq!(sent.headers["x-amz-meta-from"], "here");
    assert_eq!((&*sent.headers["cache-control"], &*sent.headers["content-type"]), ("no-store", "text/plain"));
    assert_eq!(sent.headers["x-amz-content-sha256"], hex(&sha256(b"hello")));
    assert!(sent.headers["authorization"].starts_with("AWS4-HMAC-SHA256 Credential=key/"));

    let found = waited(Operation::Get, &[bucket, 1, 3], &["a"]).expect("an object");
    assert_eq!((found.numbers[0], found.numbers[1]), (9, 7));
    assert_eq!(found.texts, ["a", "", "text/plain", "", "from", "here"]);
    assert_eq!(read(found.numbers[2]), b"abc");
    assert_eq!(code(waited(Operation::Read, &[found.numbers[2]], &[])), "ERR_STORAGE_CLOSED");
    assert_eq!(server.take()[0].headers["range"], "bytes=1-3");
    assert_eq!(waited(Operation::Head, &[bucket], &["a"]).expect("an object").numbers, [9, -1]);
    for operation in [Operation::Get, Operation::Head] {
        assert!(waited(operation, &[bucket, -1, -1], &["none"]).expect("no error").numbers.is_empty());
    }
    assert_eq!(code(waited(Operation::Get, &[bucket, -1, -1], &["lost"])), "ERR_STORAGE_NOT_FOUND");
    assert_eq!(code(waited(Operation::Get, &[bucket, 3, 1], &["a"])), "ERR_STORAGE_OPTIONS");
    assert_eq!(code(waited(Operation::Get, &[bucket, -1, -1], &["../a"])), "ERR_STORAGE_KEY");
}

/// The answers to an upload in parts, of which the first ones of the second part fail with `failures`.
fn in_parts(mut failures: Vec<u16>) -> impl FnMut(&Request) -> Reply {
    move |request| match (&*request.method, &*request.query) {
        ("POST", "uploads=") => {
            xml("<InitiateMultipartUploadResult><UploadId>up</UploadId></InitiateMultipartUploadResult>")
        }
        ("PUT", query) if query.contains("partNumber=2") && !failures.is_empty() => {
            (failures.remove(0), Vec::new(), Vec::new())
        }
        ("PUT", query) => (200, vec![("etag", format!("\"{}\"", &query[11..12]))], Vec::new()),
        ("POST", _) => xml("<CompleteMultipartUploadResult><ETag>\"all-3\"</ETag></CompleteMultipartUploadResult>"),
        _ => (204, Vec::new(), Vec::new()),
    }
}

#[test]
fn a_large_object_goes_in_parts_that_go_again() {
    let server = Server::start(in_parts(vec![503, 0]));
    let bucket = bucket_of(&server);
    let half = vec![7; PART / 2 + 10];
    let parts = [&half[..]; 5];
    assert_eq!(put(bucket, &["big", "", ""], &parts).expect("an object"), "all-3");
    let came = server.take();
    let sent: usize = came
        .iter()
        .filter(|request| request.method == "PUT" && !request.query.contains("partNumber=2"))
        .map(|request| request.body.len())
        .sum();
    assert_eq!(sent, 5 * half.len() - PART);
    assert_eq!(came.iter().filter(|request| request.query.contains("partNumber=2")).count(), 3);
    let last = String::from_utf8(came.last().expect("the end").body.clone()).expect("a document");
    assert!(last.contains("<Part><PartNumber>2</PartNumber><ETag>\"2\"</ETag></Part>"), "{last}");
}

#[test]
fn an_upload_that_fails_or_is_cancelled_leaves_no_parts() {
    let server = Server::start(in_parts(vec![403]));
    let bucket = bucket_of(&server);
    let whole = vec![1; 2 * PART + 1];
    let error = put(bucket, &["big", "", ""], &[&whole]);
    assert_eq!(code(error.map(|_| Answer::default())), "ERR_STORAGE_DENIED");
    let last = server.take().pop().expect("a request");
    assert_eq!((&*last.method, &*last.query), ("DELETE", "uploadId=up"));

    let upload = now(call(Operation::Put, &[bucket, -1], &["big", "", ""], b"")).expect("an upload").numbers[0];
    served(call(Operation::Write, &[upload], &[], &whole)).expect("some parts");
    now(call(Operation::Cancel, &[upload], &[], b"")).expect("the end");
    assert_eq!(server.take().pop().expect("a request").method, "DELETE");
    assert_eq!(code(waited(Operation::Finish, &[upload], &[])), "ERR_STORAGE_CLOSED");
}

#[test]
fn a_request_goes_again_while_the_server_may_change() {
    let mut left = 3;
    let server = Server::start(move |_: &Request| {
        left -= 1;
        if left >= 0 { failure(503, "SlowDown") } else { failure(403, "AccessDenied") }
    });
    let bucket = bucket_of(&server);
    let error = waited(Operation::Delete, &[bucket], &["a"]).expect_err("an error");
    assert_eq!(error.texts, ["the storage answered 403: AccessDenied: why", "ERR_STORAGE_DENIED"]);
    assert_eq!(server.take().len(), 4);

    let silent = Server::start(|_: &Request| (0, Vec::new(), Vec::new()));
    assert_eq!(code(waited(Operation::Delete, &[bucket_of(&silent)], &["a"])), "ERR_STORAGE_NETWORK");
}

#[test]
fn many_objects_are_listed_deleted_and_copied() {
    let server = Server::start(|request: &Request| {
        match (&*request.method, request.headers.contains_key("x-amz-copy-source")) {
            ("GET", _) => xml(
                "<ListBucketResult><IsTruncated>true</IsTruncated><NextContinuationToken>more</NextContinuationToken>\
             <Contents><Key>a/1</Key><Size>5</Size><ETag>\"x\"</ETag><LastModified>1970-01-01T00:00:09.000Z</LastModified>\
             </Contents><CommonPrefixes><Prefix>a/b/</Prefix></CommonPrefixes></ListBucketResult>",
            ),
            ("PUT", true) if request.path.ends_with("late") => failure(200, "InvalidRequest"),
            ("PUT", true) => xml("<CopyObjectResult><ETag>x</ETag></CopyObjectResult>"),
            _ if request.body.windows(5).any(|word| word == b"stays") => {
                xml("<DeleteResult><Error><Key>stays</Key><Code>AccessDenied</Code></Error></DeleteResult>")
            }
            _ => xml("<DeleteResult></DeleteResult>"),
        }
    });
    let bucket = bucket_of(&server);
    let page = waited(Operation::List, &[bucket], &["a/", "/", "token"]).expect("a page");
    assert_eq!((page.numbers, page.texts), (vec![1, 5, 9], ["more", "a/1", "x", "a/b/"].map(str::to_owned).to_vec()));
    assert!(server.take()[0].query.contains("continuation-token=token"));
    waited(Operation::Copy, &[bucket], &["a", "b"]).expect("a copy");
    assert_eq!(server.take()[0].headers["x-amz-copy-source"], "/photos/a");
    assert_eq!(code(waited(Operation::Copy, &[bucket], &["a", "late"])), "ERR_STORAGE_SERVER");
    let mut keys = vec!["k"; 1001];
    waited(Operation::Delete, &[bucket], &keys).expect("no keys");
    assert_eq!(server.take().len(), 3);
    keys[0] = "stays";
    let error = waited(Operation::Delete, &[bucket], &keys).expect_err("a key");
    assert!(error.texts[0].starts_with("`stays`: "), "{error:?}");
}

#[test]
fn a_bucket_signs_addresses_without_its_server() {
    let texts = ["photos", "eu-west-1", "", "key", "secret", "token"];
    let bucket = now(call(Operation::OpenRemote, &[-1], &texts, b"")).expect("a bucket").numbers[0];
    let url = waited(Operation::PresignGet, &[bucket, 60, -1], &["a"]).expect("an address").texts[0].clone();
    assert!(url.starts_with("https://photos.s3.eu-west-1.amazonaws.com/a?"), "{url}");
    let url =
        waited(Operation::PresignPut, &[bucket, 60, 5], &["a", "text/plain"]).expect("an address").texts[0].clone();
    assert!(url.contains("X-Amz-SignedHeaders=content-length%3Bcontent-type%3Bhost"), "{url}");
    let form = waited(Operation::PresignPost, &[bucket, 60, 5], &["a", "image/"]).expect("a form");
    assert_eq!(form.texts[..3], ["https://photos.s3.eu-west-1.amazonaws.com/", "key", "a"]);
    assert_eq!(code(waited(Operation::PresignGet, &[bucket, 0, -1], &["a"])), "ERR_STORAGE_OPTIONS");
    assert_eq!(code(waited(Operation::Admit, &[bucket], &["GET", "a"])), "ERR_STORAGE_CONFIG");
}

#[test]
fn what_is_wrong_has_no_bucket() {
    let open = |texts: &[&str]| code(now(call(Operation::OpenRemote, &[-1], texts, b"")));
    assert_eq!(open(&["a b", "", "", "key", "secret", ""]), "ERR_STORAGE_CONFIG");
    assert_eq!(open(&["photos", "", "nothing", "key", "secret", ""]), "ERR_STORAGE_CONFIG");
    assert_eq!(open(&["photos", "", "", "key", "", ""]), "ERR_STORAGE_CONFIG");
    assert_eq!(code(waited(Operation::Head, &[99], &["a"])), "ERR_STORAGE_CLOSED");
    assert_eq!(code(now(call(Operation::Head, &[1], &["a"], b""))), "ERR_STORAGE_CLOSED");
    assert_eq!(code(waited(Operation::Leave, &[1], &[])), "ERR_STORAGE_CLOSED");
}

#[test]
fn an_object_that_the_program_leaves_during_a_read_is_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (go_on, told) = mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a client");
        let _ = stream.read(&mut [0; 4096]).expect("a request");
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc").expect("a start");
        told.recv().expect("the read waits");
        stream.write_all(b"def").expect("more bytes");
        // It ends when the client closes, though the object has more bytes.
        stream.read(&mut [0; 16]).expect("the end")
    });
    let texts = ["photos", "", &format!("http://127.0.0.1:{port}"), "key", "secret", ""];
    let bucket = now(call(Operation::OpenRemote, &[-1], &texts, b"")).expect("a bucket").numbers[0];
    let object = waited(Operation::Get, &[bucket, -1, -1], &["a"]).expect("an object").numbers[2];
    let Buffer::Outside(first) = &waited(Operation::Read, &[object], &[]).expect("some bytes").bytes[0] else {
        panic!("bytes out of the heap")
    };
    assert_eq!(first, b"abc");
    let mut read = pin!(patiently(serve(call(Operation::Read, &[object], &[], b""))));
    let mut context = Context::from_waker(Waker::noop());
    assert!(read.as_mut().poll(&mut context).is_pending());
    now(call(Operation::Leave, &[object], &[], b"")).expect("the end");
    go_on.send(()).expect("a server");
    let ended = loop {
        if let Poll::Ready(ended) = read.as_mut().poll(&mut context) {
            break ended;
        }
    };
    assert!(matches!(&ended.expect("the bytes on their way").bytes[0], Buffer::Outside(bytes) if bytes == b"def"));
    assert_eq!(code(waited(Operation::Read, &[object], &[])), "ERR_STORAGE_CLOSED");
    assert_eq!(server.join().expect("no panic"), 0);
}
