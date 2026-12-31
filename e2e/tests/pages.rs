//! The pages of `src/routes/`, asked from outside as a browser and a robot do: layouts, loaders, error pages, metadata, what
//! comes late, and the files of the site.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::secured::certify;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done};

const HTML: &str = "text/html; charset=utf-8";
/// What the loader of `early.tsx` waits.
const WAIT: Duration = Duration::from_millis(500);

/// A page without the marks that a browser replaces its parts by.
fn unmarked(page: &str) -> String {
    let mut parts = page.split("<!--");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |text, part| match part.split_once("-->") {
        Some((mark, rest)) if mark.contains("rt-s:") => text + rest,
        _ => text + "<!--" + part,
    })
}

fn pages(client: &mut Client) {
    for (path, status, parts) in [
        ("/", 200, vec!["<title>Shop</title>", "<nav>/</nav><h1>Home</h1>"]),
        ("/books/1", 200, vec!["<title>Book 1 | Shop</title>", "/books/1\"", "\">Kindred &lt;1&gt;</h1>"]),
        ("/books/3", 404, vec!["<nav>/books/3</nav>", "<p id=\"missing\">404 No book</p>"]),
        ("/down", 503, vec!["<nav>/down</nav>", "<p id=\"wrong\">503 Closed today</p>"]),
        ("/nothing", 404, vec!["<nav>/nothing</nav>", "<p id=\"missing\">404 Not Found</p>"]),
        ("/api/missing", 404, vec!["<p id=\"missing\">404 No such thing</p>"]),
        ("/dash", 200, vec!["<h1>Today</h1><aside><p>everybody</p></aside>"]),
        ("/dash/ada", 200, vec!["<h1>Other day</h1><aside><p>ADA</p></aside>"]),
        // The loader fails when the answer has begun.
        ("/lost", 200, vec!["<i>looking</i>", "noindex", "<p id=\"missing\">404 Not Found</p>"]),
    ] {
        let answer = client.get(path);
        assert_eq!((answer.status, answer.header("content-type")), (status, Some(HTML)), "{path}");
        let body = unmarked(&answer.body);
        for part in parts {
            assert!(body.contains(part), "{path} has no {part}: {body}");
        }
    }
    let moved = client.get("/books/2");
    assert_eq!(moved.header("location"), Some("http://localhost/books/1"), "{moved:?}");
    client.send(b"POST /books/7 HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\n\r\n");
    assert_eq!(client.answer().body, "bought 7");
}

/// Who asks for no page has the error as the applications without pages give it.
fn errors_without_a_page(client: &mut Client) {
    for path in ["/nothing", "/api/missing"] {
        client.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\naccept: application/json\r\n\r\n").as_bytes());
        let answer = client.answer();
        assert_eq!(answer.status, 404, "{path}");
        assert!(!answer.body.contains("<p"), "{path}: {}", answer.body);
    }
}

fn streams(client: &mut Client) {
    let slow = client.get("/slow").body;
    let (wait, late) = (slow.find("<i>wait</i>"), slow.find("<b>late</b>"));
    assert!(wait.is_some() && wait < late, "{slow}");
}

/// The rules that a page needs are in it, with the nonce of its policy, and the whole sheets come after.
fn style_sheets(client: &mut Client) {
    let page = client.get("/books/1");
    let policy = page.header("content-security-policy").unwrap_or_default();
    let nonce = policy.split("'nonce-").nth(1).and_then(|rest| rest.split('\'').next()).unwrap_or_default();
    assert!(!nonce.is_empty(), "{policy}");
    let styles: Vec<&str> = page.body.split(&format!("<style nonce=\"{nonce}\">")).skip(1).collect();
    let [site, book] = styles[..] else { panic!("{}", page.body) };
    assert!(site.starts_with("nav{color:teal}</style>"), "{site}");
    assert!(book.starts_with(".title_") && !book.contains("color:red"), "{book}");
    let links: Vec<&str> = page.body.split("<link rel=\"stylesheet\" href=\"").skip(1).collect();
    assert_eq!(links.len(), 2, "{}", page.body);
    for link in links {
        let path = link.split('"').next().unwrap_or_default();
        let sheet = client.get(path);
        assert_eq!((sheet.status, sheet.header("content-type")), (200, Some("text/css; charset=utf-8")), "{path}");
        assert!(sheet.body.contains("{color:red}"), "{}", sheet.body);
    }
    assert!(page.body.rfind("<h1") < page.body.find("<link rel=\"stylesheet\""), "{}", page.body);
}

