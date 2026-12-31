//! The service worker of a site, for the build that lists what it keeps.

use rtc_resolve::worker::Worker;

/// The service worker of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteWorker {
    /// What its first layout asks for.
    pub rules: Worker,
    /// Its code, which reads the lists of the build from `rtSite`.
    pub code: String,
    /// What the addresses of the files start with: the one of a CDN, or the path of the application.
    pub files: String,
    /// What those of the pages start with.
    pub pages: String,
}
