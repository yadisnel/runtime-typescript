//! A browser that opens a page, and what the page tells its program.

use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::client::Client;

const PATIENCE: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(20);

/// Chromium with a page.
#[derive(Debug)]
pub struct Browser(Child);

impl Browser {
    /// Opens `url` with a profile of its own in `folder`.
    ///
    /// # Panics
    ///
    /// When there is no Chromium.
    #[must_use]
    pub fn open(url: &str, folder: &Path) -> Self {
        let profile = format!("--user-data-dir={}", folder.display());
        let mut command = Command::new("chromium");
        // The tests run as root in a container, where the sandbox of Chromium does not start.
        command.args(["--headless=new", "--no-sandbox", "--no-first-run", "--disable-gpu", "--disable-dev-shm-usage"]);
        command.args([&profile, url]).stdout(Stdio::null()).stderr(Stdio::null());
        Self(command.spawn().expect("the browser runs"))
    }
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
