//! The examples of the Amazon S3 API Reference: "Signature Calculations for the Authorization Header", "Authenticating
//! Requests: Using Query Parameters" and "Browser-Based Upload using HTTP POST".

use rt_std_storage::sigv4::{Credentials, Request, Signer, encode, stamp};

/// Fri, 24 May 2013 00:00:00 GMT.
pub const NOW: i64 = 1_369_353_600;

pub fn credentials() -> Credentials {
    Credentials {
        access_key: "AKIAIOSFODNN7EXAMPLE".into(),
        secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        session_token: None,
    }
}

fn request(method: &'static str, path: &str, query: &[(&str, &str)], headers: &[(&str, &str)], body: &str) -> Request {
    let own =
        |pairs: &[(&str, &str)]| pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    Request {
        method,
        scheme: "https".into(),
        host: "examplebucket.s3.amazonaws.com".into(),
        path: path.into(),
        query: own(query),
        headers: own(headers),
        body: body.as_bytes().to_vec().into(),
    }
}

pub fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request.headers.iter().find(|(found, _)| found == name).map(|(_, value)| value.as_str())
}

#[test]
fn the_headers_are_those_of_the_examples() {
    let date = "Fri, 24 May 2013 00:00:00 GMT";
    let put = [("date", date), ("x-amz-storage-class", "REDUCED_REDUNDANCY")];
    for (request, names, signature) in [
        (
            request("GET", "/test.txt", &[], &[("range", "bytes=0-9")], ""),
            "host;range;x-amz-content-sha256;x-amz-date",
            "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41",
        ),
        (
            request("PUT", &encode("/test$file.text", true), &[], &put, "Welcome to Amazon S3."),
            "date;host;x-amz-content-sha256;x-amz-date;x-amz-storage-class",
            "98ad721746da40c64f1a55b78f14c238d841ea1380cd77a1b5971af0ece108bd",
        ),
        (
            request("GET", "/", &[("lifecycle", "")], &[], ""),
            "host;x-amz-content-sha256;x-amz-date",
            "fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543",
        ),
        (
            request("GET", "/", &[("prefix", "J"), ("max-keys", "2")], &[], ""),
            "host;x-amz-content-sha256;x-amz-date",
            "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7",
        ),
    ] {
        let signed = Signer::new(credentials(), "us-east-1").authorize(request, NOW);
        let expected = format!(
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,SignedHeaders={names},Signature={signature}"
        );
        assert_eq!(header(&signed, "authorization"), Some(expected.as_str()));
        assert_eq!(header(&signed, "x-amz-date"), Some("20130524T000000Z"));
    }
}

#[test]
fn the_address_is_that_of_the_example() {
    let url = Signer::new(credentials(), "us-east-1").presign(request("GET", "/test.txt", &[], &[], ""), NOW, 86_400);
    let expected = "https://examplebucket.s3.amazonaws.com/test.txt?X-Amz-Algorithm=AWS4-HMAC-SHA256\
        &X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20130524%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20130524T000000Z\
        &X-Amz-Expires=86400&X-Amz-SignedHeaders=host\
        &X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404";
    assert_eq!(url, expected);
}

#[test]
fn the_policy_of_a_form_is_signed_as_in_the_example() {
    let signature =
        Signer::new(credentials(), "us-east-1").signature("20151229T000000Z", include_str!("data/post_policy.txt"));
    assert_eq!(signature, "8afdbf4008c03f22c2cd3cdb72e4afbb1f6a588f3255ac628749a66d7f09699e");
}

#[test]
fn the_token_of_keys_that_end_is_signed() {
    let token = Credentials { session_token: Some("a/b+c==".into()), ..credentials() };
    let keys = Signer::new(token.clone(), "us-east-1");
    let signed = keys.authorize(request("GET", "/", &[], &[], ""), NOW);
    assert_eq!(header(&signed, "x-amz-security-token"), Some("a/b+c=="));
    let value = header(&signed, "authorization").expect("a signature");
    assert!(value.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date;x-amz-security-token,"), "{value}");
    let url = keys.presign(request("GET", "/", &[], &[], ""), NOW, 1);
    assert!(url.contains("&X-Amz-Security-Token=a%2Fb%2Bc%3D%3D&"), "{url}");
    assert_eq!(format!("{token:?}"), "Credentials(AKIAIOSFODNN7EXAMPLE)", "the secret is in no log");
}

#[test]
fn a_text_is_encoded_byte_by_byte() {
    assert_eq!(encode("photos/Ñ a+b~c-d_e.f", true), "photos/%C3%91%20a%2Bb~c-d_e.f");
    assert_eq!(encode("a/b=c&d", false), "a%2Fb%3Dc%26d");
    assert_eq!(stamp(951_868_799), "20000229T235959Z");
    assert_eq!(stamp(1_451_347_200), "20151229T000000Z");
}

#[test]
fn the_spaces_of_a_header_do_not_change_its_signature() {
    let keys = Signer::new(credentials(), "us-east-1");
    let sign = |value: &str| {
        let signed = keys.authorize(request("GET", "/", &[], &[("range", value)], ""), NOW);
        header(&signed, "authorization").map(str::to_owned)
    };
    assert_eq!(sign(" a   b "), sign("a b"));
    assert_ne!(sign("a b"), sign("ab"));
}
