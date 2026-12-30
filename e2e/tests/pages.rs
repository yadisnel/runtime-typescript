//! The pages of `src/routes/`, asked from outside as a browser and a robot do: layouts, loaders, error pages, metadata, what
//! comes late, and the files of the site (042 FR-006, FR-010; 067 FR-006 to FR-008; 068 FR-002, FR-004).

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const HTML: &str = "text/html; charset=utf-8";

fn pages(client: &mut Client) {
    for (path, status, parts) in [
        ("/", 200, vec!["<title>Shop</title>", "<nav>/</nav><h1>Home</h1>"]),
        ("/books/1", 200, vec!["<title>Book 1 | Shop</title>", "/books/1\"", "<h1>Kindred &lt;1&gt;</h1>"]),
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
        for part in parts {
            assert!(answer.body.contains(part), "{path} has no {part}: {}", answer.body);
        }
    }
    let moved = client.get("/books/2");
    assert_eq!(moved.header("location"), Some("/books/1"), "{moved:?}");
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

// covers 042/FR-006, 042/FR-010, 067/FR-006, 067/FR-007, 067/FR-008, 068/FR-002, 068/FR-004
#[test]
fn a_site_answers_with_its_pages_and_its_files() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("pages", &folder.join("pages"));
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    pages(&mut client);
    errors_without_a_page(&mut client);
    streams(&mut client);
    files_of_the_site(&mut client);
    assert_eq!(server.stop().code, Some(0));
}
