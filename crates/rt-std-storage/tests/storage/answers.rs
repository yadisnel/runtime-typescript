//! What a server answers, with the examples of the API reference.

use rt_std_storage::answer::{Info, Listing, Refusal, read_completed, read_copied, read_deleted, read_upload};

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

fn refusal(status: u16, code: &str, message: &str) -> Refusal {
    Refusal { status, code: code.into(), message: message.into() }
}

#[test]
fn an_object_is_in_its_headers() {
    let headers = [
        ("Content-Length", "10"),
        ("ETag", "\"fba9dede5f27731c9771645a39863328\""),
        ("Last-Modified", "Sun, 1 Jan 2006 12:00:00 GMT"),
        ("Content-Type", "text/plain"),
        ("X-Amz-Meta-Owner", "ana"),
        ("Server", "AmazonS3"),
    ];
    let info = Info::read("a", headers);
    let expected = Info {
        key: "a".into(),
        size: 10,
        etag: "fba9dede5f27731c9771645a39863328".into(),
        last_modified: Some(1_136_116_800),
        content_type: Some("text/plain".into()),
        cache_control: None,
        metadata: vec![("owner".into(), "ana".into())],
    };
    assert_eq!(info, expected);
    let part = Info::read("a", [("content-range", "bytes 0-9/443"), ("content-length", "10")]);
    assert_eq!(part.size, 443, "the whole object");
    assert_eq!(Info::read("a", [("content-range", "bytes 0-9/*"), ("content-length", "10")]).size, 10);
    assert_eq!(Info::read("a", [("content-length", "x")]).size, 0);
    for date in [
        "",
        "Sun",
        "Sun, 1 Jan 2006",
        "Sun, 1 Foo 2006 12:00:00 GMT",
        "Sun, 32 Jan 2006 12:00:00 GMT",
        "Sun, 1 Jan 2006 24:00:00 GMT",
        "Sun, 1 Jan 2006 12:60:00 GMT",
        "Sun, 1 Jan 2006 12:00 GMT",
        "Sun, +1 Jan 2006 12:00:00 GMT",
        "Sun, 1 Jan 99999 12:00:00 GMT",
        "Sun,  Jan 2006 1:2:3",
    ] {
        assert_eq!(Info::read("a", [("last-modified", date)]).last_modified, None, "{date:?}");
    }
}

#[test]
fn a_page_has_its_keys_and_the_next_one() {
    let page = format!(
        "{HEAD}<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>bucket</Name><Prefix/>\
         <NextContinuationToken>1ueGcxLPRx1Tr/XYExHnhbYLgveDs2J/wm36Hy4vbOwM=</NextContinuationToken><KeyCount>2</KeyCount>\
         <EncodingType>url</EncodingType><IsTruncated>true</IsTruncated>\
         <Contents><Key>happy+face%2B%C3%B1%zz%.jpg</Key><LastModified>2014-11-21T19:40:05.000Z</LastModified>\
         <ETag>&quot;70ee1738b6b21e2c8a43f3a5ab0eee71&quot;</ETag><Size>11</Size><StorageClass>STANDARD</StorageClass></Contents>\
         <Contents><Key>b</Key><Size>x</Size><LastModified>2014-13-21T19:40:05.000Z</LastModified></Contents>\
         <CommonPrefixes><Prefix>photos%2F</Prefix></CommonPrefixes></ListBucketResult>\n"
    );
    let listing = Listing::read(page.as_bytes()).expect("a page");
    let first = Info {
        key: "happy face+ñ%zz%.jpg".into(),
        size: 11,
        etag: "70ee1738b6b21e2c8a43f3a5ab0eee71".into(),
        last_modified: Some(1_416_598_805),
        ..Info::default()
    };
    assert_eq!(listing.objects, [first, Info { key: "b".into(), ..Info::default() }]);
    assert_eq!(
        (listing.prefixes, listing.next.as_deref()),
        (vec!["photos/".to_owned()], Some("1ueGcxLPRx1Tr/XYExHnhbYLgveDs2J/wm36Hy4vbOwM="))
    );
    let last = "<ListBucketResult><IsTruncated>false</IsTruncated><NextContinuationToken>a</NextContinuationToken>\
        <Contents><Key>a+b%20</Key></Contents></ListBucketResult>";
    let listing = Listing::read(last.as_bytes()).expect("a page");
    assert_eq!((listing.objects[0].key.as_str(), listing.next), ("a+b%20", None), "the server did not encode the keys");
}

