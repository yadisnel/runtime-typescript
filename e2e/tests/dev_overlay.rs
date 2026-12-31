//! What a browser shows of `rt dev`: the errors of a build over the page, and the page again after a build
//! that ends well. The program has a page that tells what it shows.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use rt_e2e::browser::{Browser, shown};
use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, root};

#[test]
fn the_page_shows_the_errors_of_a_build_until_they_are_fixed() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dev-overlay");
    let _ = fs::remove_dir_all(&place);
    let folder = place.join("project");
    copy_folder(&root().join("e2e/programs/dev"), &folder);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cache = place.join("cache");
    let variables = [("XDG_CACHE_HOME", cache.to_str().expect("a text")), ("RT_CORES", "1")];
    let server = Server::run(toolchain.rt().arg("dev").current_dir(&folder), &variables);
    let address = server.address;
    let save = |text: &str| fs::write(folder.join("src/answer.ts"), text).expect("saved");
    let first = fs::read_to_string(folder.join("src/answer.ts")).expect("a module");

    let _browser = Browser::open(&format!("http://localhost:{}/watched", address.port()), &place.join("profile"));
    shown(address, |seen| seen == "1 nothing");
    save("export const answer: string = 1;\n");
    let error = shown(address, |seen| seen.contains("type::not-assignable"));
    assert!(error.starts_with("1 The build has an error") && error.contains("src/answer.ts:1:14"), "{error}");
    // The program is the one that serves, so the page stays and nothing is over it.
    save(&first);
    shown(address, |seen| seen == "1 nothing");
    save("export const answer = \"1\";\n");
    shown(address, |seen| seen == "2 nothing");
}

/// The addresses of the style sheets that `rt dev` has written for the project in `folder`.
fn sheets(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder.join(".rt/cache/dev/dev.assets")).expect("the files of the program");
    let sheets =
        files.map(|file| file.expect("a file").path()).filter(|path| path.extension().is_some_and(|end| end == "css"));
    sheets.map(|path| format!("/_a/{}", path.file_name().expect("a name").to_string_lossy())).collect()
}

#[test]
fn a_style_sheet_changes_without_loading_the_page_again() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dev-styles");
    let _ = fs::remove_dir_all(&place);
    let folder = place.join("project");
    copy_folder(&root().join("e2e/programs/dev"), &folder);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cache = place.join("cache");
    let variables = [("XDG_CACHE_HOME", cache.to_str().expect("a text")), ("RT_CORES", "1")];
    let server = Server::run(toolchain.rt().arg("dev").current_dir(&folder), &variables);
    let address = server.address;
    let save = |file: &str, text: &str| fs::write(folder.join("src").join(file), text).expect("saved");

    let first = sheets(&folder);
    assert_eq!(first.len(), 1, "{first:?}");
    let url = format!("http://localhost:{}/styled?sheet={}", address.port(), first[0]);
    let _browser = Browser::open(&url, &place.join("profile"));
    shown(address, |seen| seen == "1 rgb(1, 2, 3) 1");
    save("styled.css", "body { color: rgb(4 5 6) }\n");
    shown(address, |seen| seen == "1 rgb(4, 5, 6) 1");
    // The process before may still serve its own.
    assert_eq!(sheets(&folder).len(), 2);
    save("styled.css", "body { color: }\n");
    save("styled.css", "body { color: rgb(7 8 9) }\n");
    shown(address, |seen| seen == "1 rgb(7, 8, 9) 1");
    save("answer.ts", "export const answer = \"1\";\n");
    shown(address, |seen| seen.starts_with("2 "));
}

#[test]
fn an_island_changes_without_losing_its_state() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dev-islands");
    let _ = fs::remove_dir_all(&place);
    let folder = place.join("project");
    copy_folder(&root().join("e2e/programs/dev"), &folder);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cache = place.join("cache");
    let variables = [("XDG_CACHE_HOME", cache.to_str().expect("a text")), ("RT_CORES", "1")];
    let server = Server::run(toolchain.rt().arg("dev").current_dir(&folder), &variables);
    let address = server.address;
    let island = folder.join("src/counter.tsx");
    let first = fs::read_to_string(&island).expect("a module");

    let _browser = Browser::open(&format!("http://localhost:{}/counted", address.port()), &place.join("profile"));
    shown(address, |seen| seen == "1 p 5 typed");
    let second = first.replace("<p>", "<section>").replace("</p>", "</section>");
    fs::write(&island, &second).expect("saved");
    shown(address, |seen| seen == "1 section 5 typed");
    // A signal with another name begins again, and what was typed stays.
    let third = second.replace("count, setCount", "total, setTotal").replace("setCount(count()", "setTotal(total()");
    fs::write(&island, third.replace("{count()}", "{total()}")).expect("saved");
    shown(address, |seen| seen == "1 section 0 typed");
    // A page of the server is another page.
    let page = folder.join("src/counted.tsx");
    let text = fs::read_to_string(&page).expect("a module");
    fs::write(&page, text.replace("<title>counted", "<title>counted again")).expect("saved");
    shown(address, |seen| seen == "2 section 5 typed");
}

#[test]
fn a_file_is_served_as_it_is_in_the_project_and_its_change_loads_the_page_again() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dev-files");
    let _ = fs::remove_dir_all(&place);
    let folder = place.join("project");
    copy_folder(&root().join("e2e/programs/dev"), &folder);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cache = place.join("cache");
    let variables = [("XDG_CACHE_HOME", cache.to_str().expect("a text")), ("RT_CORES", "1")];
    let server = Server::run(toolchain.rt().arg("dev").current_dir(&folder), &variables);
    let address = server.address;
    let logo = folder.join("src/logo.png");
    // The address of the file and the bytes that it has; no other size of it was made.
    let logo_now = || {
        let mut client = Client::connect(address);
        let said = client.get("/logo").body;
        let url = said.strip_suffix(" 0").unwrap_or_else(|| panic!("other sizes: {said}")).to_owned();
        let (answer, bytes) = client.get_bytes(&url);
        assert_eq!((answer.status, answer.header("content-type")), (200, Some("image/png")));
        (url, bytes)
    };

    let (first, bytes) = logo_now();
    assert!(bytes == fs::read(&logo).expect("the file"), "other bytes");
    let _browser = Browser::open(&format!("http://localhost:{}/watched", address.port()), &place.join("profile"));
    shown(address, |seen| seen == "1 nothing");
    let other = fs::read(root().join("crates/rt-image/tests/vectors/source-180x100.png")).expect("an image");
    fs::write(&logo, &other).expect("saved");
    shown(address, |seen| seen == "2 nothing");
    let (second, bytes) = logo_now();
    assert!(second != first && bytes == other, "{second}");
}
