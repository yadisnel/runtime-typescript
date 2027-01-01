//! Each request of a bucket.

use std::sync::Arc;

use rt_json_core::parse;
use rt_std_encoding::{Base64, base64};
use rt_std_storage::s3::{Bucket, Conditions, Error, Place, PutOptions};
use rt_std_storage::sigv4::{Credentials, Request, Signer};

use crate::signature::{NOW, credentials, header};

fn place(bucket: &str, endpoint: Option<&str>, force_path_style: Option<bool>) -> Place {
    Place { bucket: bucket.into(), region: None, endpoint: endpoint.map(str::to_owned), force_path_style }
}

fn bucket() -> Bucket {
    Bucket::new(&place("photos", None, None), credentials()).expect("a bucket")
}

fn line(request: &Request) -> String {
    format!("{} {}", request.method, request.url())
}

fn body(request: &Request) -> &str {
    std::str::from_utf8(&request.body).expect("text")
}

#[test]
fn a_bucket_is_in_its_place() {
    let url =
        |place: &Place| Bucket::new(place, credentials()).map(|bucket| bucket.head("a", NOW).expect("a key").url());
    for (bucket, endpoint, force, expected) in [
        ("photos", None, None, "https://photos.s3.us-east-1.amazonaws.com/a"),
        ("photos", None, Some(true), "https://s3.us-east-1.amazonaws.com/photos/a"),
        ("my.photos", None, None, "https://s3.us-east-1.amazonaws.com/my.photos/a"),
        ("photos", Some("https://x.r2.cloudflarestorage.com"), None, "https://x.r2.cloudflarestorage.com/photos/a"),
        ("photos", Some("https://S3.Example:443/"), Some(false), "https://photos.s3.example/a"),
        ("photos", Some("http://localhost:9000"), None, "http://localhost:9000/photos/a"),
        ("photos", Some("http://localhost:80"), None, "http://localhost/photos/a"),
        ("photos", Some("http://localhost:443"), None, "http://localhost:443/photos/a"),
        ("photos", Some("http://10.0.0.1:9000"), Some(false), "http://10.0.0.1:9000/photos/a"),
        ("photos", Some("http://[::1]"), Some(false), "http://[::1]/photos/a"),
        ("photos", Some("http://[::1]:9000"), None, "http://[::1]:9000/photos/a"),
    ] {
        assert_eq!(url(&place(bucket, endpoint, force)).as_deref(), Ok(expected));
    }
    let china = Place { region: Some("cn-north-1".into()), ..place("photos", None, None) };
    assert_eq!(url(&china).as_deref(), Ok("https://photos.s3.cn-north-1.amazonaws.com.cn/a"));
    for endpoint in [
        "",
        "s3.example",
        "ftp://s3.example",
        "https://",
        "https://a/b",
        "https://a?b",
        "https://u@a",
        "https://a:",
        "https://a:0",
        "https://a:99999",
        "https://a:+1",
        "https://a b",
        "https://a..b",
        "https://[::1",
        "https://[a]",
        "https://a\r\nb",
    ] {
        assert_eq!(url(&place("photos", Some(endpoint), None)), Err(Error::Endpoint), "{endpoint:?}");
    }
    for name in ["", "a/b", "a?b", "a..b", ".a", "ñ", &"a".repeat(64)] {
        assert_eq!(url(&place(name, None, None)), Err(Error::Bucket), "{name:?}");
        let region = Place { region: Some(name.to_owned()), ..place("photos", None, None) };
        assert_eq!(url(&region), Err(Error::Bucket), "{name:?}");
    }
}

