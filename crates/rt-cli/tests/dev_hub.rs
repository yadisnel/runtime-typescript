//! What `rt dev` tells the pages of the browser (`contracts/api-rt-dev.md`).

use std::fs;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use rt_cli::dev::folder::Folder;
use rt_cli::dev::hub::{Address, Hub, Message};
use rt_cli::dev::pages::Moved;
use rt_json_core::{Object, Value};
use rt_std_http::dev::{CONTROL_LINE, SOCKET_LINE};
use rt_std_http::ws::{Conn, Event, Settings, Side};

const LONG: Duration = Duration::from_secs(20);

/// A folder for the tests of one name, removed at the end.
struct Place(PathBuf);

impl Place {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rth-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The side of the browser.
struct Page {
    protocol: Conn,
    stream: UnixStream,
    events: Vec<Event>,
}

impl Page {
    fn open(folder: &Folder) -> Self {
        let mut stream = UnixStream::connect(folder.hub()).expect("rt dev answers");
        stream.set_read_timeout(Some(LONG)).expect("a time");
        stream.write_all(SOCKET_LINE.as_bytes()).expect("written");
        let settings = Settings { side: Side::Client(|| [1, 2, 3, 4]), compress: false, max_message: 1 << 20 };
        Self { protocol: Conn::new(settings), stream, events: Vec::new() }
    }

    fn next(&mut self) -> Option<Event> {
        let mut buffer = [0; 1024];
        while self.events.is_empty() {
            let length = self.stream.read(&mut buffer).expect("read");
            if length == 0 {
                return None;
            }
            self.events = self.protocol.feed(&buffer[..length]);
        }
        Some(self.events.remove(0))
    }

    fn text(&mut self) -> String {
        match self.next() {
            Some(Event::Text(text)) => text,
            other => panic!("not a text: {other:?}"),
        }
    }

