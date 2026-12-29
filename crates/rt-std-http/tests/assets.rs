//! The answers of the server to the requests for assets (045 FR-007, FR-009), without sockets.

use std::path::PathBuf;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_http::assets::{FileBody, ServedAssets};
use rtc_assets::output::Output;
use rtc_assets::section::{Embed, beside, section};

fn request(method: &str, path: &str) -> Request {
    let headers = vec![("Accept-Encoding".to_owned(), "gzip".to_owned())];
    Request { headers, ..Request::new(method, path) }
}

/// A folder of a test, which goes with it.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn served(name: &str, embed: Embed) -> (ServedAssets, Output, Folder) {
    let output = Output::new("a.txt", "a line\n".repeat(40).into_bytes());
    let folder = Folder(std::env::temp_dir().join(format!("rt-served-{name}-{}", std::process::id())));
    std::fs::create_dir_all(&folder.0).expect("the folder");
    let outputs = [output];
    for (name, bytes) in beside(&outputs, embed) {
        std::fs::write(folder.0.join(name), bytes).expect("the file");
    }
    let assets = ServedAssets::new(section(&outputs, embed).expect("it fits").leak(), folder.0.clone());
    let [output] = outputs;
    (assets, output, folder)
}

#[test]
fn an_asset_of_the_executable_goes_with_its_bytes() {
    let (assets, output, _folder) = served("held", Embed::All);
    let path = format!("/_a/{}?v=1", output.name);
    let (response, file) = assets.answer(&path, &request("GET", &path)).expect("an asset");
    assert!(response.status == 200 && file.is_none());
    assert_eq!(Some(response.body), output.gzip);
    assert!(response.headers.contains(&("content-encoding".to_owned(), "gzip".to_owned())));
    assert!(assets.answer("/other", &request("GET", "/other")).is_none());
}

#[test]
fn an_error_has_its_document() {
    let (assets, output, _folder) = served("errors", Embed::All);
    let (missing, _) = assets.answer("/_a/no.txt", &request("GET", "/_a/no.txt")).expect("a path of the assets");
    assert!(missing.status == 404 && missing.body.starts_with(b"{\"type\""));
    let path = format!("/_a/{}", output.name);
    let (wrong, _) = assets.answer(&path, &request("POST", &path)).expect("an asset");
    assert_eq!(wrong.status, 405);
    assert!(wrong.headers.contains(&("allow".to_owned(), "GET, HEAD".to_owned())));
}

#[test]
fn an_asset_of_the_folder_goes_with_its_file() {
    let (assets, output, folder) = served("beside", Embed::None);
    let path = format!("/_a/{}", output.name);
    let (response, file) = assets.answer(&path, &request("GET", &path)).expect("an asset");
    let gzip = output.gzip.expect("a variant");
    let FileBody { file: first, first: at, length } = file.expect("a file");
    assert_eq!(at, 0);
    assert_eq!((response.status, response.body.len(), length), (200, 0, gzip.len() as u64));
    assert_eq!(first.metadata().expect("the file").len(), length);
    // The file is open already, so the server does not need its path again.
    std::fs::remove_dir_all(&folder.0).expect("the folder");
    let (_, again) = assets.answer(&path, &request("GET", &path)).expect("an asset");
    assert!(std::sync::Arc::ptr_eq(&first, &again.expect("a file").file));
}

#[test]
fn a_client_gets_the_part_that_it_asks_for() {
    for embed in [Embed::All, Embed::None] {
        let (assets, output, _folder) = served("part", embed);
        let path = format!("/_a/{}", output.name);
        let answered = |range: &str, name: &str, value: &str| {
            let headers = [("range", range), (name, value)].map(|(name, value)| (name.to_owned(), value.to_owned()));
            let request = Request { headers: headers.to_vec(), ..Request::new("GET", &path) };
            assets.answer(&path, &request).expect("an asset")
        };
        let has = |response: &Response, name: &str, value: &str| {
            assert!(response.headers.contains(&(name.to_owned(), value.to_owned())), "{:?}", response.headers);
        };
        let (part, file) = answered("bytes=2-5", "accept", "*/*");
        assert_eq!(part.status, 206);
        has(&part, "content-range", "bytes 2-5/280");
        has(&part, "accept-ranges", "bytes");
        if let Some(file) = file {
            assert!(embed == Embed::None && part.body.is_empty() && (file.first, file.length) == (2, 4));
        } else {
            assert_eq!(part.body, b"line");
        }
        let (outside, file) = answered("bytes=280-", "accept", "*/*");
        assert!(outside.status == 416 && file.is_none());
        has(&outside, "content-range", "bytes */280");
        let (other, _) = answered("bytes=0-", "if-match", "\"other\"");
        assert_eq!(other.status, 412);
        let (whole, _) = answered("bytes=0-1", "if-range", "\"other\"");
        assert_eq!(whole.status, 200);
    }
}

#[test]
fn a_file_that_is_not_there_is_an_error_of_the_server() {
    let (assets, output, folder) = served("missing", Embed::None);
    std::fs::remove_dir_all(&folder.0).expect("the folder");
    let path = format!("/_a/{}", output.name);
    let (response, file) = assets.answer(&path, &request("GET", &path)).expect("an asset");
    assert!(response.status == 500 && file.is_none());
}

#[test]
fn a_program_without_assets_leaves_every_path_to_its_code() {
    let assets = ServedAssets::new(&[], PathBuf::new());
    assert!(assets.answer("/_a/a.txt", &request("GET", "/_a/a.txt")).is_none());
}
