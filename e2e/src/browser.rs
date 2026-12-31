//! A browser that opens a page, and what the page tells its program.

use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::client::Client;

const PATIENCE: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(20);

/// The browsers of the tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// Chromium.
    Chromium,
    /// Firefox.
    Firefox,
}

impl Engine {
    /// All of them.
    pub const ALL: [Self; 2] = [Self::Chromium, Self::Firefox];
}

/// A browser with a page.
#[derive(Debug)]
pub struct Browser(Child);

impl Browser {
    /// Opens `url` in Chromium with a profile of its own in `folder`.
    ///
    /// # Panics
    ///
    /// When there is no Chromium.
    #[must_use]
    pub fn open(url: &str, folder: &Path) -> Self {
        Self::with(Engine::Chromium, url, folder)
    }

    /// Opens `url` in `engine` with a profile of its own in `folder`.
    ///
    /// # Panics
    ///
    /// When there is no such browser.
    #[must_use]
    pub fn with(engine: Engine, url: &str, folder: &Path) -> Self {
        // Firefox does not make the folder of its profile.
        fs::create_dir_all(folder).expect("the folder of the profile");
        let mut command = match engine {
            Engine::Chromium => chromium(folder),
            Engine::Firefox => firefox(folder),
        };
        command.arg(url).stdout(Stdio::null()).stderr(Stdio::null());
        Self(command.spawn().expect("the browser runs"))
    }
}

fn chromium(folder: &Path) -> Command {
    let mut command = Command::new("chromium");
    // The tests run as root in a container, where the sandbox of Chromium does not start.
    command.args(["--headless=new", "--no-sandbox", "--no-first-run", "--disable-gpu", "--disable-dev-shm-usage"]);
    command.arg(format!("--user-data-dir={}", folder.display()));
    command
}

fn firefox(folder: &Path) -> Command {
    let mut command = Command::new("firefox");
    command.args(["--headless", "--no-remote", "--profile"]).arg(folder);
    command
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Waits until the page has told `/seen` of its program something that is `right`, and gives it.
///
/// # Panics
///
/// When it does not in 30 seconds.
pub fn shown(address: SocketAddr, right: impl Fn(&str) -> bool) -> String {
    let start = Instant::now();
    loop {
        let seen = Client::connect(address).get("/seen").body;
        if right(&seen) {
            return seen;
        }
        assert!(start.elapsed() < PATIENCE, "the page shows {seen:?}");
        thread::sleep(STEP);
    }
}
