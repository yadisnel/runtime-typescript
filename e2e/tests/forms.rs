//! The forms of a page in a browser: called by an island, sent without JavaScript, and with comments that show before
//! the server has them.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::browser::{Browser, shown};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;
use rt_e2e::visitor::Visitor;

/// What `src/told.ts` of the program tells.
const SEEN: [&str; 26] = [
    "calls 1, button sends A with post true | send false",
    "name=A true The length must be 2 or more., email=bad true We do not tell it + Must have the format email., \
     password=5 true The length must be 10 or more.",
    "Ada 1, 1 ada@example.com, the same page true",
    "name=Ada null , email=ada@example.com null We do not tell it, password=13 null ",
    "Somebody has this email, Ada 1 0",
    "by itself nobody 1, name=D true The length must be 2 or more., email=ada@example.com null We do not tell it, \
     password=13 null ",
    "Somebody has this email, name=Dan null , email=ada@example.com null We do not tell it, password=13 null ",
    "Dan 2, none, name=first null , email= null We do not tell it, password=0 null , 2 ada@example.com \
     dan@example.com",
    "elsewhere nobody 3, button send false",
    "after it Dan 2 3",
    "photo sea 300000 nothing whole",
    "echo the same",
    "saved 500, refused 500, shown 500, different 500",
    "twice 0, lost 0, refused and there 0, saved and there 500",
    "plain /plain nobody 3, none, 2 ada@example.com dan@example.com, ready 0",
    "name=B true The length must be 2 or more., email=bad true We do not tell it + Must have the format email., \
     password=0 true The length must be 10 or more.",
    "plain /plain nobody 0, Somebody has this email, 2 ada@example.com dan@example.com, ready 0",
    "name=Bea null , email=ada@example.com null We do not tell it, password=0 null ",
    "plain /plain Bea 3, none, 3 ada@example.com dan@example.com bea@example.com, ready 0",
    "name=first null , email= null We do not tell it, password=0 null ",
    "leaves at home, leave at left, the same button true, /left",
    "sent nobody 3, later nobody, told true, written again false",
    "name=C true The length must be 2 or more., email=bad true We do not tell it + Must have the format email., \
     password=0 true The length must be 10 or more.",
    "again nobody, name=first null , email= null We do not tell it, password=0 null ",
    "errors ",
    "end",
];

#[test]
fn a_page_takes_what_its_form_left_once() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forms-result");
    let program = Toolchain::install(&place).program("forms", &place);
    let server = Server::start(&program, &[("RT_CORES", "2"), ("RT_SECRET", "a secret that only this test has")]);
    let mut visitor = Visitor::open(server.address, "en", "/result");
    let told = |visitor: &Visitor, text: &str| {
        let line = format!("<p>{text}, once, wrong: email name password</p>");
        assert!(visitor.page.body.contains(&line), "{line}: {:?}", visitor.page);
    };
    told(&visitor, "nothing");
    visitor.send(0, &[("name", "A"), ("email", "ada@example.com"), ("password", "a long password")]);
    told(&visitor, "refused");
    visitor.send(0, &[("name", "Ada"), ("email", "ada@example.com"), ("password", "a long password")]);
    told(&visitor, "Ada is in");
    visitor.go("/result");
    told(&visitor, "nothing");
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn a_person_sends_the_forms_of_a_page() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forms");
    let _ = std::fs::remove_dir_all(&place);
    let program = Toolchain::install(&place).program("forms", &place);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let url = format!("http://localhost:{}/", server.address.port());
    let _browser = Browser::open(&url, &place.join("profile"));
    let seen = shown(server.address, |seen| seen.ends_with("end"));
    assert_eq!(seen.lines().collect::<Vec<_>>(), SEEN);
}