    fn write(&mut self) {
        let output = self.protocol.take_output();
        self.stream.write_all(&output).expect("written");
    }
}

fn wrong() -> Vec<Value> {
    vec![Object::from_iter([("message", Value::from("a \"text\""))]).into()]
}

const READY: &str = r#"{"type":"ready","build":1}"#;
const WRONG: &str = r#"{"type":"error","diagnostics":[{"message":"a \"text\""}]}"#;

#[test]
fn each_message_has_its_type_and_what_it_says() {
    assert_eq!(Message::Ready(Some(1)).text(), READY);
    assert_eq!(Message::Ready(None).text(), r#"{"type":"ready","build":null}"#);
    assert_eq!(Message::Building.text(), r#"{"type":"building"}"#);
    assert_eq!(Message::Reload.text(), r#"{"type":"reload"}"#);
    assert_eq!(Message::Error(wrong()).text(), WRONG);
    assert_eq!(css("/_a/a.2.css", &["/_a/a.1.css"]), r#"{"type":"css","url":"/_a/a.2.css","before":["/_a/a.1.css"]}"#);
}

fn css(url: &str, before: &[&str]) -> String {
    Message::Css(address(url, before)).text()
}

fn address(url: &str, before: &[&str]) -> Address {
    Address { url: url.to_owned(), before: before.iter().map(|url| (*url).to_owned()).collect() }
}

fn steps(all: &[(&str, &str)]) -> Vec<(String, String)> {
    all.iter().map(|(old, new)| ((*old).to_owned(), (*new).to_owned())).collect()
}

/// The style sheets that moved.
fn moved(styles: &[(&str, &str)]) -> Moved {
    Moved { styles: steps(styles), ..Moved::default() }
}

#[test]
fn a_style_sheet_changes_in_the_pages_that_are_open_and_in_those_that_come() {
    let place = Place::new("styles");
    let folder = Folder::new(&place.0).expect("a folder");
    let hub = Hub::new(&folder.hub(), true).expect("a hub");
    hub.serves(1);
    let mut page = Page::open(&folder);
    assert_eq!(page.text(), READY);
    hub.failed(wrong());
    assert_eq!(page.text(), WRONG);
    hub.changes(&moved(&[("a1", "a2"), ("b1", "b2")]));
    assert_eq!([page.text(), page.text(), page.text()], [READY.to_owned(), css("a2", &["a1"]), css("b2", &["b1"])]);
    hub.changes(&moved(&[("a2", "a3")]));
    assert_eq!([page.text(), page.text()], [READY.to_owned(), css("a3", &["a1", "a2"])]);
    // The text is again the first one, which is no longer one of those before.
    hub.changes(&moved(&[("a3", "a1")]));
    assert_eq!([page.text(), page.text()], [READY.to_owned(), css("a1", &["a2", "a3"])]);
    let mut late = Page::open(&folder);
    let expected = [READY.to_owned(), css("a1", &["a2", "a3"]), css("b2", &["b1"])];
    assert_eq!([late.text(), late.text(), late.text()], expected);
    // The pages of another build have its style sheets.
    hub.serves(2);
    let mut other = Page::open(&folder);
    assert_eq!(other.text(), Message::Ready(Some(2)).text());
    hub.building();
    assert_eq!(other.text(), Message::Building.text());
}

#[test]
fn the_code_of_an_island_changes_in_the_pages_that_are_open_and_in_those_that_come() {
    let place = Place::new("islands");
    let folder = Folder::new(&place.0).expect("a folder");
    let hub = Hub::new(&folder.hub(), true).expect("a hub");
    let islands = |all: &[(&str, &[&str])]| {
        Message::Islands(all.iter().map(|(url, before)| address(url, before)).collect()).text()
    };
    assert_eq!(
        islands(&[("/_a/a.2.js#A", &["/_a/a.1.js#A"])]),
        r#"{"type":"hmr","islands":[{"url":"/_a/a.2.js#A","before":["/_a/a.1.js#A"]}]}"#
    );
    hub.serves(1);
    let mut page = Page::open(&folder);
    assert_eq!(page.text(), READY);
    hub.changes(&Moved { styles: steps(&[("s1", "s2")]), islands: steps(&[("a1", "a2"), ("b1", "b2")]) });
    let first = [READY.to_owned(), css("s2", &["s1"]), islands(&[("a2", &["a1"]), ("b2", &["b1"])])];
    assert_eq!([page.text(), page.text(), page.text()], first);
    hub.changes(&Moved { islands: steps(&[("a2", "a3")]), ..Moved::default() });
    assert_eq!([page.text(), page.text()], [READY.to_owned(), islands(&[("a3", &["a1", "a2"])])]);
    // A page that was on its way has the code of any of those builds.
    let mut late = Page::open(&folder);
    let all = [READY.to_owned(), css("s2", &["s1"]), islands(&[("a3", &["a1", "a2"]), ("b2", &["b1"])])];
    assert_eq!([late.text(), late.text(), late.text()], all);
    hub.serves(2);
    let mut other = Page::open(&folder);
    assert_eq!(other.text(), Message::Ready(Some(2)).text());
    hub.building();
    assert_eq!(other.text(), Message::Building.text());
}

#[test]
fn the_pages_know_how_each_build_ends() {
    let place = Place::new("pages");
    let folder = Folder::new(&place.0).expect("a folder");
    let hub = Hub::new(&folder.hub(), true).expect("a hub");
    hub.serves(1);
    let mut first = Page::open(&folder);
    assert_eq!(first.text(), READY);
    hub.building();
    hub.failed(wrong());
    assert_eq!((first.text(), first.text()), (Message::Building.text(), WRONG.to_owned()));
    // A page that comes later knows it too.
    let mut second = Page::open(&folder);
    assert_eq!((second.text(), second.text()), (READY.to_owned(), WRONG.to_owned()));
    hub.unchanged();
    assert_eq!((first.text(), second.text()), (READY.to_owned(), READY.to_owned()));
    hub.failed(wrong());
    hub.serves(2);
    assert_eq!((first.text(), first.text()), (WRONG.to_owned(), Message::Reload.text()));
    let mut third = Page::open(&folder);
    assert_eq!(third.text(), Message::Ready(Some(2)).text());
    assert_eq!(hub.pages(), 3);
}

#[test]
fn without_reloads_no_page_knows_which_build_serves() {
    let place = Place::new("still");
    let folder = Folder::new(&place.0).expect("a folder");
    let hub = Hub::new(&folder.hub(), false).expect("a hub");
    hub.serves(1);
    let mut page = Page::open(&folder);
    let ready = Message::Ready(None).text();
    assert_eq!(page.text(), ready);
    hub.serves(2);
    hub.unchanged();
    hub.changes(&moved(&[("a1", "a2")]));
    hub.building();
    assert_eq!((page.text(), page.text(), page.text()), (ready.clone(), ready.clone(), ready));
    assert_eq!(page.text(), Message::Building.text());
}

fn wait_for(hub: &Hub, pages: usize) {
    let start = Instant::now();
    while hub.pages() != pages {
        assert!(start.elapsed() < LONG, "{} pages", hub.pages());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_page_that_leaves_is_forgotten() {
    let place = Place::new("leave");
    let folder = Folder::new(&place.0).expect("a folder");
    let hub = Hub::new(&folder.hub(), true).expect("a hub");
    let (mut ends, mut breaks, mut pings) = (Page::open(&folder), Page::open(&folder), Page::open(&folder));
    for page in [&mut ends, &mut breaks, &mut pings] {
        assert_eq!(page.text(), Message::Ready(None).text());
    }
    wait_for(&hub, 3);
    ends.protocol.close(Some(1000), "").expect("a code");
    ends.write();
    assert!(matches!(ends.next(), Some(Event::Close { code: 1000, .. })));
    wait_for(&hub, 2);
    drop(breaks);
    wait_for(&hub, 1);
    pings.protocol.ping(b"x").expect("a ping");
    pings.write();
    assert_eq!(pings.next(), Some(Event::Pong(b"x".to_vec())));
}

#[test]
fn a_connection_of_control_stays_and_another_one_ends() {
    let place = Place::new("control");
    let folder = Folder::new(&place.0).expect("a folder");
    let hub = Hub::new(&folder.hub(), true).expect("a hub");
    let connect = |line: &str| {
        let mut stream = UnixStream::connect(folder.hub()).expect("rt dev answers");
        stream.write_all(line.as_bytes()).expect("written");
        stream
    };
    let mut control = connect(CONTROL_LINE);
    control.set_read_timeout(Some(Duration::from_millis(100))).expect("a time");
    assert!(control.read(&mut [0]).is_err(), "nothing comes and it does not end");
    let mut other = connect("another thing that is long\n");
    other.set_read_timeout(Some(LONG)).expect("a time");
    // The rest of the line is not read, so the connection may end as reset.
    assert!(matches!(other.read(&mut [0]), Ok(0) | Err(_)));
    assert_eq!(hub.pages(), 0);
}

#[test]
fn the_folder_is_of_its_user_and_goes_away() {
    let place = Place::new("folder");
    let (left, young, other) = (place.0.join("rt-dev-1"), place.0.join("rt-dev-2"), place.0.join("other"));
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    for (path, at) in [(&left, hour_ago), (&young, SystemTime::now()), (&other, hour_ago)] {
        fs::create_dir_all(path).expect("a folder that somebody left");
        fs::File::open(path).and_then(|folder| folder.set_modified(at)).expect("its time");
    }
    let folder = Folder::new(&place.0).expect("a folder");
    assert_eq!([&left, &young, &other].map(|path| path.exists()), [false, true, true]);
    let path = folder.hub().parent().expect("a folder").to_path_buf();
    assert_eq!(fs::metadata(&path).expect("it is there").permissions().mode() & 0o777, 0o700);
    assert_ne!(folder.ready(1), folder.ready(2));
    assert_eq!(folder.handover().parent(), Some(path.as_path()));
    drop(folder);
    assert!(!path.exists());
}