#[test]
fn each_request_says_what_it_asks_for() {
    let bucket = bucket();
    let root = "https://photos.s3.us-east-1.amazonaws.com";
    let get = bucket.get("a b/ñ.jpg", None, NOW).expect("a request");
    assert_eq!((line(&get), header(&get, "range")), (format!("GET {root}/a%20b/%C3%B1.jpg"), None));
    let part = bucket.get("a", Some((0, 9)), NOW).expect("a request");
    assert_eq!(header(&part, "range"), Some("bytes=0-9"));
    assert!(bucket.get("a", Some((5, 5)), NOW).is_ok());
    assert_eq!(bucket.get("a", Some((6, 5)), NOW).unwrap_err(), Error::Range);
    assert_eq!(line(&bucket.head("a", NOW).expect("a request")), format!("HEAD {root}/a"));
    assert_eq!(line(&bucket.delete("a", NOW).expect("a request")), format!("DELETE {root}/a"));
    let copy = bucket.copy("a b", "c", NOW).expect("a request");
    assert_eq!((line(&copy), header(&copy, "x-amz-copy-source")), (format!("PUT {root}/c"), Some("/photos/a%20b")));
    let list = bucket.list("", "", None, NOW);
    assert_eq!(line(&list), format!("GET {root}/?encoding-type=url&list-type=2"));
    let list = bucket.list("a/", "/", Some("t+="), NOW);
    let query = "continuation-token=t%2B%3D&delimiter=%2F&encoding-type=url&list-type=2&prefix=a%2F";
    assert_eq!(line(&list), format!("GET {root}/?{query}"));
    let other = bucket.with_credentials(Credentials { access_key: "OTHER".into(), ..credentials() }, "eu-west-1");
    let head = other.head("a", NOW).expect("a request");
    assert!(
        header(&head, "authorization").is_some_and(|value| value.contains("Credential=OTHER/20130524/eu-west-1/s3/"))
    );
}

#[test]
fn an_object_goes_with_its_headers() {
    let options = PutOptions {
        content_type: Some("image/png".into()),
        cache_control: Some("no-cache".into()),
        metadata: vec![("Owner".into(), "ana".into())],
    };
    let put = bucket().put("a", b"abc".to_vec().into(), &options, NOW).expect("a request");
    assert_eq!((put.method, put.body.as_slice()), ("PUT", &b"abc"[..]));
    let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    for (name, value) in [
        ("content-type", "image/png"),
        ("cache-control", "no-cache"),
        ("x-amz-meta-owner", "ana"),
        ("x-amz-content-sha256", digest),
    ] {
        assert_eq!(header(&put, name), Some(value), "{name}");
    }
    let create = bucket().create_upload("a", &options, NOW).expect("a request");
    assert!(line(&create).ends_with("/a?uploads=") && line(&create).starts_with("POST "));
    assert_eq!(header(&create, "x-amz-meta-owner"), Some("ana"));
    let meta =
        |name: &str, value: &str| PutOptions { metadata: vec![(name.into(), value.into())], ..PutOptions::default() };
    let twice =
        PutOptions { metadata: vec![("a".into(), "1".into()), ("A".into(), "2".into())], ..PutOptions::default() };
    let long = "a".repeat(2048);
    for wrong in [
        PutOptions { content_type: Some("a\r\nb".into()), ..PutOptions::default() },
        PutOptions { cache_control: Some("ñ".into()), ..PutOptions::default() },
        meta("", "a"),
        meta("a b", "a"),
        meta("a:b", "a"),
        meta("a", "ñ"),
        meta("a", "b\n"),
        meta("a", " b"),
        meta("a", &long),
        twice,
    ] {
        assert_eq!(bucket().put("a", Arc::default(), &wrong, NOW).unwrap_err(), Error::Header, "{wrong:?}");
        assert_eq!(bucket().create_upload("a", &wrong, NOW).unwrap_err(), Error::Header);
    }
    assert!(bucket().put("a", Arc::default(), &meta("b", &long[1..]), NOW).is_ok());
}

