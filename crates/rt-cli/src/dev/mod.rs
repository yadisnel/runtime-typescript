//! The parts of `rt dev`: what it tells the browser, the processes of the program and how it knows that a file
//! changed.

pub mod changes;
pub mod folder;
pub mod hub;
#[cfg(target_os = "linux")]
mod inotify;
pub mod pages;
pub mod process;
