//! What the tests of the dependencies (059) share: a folder for each test, and a registry that answers from the memory
//! of the test. Everything here panics when the machine does not do what the test needs.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use rt_crypto::curve25519::Ed25519KeyPair;
use rt_encoding_core::base64;
use rt_pkg::archive::{Files, checksum, pack};
use rt_pkg::name::parts;
use rt_pkg::prepare::{Options, Session};
use rt_pkg::registry::SIGNATURE;
use rt_pkg::trouble::Trouble;
use rt_pkg::verify::{Compiled, Provenance, signed_text, signer};

/// A folder of a test, removed at its end.
pub struct Folder(pub PathBuf);

impl Folder {
    /// A folder with these files.
    ///
    /// # Panics
    ///
    /// When the folder cannot be made.
    pub fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("rt-pkg-{}-{number}", std::process::id()));
        fs::create_dir_all(&path).expect("the folder");
        let folder = Self(path.canonicalize().expect("the folder"));
        for (path, text) in files {
            folder.write(path, text);
        }
        folder
    }

    /// Writes a file, with its folders.
    ///
    /// # Panics
    ///
    /// When it cannot be written.
    pub fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(path, text).expect("the file");
    }

    /// The text of a file.
    ///
    /// # Panics
    ///
    /// When it cannot be read.
    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).expect(path)
    }

    /// The options of a session with its cache in the folder.
    pub fn options(&self) -> Options {
        Options { cache: self.0.join("cache"), is_offline: false, is_locked: false }
    }

    /// A session over the project of a folder inside.
    ///
    /// # Panics
    ///
    /// When there is no right project there.
    pub fn session(&self, folder: &str) -> Session {
        Session::open(&self.0.join(folder), self.options()).expect("a project")
    }

    /// Runs git in a folder, with an author and a date of its own.
    ///
    /// # Panics
    ///
    /// When git does not run or does not end well.
    pub fn git(&self, folder: &str, line: &[&str]) -> String {
        let mut command = Command::new("git");
        command.arg("-C").arg(self.0.join(folder)).args(["-c", "user.name=Ada", "-c", "user.email=ada@example.com"]);
        command.args(["-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"]);
        let output = command.args(line).output().expect("git runs");
        assert!(output.status.success(), "{line:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("UTF-8").trim().to_owned()
    }

    /// Leaves the files of a folder in a new commit, and gives its name.
    pub fn commit(&self, folder: &str) -> String {
        self.git(folder, &["init", "--quiet"]);
        self.git(folder, &["add", "--all"]);
        self.git(folder, &["commit", "--quiet", "--message", "a change"]);
        self.git(folder, &["rev-parse", "HEAD"])
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The code and the messages of a trouble, with its notes.
pub fn told(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Missing(message) => message.clone(),
        Trouble::Wrong(report, _) => {
            let one = |found: &rtc_diag::Diagnostic| {
                let first = format!("{}: {}", found.code, found.message);
                let lines = [first].into_iter().chain(found.notes.iter().map(|note| format!("  {note}")));
                lines.collect::<Vec<_>>().join("\n")
            };
            report.diagnostics.iter().map(one).collect::<Vec<_>>().join("\n")
        }
    }
}

/// The files of a package.
pub fn files(list: &[(&str, &str)]) -> Files {
    list.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())).collect()
}

/// A request that arrived: its first line, its fields and its body.
#[derive(Clone, Debug)]
pub struct Asked {
    /// The first line.
    pub line: String,
    /// The other lines of the head.
    pub fields: Vec<String>,
    /// The body.
    pub body: Vec<u8>,
}

impl Asked {
    /// The value of a field, whose name is in lower case.
    pub fn field(&self, name: &str) -> Option<&str> {
        let pairs = self.fields.iter().filter_map(|field| field.split_once(": "));
        pairs.into_iter().find(|(given, _)| given.eq_ignore_ascii_case(name)).map(|(_, value)| value)
    }
}

/// What a server answers: the status, the fields that are not the length, and the body.
pub type Answer = (u16, Vec<String>, Vec<u8>);

/// Reads a request; nothing when the connection ends.
///
/// # Panics
///
/// When it is not a request.
pub fn head(stream: &mut impl std::io::Read) -> Option<Asked> {
    let (mut head, mut byte) = (Vec::new(), [0]);
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).ok()? == 0 {
            return None;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).expect("UTF-8");
    let mut lines = head.lines().filter(|line| !line.is_empty()).map(str::to_owned);
    let line = lines.next().expect("a line");
    let mut asked = Asked { line, fields: lines.collect(), body: Vec::new() };
    let length = asked.field("content-length").map_or(0, |length| length.parse().expect("a length"));
    asked.body.resize(length, 0);
    stream.read_exact(&mut asked.body).ok()?;
    Some(asked)
}

