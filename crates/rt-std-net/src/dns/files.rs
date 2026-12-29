//! The files that say how this machine finds names.

use std::fs;
use std::time::SystemTime;

use crate::dns::config::{Config, Hosts};

const RESOLV_CONF: &str = "/etc/resolv.conf";
const HOSTS: &str = "/etc/hosts";

/// When the two files changed.
pub(crate) type Stamp = [Option<SystemTime>; 2];

pub(crate) fn stamp() -> Stamp {
    [RESOLV_CONF, HOSTS].map(|path| fs::metadata(path).and_then(|info| info.modified()).ok())
}

/// What the files say. One that is not there, or cannot be read, counts as an empty one.
pub(crate) fn load() -> (Stamp, Config, Hosts) {
    let stamp = stamp();
    let [config, hosts] = [RESOLV_CONF, HOSTS]
        .map(|path| fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default());
    let scope = |zone: &str| {
        let known = !zone.contains('/');
        known.then(|| fs::read_to_string(format!("/sys/class/net/{zone}/ifindex")).ok()?.trim().parse().ok()).flatten()
    };
    (stamp, Config::parse(&config, scope), Hosts::parse(&hosts))
}
