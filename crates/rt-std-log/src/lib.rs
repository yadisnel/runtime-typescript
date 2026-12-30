//! The native part of `rt:log` (038). Each core puts its entries in a [`ring`] of its own, and the thread of a
//! [`flusher`] writes those of every core to the [`output`], so a core never waits for a file.
#![forbid(unsafe_code)]

pub mod entry;
pub mod flusher;
pub mod output;
pub mod ring;