/// The bytes of an answer.
pub fn encode((status, fields, body): &Answer) -> Vec<u8> {
    let (first, length) = (format!("HTTP/1.1 {status} X"), format!("Content-Length: {}\r\n\r\n", body.len()));
    let lines: Vec<&str> = [first.as_str()].into_iter().chain(fields.iter().map(String::as_str)).collect();
    let mut out = (lines.join("\r\n") + "\r\n" + &length).into_bytes();
    out.extend_from_slice(body);
    out
}

/// A server of this machine, for as long as the test runs.
///
/// # Panics
///
/// When there is no free port.
pub fn serve(answer: impl Fn(&Asked) -> Answer + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let answer = Arc::clone(&answer);
            thread::spawn(move || talk(stream, &*answer));
        }
    });
    address
}

fn talk(mut stream: TcpStream, answer: &dyn Fn(&Asked) -> Answer) {
    while let Some(asked) = head(&mut stream) {
        if stream.write_all(&encode(&answer(&asked))).is_err() {
            return;
        }
    }
}

/// When everything of the registry was published.
const PUBLISHED: &str = "2026-12-29T10:00:00Z";
/// The key in a registry, by its seed.
const SEED: u8 = 1;
/// What a version published from a workflow has among the other keys of its JSON.
pub const VERIFIED: &str = ",\"provenance\":\"verified\"";

/// What a registry says of the signature of a version, by the seed of its key.
fn seal(seed: u8, name: &str, version: &str, sum: &str, provenance: Provenance) -> String {
    let pair = Ed25519KeyPair::from_seed(&[seed; 32]);
    let value = base64(&pair.sign(signed_text(name, version, sum, PUBLISHED, provenance).as_bytes()));
    format!("\"signature\":{{\"key\":\"{}\",\"value\":\"{value}\"}}", signer(&pair.public_key()))
}

#[derive(Default)]
struct Shelf {
    /// The versions of each package, as the JSON of the registry has them.
    versions: BTreeMap<String, BTreeMap<String, String>>,
    archives: BTreeMap<String, Vec<u8>>,
    /// The field with the signature of the compiled code of a version, and its archive.
    compiled: BTreeMap<String, (String, Vec<u8>)>,
    advisories: String,
    /// The seeds of the keys that it publishes after the first one.
    seeds: Vec<u8>,
    asked: Vec<String>,
}

/// A registry of this machine.
pub struct Registry {
    /// Its address.
    pub address: String,
    shelf: Arc<Mutex<Shelf>>,
}

