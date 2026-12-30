//! Where the processes of the tests ask `rt test` for a browser (055 FR-011, `contracts/api-test-process.md`), which runs
//! while its connection is open, and for the server of databases, which is one for all.

use std::hash::{BuildHasher as _, RandomState};
use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{env, process, thread};

use rt_json_core::{Object, Value, parse, to_string};

use crate::SCRIPT;
use crate::database::Container;
use crate::launch::{Browser, Engine, Options};

/// The variable that tells a process where to ask.
pub const VARIABLE: &str = "RT_TEST_SERVICE";
/// How often a browser is looked at to see whether it has ended.
const STEP: Duration = Duration::from_millis(100);
/// The longest line with which a process asks for something.
const LONGEST: u64 = 4096;

/// The door of the processes. It closes with this value.
#[derive(Debug)]
pub struct Service {
    address: SocketAddr,
    door: Arc<Door>,
}

/// What the connections share.
#[derive(Debug)]
struct Door {
    /// What a process has to say, so that no other user of the machine starts a browser.
    word: String,
    /// The image of the server of databases; empty when the project has none.
    image: String,
    /// The server, once a test has asked for it.
    database: Mutex<Option<Result<Container, String>>>,
    is_over: AtomicBool,
}

impl Door {
    /// The address of the server of databases, which the first question starts. The others wait for it.
    fn database(&self) -> Result<String, String> {
        let mut database = self.database.lock().unwrap_or_else(PoisonError::into_inner);
        let started = database.get_or_insert_with(|| Container::start(Path::new("docker"), &self.image, &self.word));
        started.as_ref().map(|container| container.address().to_owned()).map_err(Clone::clone)
    }
}

impl Service {
    /// Opens the door in a port of this machine. `image` is that of the server of databases, or empty.
    ///
    /// # Errors
    ///
    /// Those of the socket.
    pub fn open(image: &str) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        // Each state has other keys, which the system gives.
        let word = format!("{:016x}{:016x}", RandomState::new().hash_one(1), RandomState::new().hash_one(2));
        let (image, is_over) = (image.to_owned(), AtomicBool::new(false));
        let door = Arc::new(Door { word, image, database: Mutex::default(), is_over });
        let own = Arc::clone(&door);
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                if own.is_over.load(Ordering::Acquire) {
                    return;
                }
                let door = Arc::clone(&own);
                // A connection that breaks ends its browser, and nobody is there to hear why.
                thread::spawn(move || serve(&stream, &door));
            }
        });
        Ok(Self { address, door })
    }

    /// The value of [`VARIABLE`] for a process.
    #[must_use]
    pub fn place(&self) -> String {
        format!("{}/{}", self.address, self.door.word)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.door.is_over.store(true, Ordering::Release);
        // It wakes up the thread that waits for a connection.
        let _ = TcpStream::connect(self.address);
        // A thread may still have the door, and the container ends now.
        drop(self.door.database.lock().unwrap_or_else(PoisonError::into_inner).take());
    }
}

fn answer(fields: &[(&str, &str)]) -> String {
    let mut object = Object::default();
    for (name, value) in fields {
        object.insert((*name).to_owned(), Value::from(*value));
    }
    to_string(&Value::Object(object)).unwrap_or_default() + "\n"
}

/// Answers a process. A browser is there until it ends or the process does.
fn serve(mut stream: &TcpStream, door: &Door) -> io::Result<()> {
    let mut line = String::new();
    BufReader::new(stream.take(LONGEST)).read_line(&mut line)?;
    let question = said(&line, &door.word);
    if question.as_ref().is_ok_and(|question| question.get("database").and_then(Value::as_bool) == Some(true)) {
        let (name, text) = door.database().map_or_else(|error| ("error", error), |address| ("address", address));
        return stream.write_all(answer(&[(name, &text)]).as_bytes());
    }
    let asked = question.and_then(|question| asked(&question));
    let mut browser = match asked.and_then(|(engine, options)| started(engine, &options)) {
        Ok(browser) => browser,
        Err(error) => return stream.write_all(answer(&[("error", &error)]).as_bytes()),
    };
    stream.write_all(answer(&[("address", browser.address()), ("script", SCRIPT)]).as_bytes())?;
    stream.set_read_timeout(Some(STEP))?;
    loop {
        if browser.has_ended() {
            return stream.write_all(answer(&[("log", &browser.log())]).as_bytes());
        }
        match stream.read(&mut [0]) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(error) => return Err(error),
        }
    }
}