#[test]
fn a_key_is_the_one_that_the_server_sees() {
    let long = "a".repeat(1025);
    let bucket = bucket();
    for key in ["", ".", "..", "a/../b", "a/.", "./a", &long] {
        let options = PutOptions::default();
        let errors = [
            bucket.put(key, Arc::default(), &options, NOW).unwrap_err(),
            bucket.get(key, None, NOW).unwrap_err(),
            bucket.head(key, NOW).unwrap_err(),
            bucket.delete(key, NOW).unwrap_err(),
            bucket.delete_many(&["a".into(), key.into()], NOW).unwrap_err(),
            bucket.copy(key, "a", NOW).unwrap_err(),
            bucket.copy("a", key, NOW).unwrap_err(),
            bucket.create_upload(key, &options, NOW).unwrap_err(),
            bucket.upload_part(key, "u", 1, Arc::default(), NOW).unwrap_err(),
            bucket.complete_upload(key, "u", &[], NOW).unwrap_err(),
            bucket.abort_upload(key, "u", NOW).unwrap_err(),
            bucket.presign_get(key, 1, NOW).unwrap_err(),
            bucket.presign_put(key, 1, None, None, NOW).unwrap_err(),
            bucket.presign_post(key, 1, &Conditions::default(), NOW).unwrap_err(),
        ];
        assert_eq!(errors, [Error::Key; 14], "{key:?}");
    }
    for key in ["a//b", "...", "a..b", ".hidden", "/a", &long[1..]] {
        assert!(bucket.head(key, NOW).is_ok(), "{key:?}");
    }
}

#[test]
fn many_keys_go_in_one_request() {
    let keys: Vec<String> = ["a", "b & <c>\r"].map(str::to_owned).into();
    let request = bucket().delete_many(&keys, NOW).expect("a request");
    assert!(line(&request).ends_with("/?delete=") && line(&request).starts_with("POST "));
    assert_eq!(
        body(&request),
        "<Delete xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Object><Key>a</Key></Object>\
         <Object><Key>b &amp; &lt;c&gt;&#13;</Key></Object><Quiet>true</Quiet></Delete>"
    );
    let digest = base64::encode(&rt_crypto::sha256(&request.body), false, true);
    assert_eq!(header(&request, "x-amz-checksum-sha256").map(str::as_bytes), Some(digest.as_slice()));
    assert!(header(&request, "authorization").is_some_and(|value| value.contains(";x-amz-checksum-sha256;")));
    let many = |count: usize| bucket().delete_many(&vec!["a".to_owned(); count], NOW).map(|_| ());
    assert_eq!([many(0), many(1000), many(1001)], [Err(Error::Count), Ok(()), Err(Error::Count)]);
}

#[test]
fn the_parts_of_an_upload_have_their_number() {
    let bucket = bucket();
    let part = bucket.upload_part("a", "id+1", 7, b"x".to_vec().into(), NOW).expect("a request");
    assert!(line(&part).ends_with("/a?partNumber=7&uploadId=id%2B1") && line(&part).starts_with("PUT "));
    assert_eq!(part.body.as_slice(), b"x");
    let parts = [(1, "\"e1\"".to_owned()), (2, "e<2".to_owned())];
    let end = bucket.complete_upload("a", "id", &parts, NOW).expect("a request");
    assert!(line(&end).ends_with("/a?uploadId=id") && line(&end).starts_with("POST "));
    assert_eq!(
        body(&end),
        "<CompleteMultipartUpload xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">\
         <Part><PartNumber>1</PartNumber><ETag>\"e1\"</ETag></Part>\
         <Part><PartNumber>2</PartNumber><ETag>e&lt;2</ETag></Part></CompleteMultipartUpload>"
    );
    let abort = bucket.abort_upload("a", "id", NOW).expect("a request");
    assert!(line(&abort).ends_with("/a?uploadId=id") && line(&abort).starts_with("DELETE "));
}

