//! A small server that speaks S3, in a thread.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// A request that came.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

/// A status, some headers and a body.
pub type Reply = (u16, Vec<(&'static str, String)>, Vec<u8>);

type Handler = Box<dyn FnMut(&Request) -> Reply + Send>;

/// The server and what came to it.
pub struct Server {
    pub port: u16,
    came: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    pub fn start(handler: impl FnMut(&Request) -> Reply + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let came = Arc::new(Mutex::new(Vec::new()));
        let handler: Arc<Mutex<Handler>> = Arc::new(Mutex::new(Box::new(handler)));
        let kept = Arc::clone(&came);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (came, handler) = (Arc::clone(&kept), Arc::clone(&handler));
                std::thread::spawn(move || serve(stream, &came, &handler));
            }
        });
        Self { port, came }
    }

    /// What came since the last time.
    pub fn take(&self) -> Vec<Request> {
        std::mem::take(&mut self.came.lock().expect("no panic"))
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

fn read(stream: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut line = String::new();
    stream.read_line(&mut line).ok().filter(|read| *read > 0)?;
    let mut words = line.split(' ');
    let (method, target) = (words.next()?.to_owned(), words.next()?.to_owned());
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let (path, query) = (path.to_owned(), query.to_owned());
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
    let length = headers.get("content-length").map_or(0, |length| length.parse().expect("a length"));
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    Some(Request { method, path, query, headers, body })
}

fn serve(stream: TcpStream, came: &Mutex<Vec<Request>>, handler: &Mutex<Handler>) {
    let mut stream = BufReader::new(stream);
    while let Some(request) = read(&mut stream) {
        let (status, headers, body) = handler.lock().expect("no panic")(&request);
        let is_head = request.method == "HEAD";
        came.lock().expect("no panic").push(request);
        // The status 0 is for a server that goes away.
        if status == 0 {
            return;
        }
        let length = ("content-length", body.len().to_string());
        let has_length = headers.iter().any(|(name, _)| *name == "content-length");
        let headers = headers.into_iter().chain((!has_length).then_some(length));
        let lines: Vec<String> = headers.map(|(name, value)| format!("{name}: {value}\r\n")).collect();
        let head = format!("HTTP/1.1 {status} X\r\n{}\r\n", lines.concat());
        let body = if is_head { Vec::new() } else { body };
        if stream.get_mut().write_all(&[head.into_bytes(), body].concat()).is_err() {
            return;
        }
    }
}
