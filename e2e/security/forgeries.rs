//! The requests that another site sends with the cookies of a person: an action refuses each of them, from a page and
//! from a form, and does nothing.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const HERE: &str = "http://localhost";
const ELSEWHERE: &str = "https://evil.example";

/// How a page sends an action: with its script, or with a form that needs none.
#[derive(Clone, Copy, Debug)]
enum Way {
    Script,
    Form,
}

/// What a request says of who sends it.
#[derive(Clone, Copy, Debug)]
struct Sender<'a> {
    /// Where the browser says that it comes from.
    origin: Option<&'a str>,
    /// The site in the words of `Sec-Fetch-Site`.
    site: Option<&'a str>,
    /// The token of the cookie.
    cookie: Option<&'a str>,
    /// The token that the request repeats.
    given: Option<&'a str>,
}

/// The program, with the paths of its functions and the tokens of two people.
struct Visit {
    client: Client,
    count: String,
    like: String,
    tokens: [String; 2],
}

impl Visit {
    fn new(server: &Server) -> Self {
        let mut client = Client::connect(server.address);
        let mut home = || {
            let lines: Vec<String> = client.get("/").body.split('\n').map(str::to_owned).collect();
            let [count, like, token, _] = lines.try_into().expect("the four lines of the page");
            (count, like, token)
        };
        let ((count, like, one), (_, _, other)) = (home(), home());
        assert_ne!(one, other, "each person has a token");
        Self { client, count, like, tokens: [one, other] }
    }

    /// Sends the action as `sender` does.
    fn send(&mut self, way: Way, sender: Sender) -> Answer {
        let (kind, accept, body) = match way {
            Way::Script => ("application/json", "application/json", "{\"post\":1,\"by\":\"ana\"}".to_owned()),
            Way::Form => {
                let token = sender.given.map_or_else(String::new, |token| format!("&rt-csrf={token}"));
                ("application/x-www-form-urlencoded", "text/html", format!("post=1&by=ana{token}"))
            }
        };
        let header = |name: &str, value: Option<String>| value.map(|value| format!("{name}: {value}\r\n"));
        let repeated = sender.given.filter(|_| matches!(way, Way::Script)).map(str::to_owned);
        let headers = [
            header("origin", sender.origin.map(str::to_owned)),
            header("sec-fetch-site", sender.site.map(str::to_owned)),
            header("cookie", sender.cookie.map(|token| format!("__Host-rt-csrf={token}"))),
            header("x-rt-csrf", repeated),
        ];
        let headers: String = headers.into_iter().flatten().collect();
        let (path, length) = (&self.like, body.len());
        let request = format!(
            "POST {path} HTTP/1.1\r\nhost: localhost\r\ncontent-type: {kind}\r\naccept: {accept}\r\n\
             content-length: {length}\r\n{headers}\r\n{body}"
        );
        self.client.send(request.as_bytes());
        self.client.answer()
    }

    /// How many times the action has run.
    fn count(&mut self) -> String {
        self.client.get(&format!("{}?i=1", self.count)).body
    }
}

#[test]
fn an_action_refuses_what_another_site_sends() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("functions", &folder.join("forgeries"));
    // One core, so that the count is that of all the requests.
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut visit = Visit::new(&server);
    let [own, other] = visit.tokens.clone();
    let wrong = "A".repeat(own.len());
    let right = Sender { origin: Some(HERE), site: None, cookie: Some(&own), given: Some(&own) };
    let forged = [
        ("no token", Sender { given: None, ..right }),
        ("no cookie", Sender { cookie: None, ..right }),
        ("neither of them", Sender { cookie: None, given: None, ..right }),
        ("a wrong token", Sender { given: Some(&wrong), ..right }),
        ("a part of the token", Sender { given: Some(&own[1..]), ..right }),
        ("a token that is none, in both places", Sender { cookie: Some("x"), given: Some("x"), ..right }),
        ("the token of another session", Sender { given: Some(&other), ..right }),
        ("the cookie of another session", Sender { cookie: Some(&other), ..right }),
        ("another site", Sender { origin: Some(ELSEWHERE), ..right }),
        ("another port", Sender { origin: Some("http://localhost:1"), ..right }),
        ("a page without an origin", Sender { origin: Some("null"), ..right }),
        ("another site that hides its origin", Sender { origin: None, site: Some("cross-site"), ..right }),
        ("a neighbour that hides its origin", Sender { origin: None, site: Some("same-site"), ..right }),
    ];
    for way in [Way::Script, Way::Form] {
        for (what, sender) in forged {
            let answer = visit.send(way, sender);
            assert_eq!(answer.status, 403, "{way:?}, {what}: {answer:?}");
        }
    }
    assert_eq!(visit.count(), "0", "a request that is refused does nothing");
    // The same requests with nothing wrong go through, so the ones before were refused for what they had.
    assert_eq!(visit.send(Way::Script, right).status, 200);
    assert_eq!(visit.send(Way::Form, right).status, 303);
    assert_eq!(visit.count(), "2");
    assert_eq!(server.stop().code, Some(0));
}