/// The question of a line, which has the word.
fn said(line: &str, word: &str) -> Result<Value, String> {
    let value = parse(line.as_bytes()).map_err(|_| "the question is not JSON".to_owned())?;
    if value.get("word").and_then(Value::as_str) != Some(word) {
        return Err("the question does not have the word of this run".to_owned());
    }
    Ok(value)
}

/// The browser that a question asks for.
fn asked(question: &Value) -> Result<(Engine, Options), String> {
    let text = |name: &str| question.get(name).and_then(Value::as_str);
    let is = |name: &str| question.get(name).and_then(Value::as_bool).unwrap_or(true);
    let engine = text("engine").and_then(Engine::of).ok_or("no browser has that name")?;
    let options = Options {
        headless: is("headless"),
        locale: text("locale").map(str::to_owned),
        is_dark: text("colorScheme") == Some("dark"),
        java_script: is("javaScript"),
    };
    Ok((engine, options))
}

fn started(engine: Engine, options: &Options) -> Result<Browser, String> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let program = engine.program(|name| env::var_os(name))?;
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder = env::temp_dir().join(format!("rt-browser-{}-{number}", process::id()));
    Browser::start(engine, &program, options, &folder)
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpStream;

    use super::{Service, asked, said};
    use crate::launch::{Engine, Options};

    #[test]
    fn a_question_says_which_browser() {
        let read = |line: &str| said(line, "secret").and_then(|question| asked(&question));
        let whole = r#"{"word":"secret","engine":"firefox","headless":false,"locale":"es","colorScheme":"dark","javaScript":false}"#;
        let options = Options { headless: false, locale: Some("es".to_owned()), is_dark: true, java_script: false };
        assert_eq!(read(whole), Ok((Engine::Firefox, options)));
        let usual = Options { headless: true, locale: None, is_dark: false, java_script: true };
        assert_eq!(read(r#"{"word":"secret","engine":"chromium"}"#), Ok((Engine::Chromium, usual)));
        assert_eq!(read(r#"{"word":"secret","engine":"other"}"#), Err("no browser has that name".to_owned()));
        assert!(read(r#"{"word":"other","engine":"chromium"}"#).is_err() && read("{").is_err());
    }

    fn answer(address: &str, question: &str) -> String {
        let mut stream = TcpStream::connect(address).expect("a connection");
        stream.write_all(format!("{question}\n").as_bytes()).expect("sent");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("an answer");
        answer
    }

    #[test]
    fn a_process_without_the_word_gets_nothing() {
        let service = Service::open("").expect("a port");
        let place = service.place();
        let (address, word) = place.split_once('/').expect("an address and a word");
        assert_eq!(word.len(), 32);
        let error = "{\"error\":\"the question does not have the word of this run\"}\n";
        assert_eq!(answer(address, "{\"word\":\"\",\"engine\":\"chromium\"}"), error);
        assert_eq!(answer(address, "{\"database\":true}"), error);
    }

    #[test]
    fn a_project_without_an_image_has_no_database() {
        let service = Service::open("").expect("a port");
        let place = service.place();
        let (address, word) = place.split_once('/').expect("an address and a word");
        let told = answer(address, &format!("{{\"word\":\"{word}\",\"database\":true}}"));
        assert!(told.starts_with("{\"error\":\"`test.database` of rt.toml has the image"), "{told}");
    }
}
