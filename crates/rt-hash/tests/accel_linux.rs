//! The detected accelerations are the ones the kernel lists for the CPU in `/proc/cpuinfo`.
#![cfg(target_os = "linux")]

use rt_hash::accel;

/// Whether the first CPU has every one of `names` in its `flags` (`x86_64`) or `Features` (arm64) line.
fn listed(cpuinfo: &str, names: &[&str]) -> bool {
    let line = cpuinfo
        .lines()
        .find(|line| line.starts_with("flags") || line.starts_with("Features"))
        .expect("the kernel lists the CPU features");
    names.iter().all(|name| line.split_whitespace().any(|word| word == *name))
}

#[test]
fn every_acceleration_of_the_cpu_is_detected() {
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").expect("the kernel describes the CPU");
    let (crc32c, sha, adler32): (&[&str], &[&str], &[&str]) = if cfg!(target_arch = "x86_64") {
        (&["sse4_2"], &["sha_ni", "ssse3", "sse4_1"], &["ssse3"])
    } else {
        (&["crc32"], &["sha1", "sha2"], &["asimd"])
    };
    let detected = accel();
    assert_eq!(detected.crc32c, listed(&cpuinfo, crc32c));
    assert_eq!(detected.sha1, listed(&cpuinfo, sha));
    assert_eq!(detected.sha256, listed(&cpuinfo, sha));
    assert_eq!(detected.adler32, listed(&cpuinfo, adler32));
}
