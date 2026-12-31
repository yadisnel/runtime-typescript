//! Somebody who uses an application with a browser that has no JavaScript.

use std::collections::BTreeMap;
use std::net::SocketAddr;

use crate::client::{Answer, Client};

/// The value of an attribute of an element.
#[must_use]
pub fn attribute(element: &str, name: &str) -> String {
    let start = format!(" {name}=\"");
    element.split_once(&start).and_then(|(_, rest)| rest.split_once('"')).map_or("", |(value, _)| value).to_owned()
}

/// `text` as a name or a value of a form.
#[must_use]
pub fn encoded(text: &str) -> String {
    let letter = |byte: u8| {
        if byte.is_ascii_alphanumeric() { char::from(byte).to_string() } else { format!("%{byte:02X}") }
    };
    text.bytes().map(letter).collect::<Vec<_>>().concat()
}

/// A form of a page, ready to be sent.
#[derive(Clone, Debug)]
pub struct Filled {
    /// Where it goes.
    pub action: String,
    /// The names and the values, also the hidden ones.
    pub fields: Vec<(String, String)>,
}

impl Filled {
    /// The body of its request.
    #[must_use]
    pub fn body(&self) -> String {
        let pair = |(name, value): &(String, String)| encoded(name) + "=" + &encoded(value);
        self.fields.iter().map(pair).collect::<Vec<_>>().join("&")
    }
}

/// It keeps its cookies, sends forms and follows the answers.
#[derive(Clone, Debug)]
pub struct Visitor {
    /// The server.
    pub address: SocketAddr,
    /// What it reads.
    pub language: &'static str,
    /// Its cookies.
    pub cookies: BTreeMap<String, String>,
    /// Where it is.
    pub path: String,
    /// The last answer.
    pub page: Answer,
}

impl Visitor {
    /// Somebody new who opens `path`.
    #[must_use]
    pub fn open(address: SocketAddr, language: &'static str, path: &str) -> Self {
        let page = Answer { status: 0, headers: Vec::new(), body: String::new() };
        let mut visitor = Self { address, language, cookies: BTreeMap::new(), path: String::new(), page };
        visitor.go(path);
        visitor
    }

    /// The value of the header with its cookies.
    #[must_use]
    pub fn cookie(&self) -> String {
        let pairs: Vec<String> = self.cookies.iter().map(|(name, value)| format!("{name}={value}")).collect();
        pairs.join("; ")
    }

    /// Sends a request in a connection of its own, which any core may take, as a page of `origin` does, and does not
    /// follow the answer.
    ///
    /// # Panics
    ///
    /// When a cookie of the answer has no name.
    pub fn ask_from(&mut self, origin: &str, path: &str, form: Option<&str>) {
        let (language, cookie, from) = (self.language, self.cookie(), &self.path);
        let method = if form.is_some() { "POST" } else { "GET" };
        let body = form.unwrap_or_default();
        let of_form = form.map_or_else(String::new, |body| {
            let length = body.len();
            format!(
                "content-type: application/x-www-form-urlencoded\r\ncontent-length: {length}\r\n\
                 origin: {origin}\r\nreferer: {origin}{from}\r\n"
            )
        });
        let mut client = Client::connect(self.address);
        let head = format!(
            "{method} {path} HTTP/1.1\r\nhost: localhost\r\naccept: text/html\r\naccept-language: {language}\r\n\
             cookie: {cookie}\r\n{of_form}\r\n"
        );
        client.send(format!("{head}{body}").as_bytes());
        let answer = client.answer();
        for (_, value) in answer.headers.iter().filter(|(name, _)| name == "set-cookie") {
            let pair = value.split(';').next().unwrap_or_default();
            let (name, value) = pair.split_once('=').expect("a cookie");
            self.cookies.insert(name.to_owned(), value.to_owned());
        }
        path.clone_into(&mut self.path);
        self.page = answer;
    }

    /// Opens `path`, wherever it leads.
    pub fn go(&mut self, path: &str) {
        self.ask_from("http://localhost", path, None);
        self.follow();
    }

    fn follow(&mut self) {
        while let Some(next) = self.page.header("location").map(str::to_owned) {
            self.ask_from("http://localhost", next.strip_prefix("http://localhost").unwrap_or(&next), None);
        }
    }

    /// The form at `at` of the content of the page with these fields and the hidden ones that it has.
    ///
    /// # Panics
    ///
    /// When the page has no such form.
    #[must_use]
    pub fn fill(&self, at: usize, fields: &[(&str, &str)]) -> Filled {
        let content = self.page.body.split_once("<main>").expect("the content").1;
        let form = content.split("<form").nth(at + 1).and_then(|form| form.split("</form>").next()).expect("a form");
        let inputs = form.split("<input").skip(1).filter_map(|input| input.split('>').next());
        let hidden = inputs.filter(|input| attribute(input, "type") == "hidden");
        let own = hidden.map(|input| (attribute(input, "name"), attribute(input, "value")));
        let written = fields.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        let action = attribute(form.split('>').next().unwrap_or_default(), "action");
        Filled { action, fields: own.chain(written).collect() }
    }

    /// Sends the form at `at`, as [`Self::fill`] fills it, and follows the answer.
    ///
    /// # Panics
    ///
    /// When the page has no such form.
    pub fn send(&mut self, at: usize, fields: &[(&str, &str)]) {
        let filled = self.fill(at, fields);
        self.ask_from("http://localhost", &filled.action, Some(&filled.body()));
        self.follow();
    }
}
