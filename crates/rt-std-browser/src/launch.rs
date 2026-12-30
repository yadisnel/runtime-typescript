//! A browser that runs for a test (055 FR-011): which program it is, how it starts and what it writes.

use std::ffi::OsString;
use std::io::{BufRead as _, BufReader};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{env, fs, thread};

/// How long a browser has to say where it listens.
const PATIENCE: Duration = Duration::from_secs(30);
/// What a browser writes before the address of its protocol.
const LISTENING: &str = "listening on ";
/// How many of the last bytes that a browser writes are kept.
const KEPT: usize = 16 * 1024;
/// How many times the folder of a browser is removed: its other processes end after it, and may write in the meantime.
const REMOVALS: u32 = 20;
const PAUSE: Duration = Duration::from_millis(25);

const CHROMIUM: &[&str] = &["chromium", "chromium-browser", "google-chrome-stable", "google-chrome"];
const FIREFOX: &[&str] = &["firefox", "firefox-esr"];

/// What Chromium takes besides the folder of its profile: nothing of its own over the pages, no request that no page
/// makes, and texts that are drawn the same in every machine.
const FLAGS: &[&str] = &[
    "--remote-debugging-port=0",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-sync",
    "--disable-dev-shm-usage",
    "--disable-popup-blocking",
    "--password-store=basic",
    "--use-mock-keychain",
    "--mute-audio",
    "--hide-scrollbars",
    "--force-color-profile=srgb",
    "--font-render-hinting=none",
    "about:blank",
];

/// A browser with its protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// Through the Chrome `DevTools` Protocol.
    Chromium,
    /// Through `WebDriver` `BiDi`.
    Firefox,
}

impl Engine {
    /// The engine of a name.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "chromium" => Some(Self::Chromium),
            "firefox" => Some(Self::Firefox),
            _ => None,
        }
    }

    /// The variable with the path of its program, and the names that it has in the folders of `PATH`.
    const fn programs(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Chromium => ("RT_CHROMIUM", CHROMIUM),
            Self::Firefox => ("RT_FIREFOX", FIREFOX),
        }
    }

    /// Its program: the one that the variable says, or the first of its names in `PATH`.
    ///
    /// # Errors
    ///
    /// What to do when there is none.
    pub fn program(self, variable: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
        let (name, names) = self.programs();
        if let Some(path) = variable(name) {
            return Ok(path.into());
        }
        let folders = variable("PATH").unwrap_or_default();
        let found = names.iter().flat_map(|name| env::split_paths(&folders).map(move |folder| folder.join(name)));
        found
            .into_iter()
            .find(|path| path.is_file())
            .ok_or_else(|| format!("no `{}` is in PATH; {name} may have the path of the browser", names.join("`, `")))
    }
}

/// How a browser starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// Whether it has no window.
    pub headless: bool,
    /// The language that its pages see, when it is not that of the machine.
    pub locale: Option<String>,
    /// Whether its pages see that somebody prefers dark colours.
    pub is_dark: bool,
    /// Whether its pages run their scripts.
    pub java_script: bool,
}

/// The preferences of Firefox, which are those of all its pages.
fn preferences(options: &Options) -> String {
    let mut lines = vec![
        ("browser.shell.checkDefaultBrowser", "false".to_owned()),
        ("browser.startup.homepage_override.mstone", "\"ignore\"".to_owned()),
        ("datareporting.policy.dataSubmissionEnabled", "false".to_owned()),
        ("toolkit.telemetry.reportingpolicy.firstRun", "false".to_owned()),
        ("app.update.enabled", "false".to_owned()),
        ("extensions.update.enabled", "false".to_owned()),
        ("network.captive-portal-service.enabled", "false".to_owned()),
        ("network.connectivity-service.enabled", "false".to_owned()),
        // 0 is dark and 1 is light.
        ("layout.css.prefers-color-scheme.content-override", u8::from(!options.is_dark).to_string()),
        ("ui.caretBlinkTime", "0".to_owned()),
        ("javascript.enabled", options.java_script.to_string()),
    ];
    if let Some(locale) = &options.locale {
        lines.push(("intl.accept_languages", format!("{locale:?}")));
        lines.push(("intl.locale.requested", format!("{locale:?}")));
    }
    lines
        .iter()
        .map(|(name, value)| format!("user_pref(\"{name}\", {value});\n"))
        .fold(String::new(), |all, line| all + &line)
}

/// A browser that runs. It ends when this value does, and its folder goes with it.
#[derive(Debug)]
pub struct Browser {
    child: Child,
    folder: PathBuf,
    address: String,
    log: Arc<Mutex<String>>,
}

impl Browser {
    /// Starts `program` with its profile in `folder`, which it makes.
    ///
    /// # Errors
    ///
    /// Why it did not start, with what it wrote.
    pub fn start(engine: Engine, program: &Path, options: &Options, folder: &Path) -> Result<Self, String> {
        let cannot = |error: std::io::Error| format!("cannot run `{}`: {error}", program.display());
        fs::create_dir_all(folder).map_err(cannot)?;
        let mut command = Command::new(program);
        match engine {
            Engine::Chromium => {
                command.arg(format!("--user-data-dir={}", folder.display()));
                command.args(options.headless.then_some("--headless=new"));
                // Chromium has no sandbox for root, which is who runs the tests in a container.
                command.args(is_root().then_some("--no-sandbox")).args(FLAGS);
            }
            Engine::Firefox => {
                fs::write(folder.join("user.js"), preferences(options)).map_err(cannot)?;
                command.arg("--profile").arg(folder).args(["--no-remote", "--remote-debugging-port=0"]);
                command.args(options.headless.then_some("--headless"));
            }
        }
        let child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
        let child = child.map_err(cannot)?;
        let mut browser = Self { child, folder: folder.to_owned(), address: String::new(), log: Arc::default() };
        let (sender, address) = channel();
        if let Some(errors) = browser.child.stderr.take() {
            let log = Arc::clone(&browser.log);
            thread::spawn(move || read(errors, &log, &sender));
        }
        match address.recv_timeout(PATIENCE) {
            Ok(address) => {
                let path = if engine == Engine::Firefox { "/session" } else { "" };
                browser.address = address + path;
                Ok(browser)
            }
            Err(_) => Err(format!("`{}` did not start\n{}", program.display(), browser.log()).trim_end().to_owned()),
        }
    }