#[test]
fn the_answers_to_an_upload_have_its_names() {
    let start = format!(
        "{HEAD}<InitiateMultipartUploadResult><Bucket>b</Bucket><Key>a</Key><UploadId>VXBs</UploadId></InitiateMultipartUploadResult>"
    );
    assert_eq!(read_upload(start.as_bytes()).as_deref(), Ok("VXBs"));
    assert!(read_upload(b"<InitiateMultipartUploadResult/>").is_err());
    let end =
        format!("{HEAD}\n<CompleteMultipartUploadResult>\n <ETag>\"3858-2\"</ETag>\n</CompleteMultipartUploadResult>");
    assert_eq!(read_completed(end.as_bytes()).as_deref(), Ok("3858-2"));
    assert_eq!(read_copied(b"<CopyObjectResult><ETag>&#34;9b&#x22;</ETag></CopyObjectResult>").as_deref(), Ok("9b"));
    // A status of 200 with an error inside, as the reference of CompleteMultipartUpload warns.
    let error = format!(
        "         {HEAD}\n<Error>\n <Code>InternalError</Code>\n <Message>We encountered an internal error. Please try again.</Message></Error>"
    );
    let expected = refusal(200, "InternalError", "We encountered an internal error. Please try again.");
    assert_eq!(read_completed(error.as_bytes()), Err(expected.clone()));
    assert_eq!(read_copied(error.as_bytes()), Err(expected.clone()));
    assert!(expected.is_transient());
}

#[test]
fn the_keys_that_stay_have_their_error() {
    assert_eq!(read_deleted(b"<DeleteResult xmlns=\"a\"></DeleteResult>"), Ok(vec![]));
    let some = b"<DeleteResult><Error><Key>a&amp;b</Key><Code>AccessDenied</Code><Message>Access Denied</Message></Error></DeleteResult>";
    assert_eq!(read_deleted(some), Ok(vec![("a&b".to_owned(), refusal(200, "AccessDenied", "Access Denied"))]));
}

#[test]
fn an_error_says_whether_to_go_again() {
    let body = format!(
        "{HEAD}<Error><Code>NoSuchKey</Code><Message>The resource you requested does not exist</Message></Error>"
    );
    let error = Refusal::read(404, body.as_bytes());
    assert_eq!(error, refusal(404, "NoSuchKey", "The resource you requested does not exist"));
    assert_eq!(error.to_string(), "the storage answered 404: NoSuchKey: The resource you requested does not exist");
    assert!(!error.is_transient());
    for body in [&b""[..], b"<html><body>Bad gateway</body></html>", b"\xff\xfe"] {
        let error = Refusal::read(502, body);
        assert_eq!((error.to_string().as_str(), error.is_transient()), ("the storage answered 502", true));
    }
    assert!(Refusal::read(400, b"<Error><Code>RequestTimeout</Code></Error>").is_transient());
    assert!(Refusal::read(429, b"").is_transient());
    assert!(!Refusal::read(501, b"").is_transient());
}

#[test]
fn a_damaged_answer_is_an_error() {
    let deep = |levels: usize| format!("<R>{}{}</R>", "<a>".repeat(levels), "</a>".repeat(levels));
    for body in [
        "",
        "text",
        "<R>",
        "</R>",
        "<R></b>",
        "<R><a></b></R>",
        "<R></R><b></b>",
        "<b></b><R></R>",
        "<R></R>x",
        "x<R></R>",
        "<>",
        "<R>&b;</R>",
        "<R>&#xd800;</R>",
        "<R>&#y;</R>",
        "<R>&amp</R>",
        "<!-- <R></R>",
        "<!DOCTYPE a><R></R>",
        "<R",
        &deep(16),
        "<Other/>",
    ] {
        let error = Listing::read(body.replace('R', "ListBucketResult").as_bytes()).unwrap_err();
        assert_eq!(error, refusal(200, "", "an answer that is not of S3"), "{body:?}");
    }
    assert!(Listing::read(deep(15).replace('R', "ListBucketResult").as_bytes()).is_ok());
    let page = "<?xml version=\"1.0\"?><!-- a > b --><ListBucketResult a=\"b\"><Contents><Key>&lt;&apos;&#241;</Key></Contents></ListBucketResult >";
    assert_eq!(Listing::read(page.as_bytes()).expect("a page").objects[0].key, "<'ñ");
    for end in 0..page.len() {
        assert!(Listing::read(&page.as_bytes()[..end]).is_err());
    }
}

#[test]
fn a_page_that_is_not_the_last_one_says_where_the_next_one_starts() {
    let page = b"<ListBucketResult><IsTruncated>true</IsTruncated></ListBucketResult>";
    let error = Listing::read(page).expect_err("a list that ends before its time");
    assert_eq!(error, refusal(200, "", "a page of a list that does not say where the next one starts"));
}