#[test]
fn an_address_is_good_for_a_while_and_for_one_request() {
    let bucket = bucket();
    let get = bucket.presign_get("a", 60, NOW).expect("an address");
    assert!(get.contains("&X-Amz-Expires=60&X-Amz-SignedHeaders=host&"), "{get}");
    let put = bucket.presign_put("a", 60, Some("image/png"), Some(1234), NOW).expect("an address");
    assert!(put.contains("&X-Amz-SignedHeaders=content-length%3Bcontent-type%3Bhost&"), "{put}");
    let other = bucket.presign_put("a", 60, Some("image/png"), Some(1235), NOW).expect("an address");
    assert_ne!(put, other, "the size is signed");
    let bare = bucket.presign_put("a", 60, None, None, NOW).expect("an address");
    assert!(bare.contains("&X-Amz-SignedHeaders=host&"));
    assert_eq!(bucket.presign_put("a", 60, Some("a\nb"), None, NOW).unwrap_err(), Error::Header);
    for seconds in [0, 604_801] {
        assert_eq!(bucket.presign_get("a", seconds, NOW).unwrap_err(), Error::Expiry);
        assert_eq!(bucket.presign_put("a", seconds, None, None, NOW).unwrap_err(), Error::Expiry);
        assert_eq!(bucket.presign_post("a", seconds, &Conditions::default(), NOW).unwrap_err(), Error::Expiry);
    }
    assert!(bucket.presign_get("a", 604_800, NOW).is_ok());
}

#[test]
fn a_form_has_its_policy() {
    let conditions = Conditions { max_size: Some(1000), content_type_prefix: Some("image/".into()) };
    let token = Credentials { session_token: Some("t".into()), ..credentials() };
    let bucket = Bucket::new(&place("photos", Some("http://localhost:9000"), None), token).expect("a bucket");
    let form = bucket.presign_post("a \"b\"", 60, &conditions, NOW).expect("a form");
    assert_eq!(form.url, "http://localhost:9000/photos/");
    let names: Vec<&str> = form.fields.iter().map(|(name, _)| name.as_str()).collect();
    let expected = [
        "key",
        "x-amz-algorithm",
        "x-amz-credential",
        "x-amz-date",
        "x-amz-security-token",
        "policy",
        "x-amz-signature",
    ];
    assert_eq!(names, expected);
    let policy = base64::decode(form.fields[5].1.as_bytes(), Base64 { url: false, strict: true }).expect("base64");
    let wanted = r#"{"expiration":"2013-05-24T00:01:00Z","conditions":[{"bucket":"photos"},{"key":"a \"b\""},
        {"x-amz-algorithm":"AWS4-HMAC-SHA256"},{"x-amz-credential":"AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request"},
        {"x-amz-date":"20130524T000000Z"},{"x-amz-security-token":"t"},["starts-with","$Content-Type","image/"],
        ["content-length-range",0,1000]]}"#;
    assert_eq!(parse(&policy).expect("JSON"), parse(wanted.as_bytes()).expect("JSON"));
    let large = Conditions { max_size: Some(u64::MAX), ..Conditions::default() };
    let form_of_all = bucket.presign_post("a", 60, &large, NOW).expect("a form");
    let policy =
        base64::decode(form_of_all.fields[5].1.as_bytes(), Base64 { url: false, strict: true }).expect("base64");
    assert!(policy.ends_with(b"[\"content-length-range\",0,5368709120]]}"), "a form takes 5 GiB at most");
    let wrong = Conditions { content_type_prefix: Some("ñ".into()), ..Conditions::default() };
    assert_eq!(bucket.presign_post("a", 60, &wrong, NOW).unwrap_err(), Error::Header);
    // The signature of the form is that of its policy.
    let token = Credentials { session_token: Some("t".into()), ..credentials() };
    assert_eq!(form.fields[6].1, Signer::new(token, "us-east-1").signature("20130524T000000Z", &form.fields[5].1));
    assert_eq!(bucket.presign_post("a/${filename}", 60, &conditions, NOW).unwrap_err(), Error::Key);
}

#[test]
fn every_error_has_its_text() {
    let errors = [Error::Bucket, Error::Endpoint, Error::Key, Error::Header, Error::Expiry, Error::Range, Error::Count];
    let texts = errors.map(|error| error.to_string());
    assert_eq!(
        texts,
        [
            "the bucket or its region has a wrong name",
            "the endpoint is not an http or https address without a path",
            "a key has 1 to 1,024 bytes, and no `.` or `..` between its slashes",
            "the headers and the metadata are printable ASCII, and the metadata has 2,048 bytes at most",
            "a signed address is good for 1 second to 7 days",
            "the range ends before it starts",
            "a request deletes 1 to 1,000 keys",
        ]
    );
}