    /// The WebSocket of its protocol.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The last that it wrote.
    #[must_use]
    pub fn log(&self) -> String {
        self.log.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether it has ended by itself.
    pub fn has_ended(&mut self) -> bool {
        self.child.try_wait().is_ok_and(|status| status.is_some())
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // One that has ended already gives an error, and there is nothing else to do.
        let _ = self.child.kill();
        let _ = self.child.wait();
        for _ in 0..REMOVALS {
            if fs::remove_dir_all(&self.folder).is_ok() || !self.folder.exists() {
                return;
            }
            thread::sleep(PAUSE);
        }
    }
}

/// Keeps what a browser writes, and sends the address of its protocol.
fn read(errors: ChildStderr, log: &Mutex<String>, sender: &Sender<String>) {
    for line in BufReader::new(errors).split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line);
        if let Some((_, address)) = line.split_once(LISTENING) {
            // Whoever waited may be gone.
            let _ = sender.send(address.trim().to_owned());
        }
        let mut log = log.lock().unwrap_or_else(PoisonError::into_inner);
        log.push_str(&line);
        log.push('\n');
        if log.len() > KEPT {
            let start = log.ceil_char_boundary(log.len() - KEPT);
            log.drain(..start);
        }
    }
}

/// Whether this process is of root.
fn is_root() -> bool {
    fs::metadata("/proc/self").is_ok_and(|own| own.uid() == 0)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::{env, fs, process};

    use super::{Browser, Engine, Options, preferences};

    const OPTIONS: Options = Options { headless: true, locale: None, is_dark: false, java_script: true };

    fn folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("rt-launch-{}-{name}", process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    /// A program that does what `code` says, in place of a browser.
    fn program(folder: &Path, code: &str) -> PathBuf {
        let path = folder.join("browser");
        fs::write(&path, format!("#!/bin/sh\n{code}\n")).expect("a program");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("a program that runs");
        path
    }

    #[test]
    fn a_browser_is_the_one_of_the_variable_or_of_the_path() {
        let folder = folder("path");
        let path = folder.join("firefox-esr");
        fs::write(&path, "").expect("a file");
        let named = |name: &str| (name == "RT_CHROMIUM").then(|| OsString::from("/opt/chrome"));
        assert_eq!(Engine::Chromium.program(named), Ok("/opt/chrome".into()));
        let own = folder.clone();
        let in_path = move |name: &str| (name == "PATH").then(|| OsString::from(&own));
        assert_eq!(Engine::Firefox.program(&in_path), Ok(path));
        let missing = Engine::Chromium.program(&in_path).expect_err("no browser");
        assert!(missing.starts_with("no `chromium`, ") && missing.contains("RT_CHROMIUM"), "{missing}");
        assert_eq!((Engine::of("firefox"), Engine::of("safari")), (Some(Engine::Firefox), None));
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_browser_says_where_it_listens_and_leaves_nothing() {
        let folder = folder("start");
        let program =
            program(&folder, "echo \"$@\" >&2; echo 'DevTools listening on ws://127.0.0.1:9/a' >&2; exec sleep 60");
        let profile = folder.join("profile");
        let mut browser = Browser::start(Engine::Chromium, &program, &OPTIONS, &profile).expect("a browser");
        assert_eq!(browser.address(), "ws://127.0.0.1:9/a");
        assert!(browser.log().contains("--headless=new") && profile.is_dir(), "{}", browser.log());
        assert!(!browser.has_ended());
        drop(browser);
        assert!(!profile.exists());
        let dark = Options { is_dark: true, locale: Some("es-ES".to_owned()), ..OPTIONS };
        let browser = Browser::start(Engine::Firefox, &program, &dark, &profile).expect("a browser");
        assert_eq!(browser.address(), "ws://127.0.0.1:9/a/session");
        assert_eq!(fs::read_to_string(profile.join("user.js")).expect("the preferences"), preferences(&dark));
        drop(browser);
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_browser_that_does_not_start_says_what_it_wrote() {
        let folder = folder("wrong");
        let program = program(&folder, "echo 'no display' >&2; exit 1");
        let start = |program: &Path| Browser::start(Engine::Chromium, program, &OPTIONS, &folder.join("profile"));
        assert_eq!(
            start(&program).expect_err("no browser"),
            format!("`{}` did not start\nno display", program.display())
        );
        assert!(start(&folder.join("none")).expect_err("no browser").starts_with("cannot run "));
        fs::remove_dir_all(&folder).expect("removed");
    }

    #[test]
    fn the_preferences_of_firefox_are_those_of_the_options() {
        let light = preferences(&OPTIONS);
        assert!(light.contains("content-override\", 1);") && !light.contains("intl."), "{light}");
        let options = Options { locale: Some("es-ES".to_owned()), is_dark: true, java_script: false, headless: true };
        let dark = preferences(&options);
        for line in ["content-override\", 0);", "accept_languages\", \"es-ES\");", "javascript.enabled\", false);"] {
            assert!(dark.contains(line), "{line} is not in\n{dark}");
        }
    }
}