/// The text of a manifest: `needs` are lines of `[dependencies]`.
pub fn manifest(name: &str, version: &str, needs: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n\n[dependencies]\n{needs}\n")
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// A registry without packages.
    ///
    /// # Panics
    ///
    /// When there is no free port.
    pub fn new() -> Self {
        let shelf = Arc::new(Mutex::new(Shelf::default()));
        let shared = Arc::clone(&shelf);
        let address = serve(move |asked| shared.lock().expect("the shelf").answer(&asked.line));
        Self { address, shelf }
    }

    /// Publishes a version; `needs` are lines `name = "requirement"`, and `more` other keys of its JSON.
    pub fn publish_with(&self, name: &str, version: &str, needs: &str, more: &str) {
        let source = format!("export const version = \"{version}\";\n");
        let files = files(&[("rt.toml", &manifest(name, version, needs)), ("src/mod.ts", &source)]);
        self.put(name, version, needs, more, &files);
    }

    /// Publishes a version whose dependencies are the lines of `needs`.
    pub fn publish(&self, name: &str, version: &str, needs: &str) {
        self.publish_with(name, version, needs, "");
    }

    /// Publishes a version with these files.
    ///
    /// # Panics
    ///
    /// When the files cannot be an archive.
    pub fn put(&self, name: &str, version: &str, needs: &str, more: &str, files: &Files) {
        let archive = pack(files).expect("an archive");
        let need = |line: &str| {
            let (name, requirement) = line.split_once(" = ").expect("a dependency");
            let name = name.trim_matches('"');
            format!("\"{name}\": {requirement}")
        };
        let needs: Vec<String> = needs.lines().map(need).collect();
        let (sum, needs) = (checksum(&archive), needs.join(", "));
        let is_verified = more.contains(VERIFIED);
        let provenance = if is_verified { Provenance::Verified } else { Provenance::Unverified };
        let said = if is_verified { "" } else { ",\"provenance\":\"unverified\"" };
        let seal = seal(SEED, name, version, &sum, provenance);
        let json = format!(
            "{{\"version\":\"{version}\",\"checksum\":\"{sum}\",\"dependencies\":{{{needs}}}{more}{said},\
             \"published\":\"{PUBLISHED}\",{seal}}}"
        );
        let mut kept = self.shelf.lock().expect("the shelf");
        kept.versions.entry(name.to_owned()).or_default().insert(version.to_owned(), json);
        kept.archives.insert(archive_path(name, version), archive);
    }

    /// Leaves the compiled code of a version, signed.
    ///
    /// # Panics
    ///
    /// When the files cannot be an archive.
    pub fn compile(&self, code: &Compiled<'_>, files: &Files) {
        let archive = pack(files).expect("an archive");
        let pair = Ed25519KeyPair::from_seed(&[SEED; 32]);
        let value = base64(&pair.sign(code.signed_text(&checksum(&archive), PUBLISHED).as_bytes()));
        let field = format!("{SIGNATURE}: {} {PUBLISHED} {value}", signer(&pair.public_key()));
        let Compiled { name, version, target, toolchain, .. } = code;
        let (scope, word) = parts(name);
        let path = format!("/api/v1/packages/{scope}/{word}/{version}/ir/{target}?toolchain={toolchain}");
        self.shelf.lock().expect("the shelf").compiled.insert(path, (field, archive));
    }

    /// Changes the archive of a version without its checksum.
    ///
    /// # Panics
    ///
    /// When a test ended badly with the registry in use.
    pub fn spoil(&self, name: &str, version: &str) {
        let other = pack(&files(&[("rt.toml", "other")])).expect("an archive");
        self.shelf.lock().expect("the shelf").archives.insert(archive_path(name, version), other);
    }

    /// Changes a text of what the registry says of a version, which its signature does not follow.
    ///
    /// # Panics
    ///
    /// When the version does not have the text.
    pub fn tamper(&self, name: &str, version: &str, from: &str, to: &str) {
        let mut held = self.shelf.lock().expect("the shelf");
        let json = held.versions.get_mut(name).and_then(|all| all.get_mut(version)).expect("the version");
        assert!(json.contains(from), "{json}");
        *json = json.replace(from, to);
    }

    /// Signs a version with another key, which the registry publishes when `is_known`.
    ///
    /// # Panics
    ///
    /// When there is no such version.
    pub fn sign_again(&self, name: &str, version: &str, seed: u8, is_known: bool) {
        let mut held = self.shelf.lock().expect("the shelf");
        if is_known {
            held.seeds.push(seed);
        }
        let json = held.versions.get_mut(name).and_then(|all| all.get_mut(version)).expect("the version");
        let sum = json.split("\"checksum\":\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a checksum");
        let new = seal(seed, name, version, sum, Provenance::Unverified);
        *json = json.split("\"signature\"").next().expect("the rest").to_owned() + &new + "}";
    }

    /// Sets the advisories, which are the objects of a list of JSON.
    ///
    /// # Panics
    ///
    /// When a test ended badly with the registry in use.
    pub fn warn(&self, advisories: &str) {
        advisories.clone_into(&mut self.shelf.lock().expect("the shelf").advisories);
    }

    /// The paths that were asked for since the last time.
    ///
    /// # Panics
    ///
    /// When a test ended badly with the registry in use.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.shelf.lock().expect("the shelf").asked)
    }

    /// The lines of `rt.toml` that name it.
    pub fn table(&self) -> String {
        format!("\n[registries]\ndefault = \"{}\"\n", self.address)
    }
}

fn archive_path(name: &str, version: &str) -> String {
    let (scope, word) = parts(name);
    format!("/api/v1/packages/{scope}/{word}/{version}/archive")
}

impl Shelf {
    fn answer(&mut self, line: &str) -> Answer {
        let path = line.split(' ').nth(1).expect("a path").to_owned();
        self.asked.push(path.clone());
        if let Some((field, archive)) = self.compiled.get(&path) {
            return (200, vec![field.clone()], archive.clone());
        }
        let found = self.archives.get(&path).cloned().or_else(|| self.text(&path).map(String::into_bytes));
        found.map_or_else(|| (404, Vec::new(), Vec::new()), |body| (200, Vec::new(), body))
    }

    fn text(&self, path: &str) -> Option<String> {
        if path == "/api/v1/advisories" {
            return Some(format!("{{\"advisories\":[{}]}}", self.advisories));
        }
        if path == "/.well-known/rt-registry-keys" {
            let key = |seed: &u8| {
                let key = base64(&Ed25519KeyPair::from_seed(&[*seed; 32]).public_key());
                format!("{{\"key\":\"{key}\",\"from\":\"2026-01-01T00:00:00Z\"}}")
            };
            let keys: Vec<String> = [SEED].iter().chain(&self.seeds).map(key).collect();
            return Some(format!("{{\"keys\":[{}]}}", keys.join(",")));
        }
        let is_it = |name: &&String| {
            let (scope, word) = parts(name);
            path == format!("/api/v1/packages/{scope}/{word}")
        };
        let name = self.versions.keys().find(is_it)?;
        let versions: Vec<&str> = self.versions[name].values().map(String::as_str).collect();
        Some(format!("{{\"name\":\"{name}\",\"versions\":[{}]}}", versions.join(",")))
    }
}