/// While the loader of a page waits, the client hears of its sheets and of the modules of its islands.
fn early_hints(client: &mut Client) {
    let start = Instant::now();
    let early = client.first_head("/early");
    assert_eq!(early.status, 103, "{early:?}");
    assert!(start.elapsed() < WAIT, "the hints took {:?}", start.elapsed());
    let links = early.headers.iter().filter(|(name, _)| name == "link").flat_map(|(_, value)| value.split(", "));
    let links: Vec<(&str, &str)> = links.filter_map(|link| link.strip_prefix('<')?.split_once(">; ")).collect();
    let kinds: Vec<&str> = links.iter().map(|(_, kind)| *kind).collect();
    let [sheet, module] = ["rel=preload; as=style", "rel=modulepreload"];
    assert_eq!(kinds, [sheet, sheet, module, module]);
    let page = client.answer();
    assert!(start.elapsed() >= WAIT, "the page took {:?}", start.elapsed());
    assert_eq!(page.status, 200);
    assert!(page.body.contains("><!--[-->7<!--]--></button>"), "{}", page.body);
    for (path, _) in links {
        assert!(page.body.contains(&format!("\"{path}")), "the page has no {path}: {}", page.body);
        assert_eq!(client.get(path).status, 200, "{path}");
    }
}

/// A client of HTTP/2 is told the same, in a head of its own before the one of the page.
#[test]
fn a_client_of_http2_hears_of_what_a_page_needs_before_it() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let settings = "\n[tls]\nhttp_port = 0\nmode = \"files\"\ncert = \"cert.pem\"\nkey = \"key.pem\"\n";
    let program = Toolchain::install(folder).program_set("pages", &folder.join("pages-http2"), settings);
    let place = program.parent().expect("a folder");
    certify(place, "localhost");
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    let server = Server::run_on(Command::new(&program).current_dir(place), &[("RT_CORES", "1")], address);
    let mut curl = Command::new("curl");
    curl.args(["--silent", "--show-error", "--max-time", "30", "--http2", "--cacert", "cert.pem"]);
    curl.args(["--output", "/dev/null", "--dump-header", "-", &format!("https://localhost:{}/early", address.port())]);
    let output = done(curl.current_dir(place));
    let heads = String::from_utf8(output.stdout).expect("the heads are a text");
    let heads: Vec<&str> = heads.trim_end().split("\r\n\r\n").collect();
    let [early, page] = heads[..] else { panic!("{heads:?}") };
    assert!(early.starts_with("HTTP/2 103") && page.starts_with("HTTP/2 200"), "{heads:?}");
    for (kind, count) in [("rel=preload; as=style", 2), ("rel=modulepreload", 2)] {
        assert_eq!(early.matches(kind).count(), count, "{kind}: {early}");
    }
    assert_eq!(server.stop().code, Some(0));
}

/// The image in each format, the font and the file that a page names, all of them where the page says.
fn images_and_fonts(client: &mut Client) {
    let page = client.get("/photo");
    let policy = page.header("content-security-policy").unwrap_or_default();
    assert!(policy.contains("style-src-attr 'unsafe-inline'"), "{policy}");
    let links = page.body.split(['"', ' ', ',']).filter(|part| part.starts_with("/_a/"));
    let mut kinds: Vec<String> = Vec::new();
    for link in links {
        let (file, bytes) = client.get_bytes(link);
        assert_eq!((file.status, bytes.is_empty()), (200, false), "{link}");
        kinds.extend(file.header("content-type").map(str::to_owned));
    }
    kinds.sort();
    kinds.dedup();
    let expected =
        ["font/woff2", "image/avif", "image/png", "image/webp", "text/css; charset=utf-8", "text/plain; charset=utf-8"];
    assert_eq!(kinds, expected, "{}", page.body);
    for part in
        ["<link rel=\"preload\" as=\"font\"", "imagesrcset=", "font-weight:400 900", "width=\"180\" height=\"100\""]
    {
        assert!(page.body.contains(part), "no {part}: {}", page.body);
    }
}

fn files_of_the_site(client: &mut Client) {
    for (path, kind, part) in [
        ("/sitemap.xml", "application/xml; charset=utf-8", "/books/1</loc>"),
        ("/robots.txt", "text/plain; charset=utf-8", "Disallow: /slow\n"),
        ("/manifest.webmanifest", "application/manifest+json", "\"name\":\"Shop\""),
    ] {
        let answer = client.get(path);
        assert_eq!((answer.status, answer.header("content-type")), (200, Some(kind)), "{path}");
        assert!(answer.body.contains(part), "{path}: {}", answer.body);
    }
    assert_eq!(client.get("/sitemap-1.xml").status, 404);
}

#[test]
fn a_site_answers_with_its_pages_and_its_files() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("pages", &folder.join("pages"));
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    pages(&mut client);
    errors_without_a_page(&mut client);
    streams(&mut client);
    style_sheets(&mut client);
    early_hints(&mut client);
    images_and_fonts(&mut client);
    files_of_the_site(&mut client);
    assert_eq!(server.stop().code, Some(0));
}
