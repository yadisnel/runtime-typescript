//! The native part of `rt:trace` (053). Each core puts the spans that ended in a [`spans::Buffer`] of its own, and the
//! thread of an [`exporter::Exporter`] sends those of every core to a collector as [`otlp`] writes them. Another one sends the
//! errors of the program to a tracker as [`report`] writes them. [`profile`] writes what the cores did with their CPU, and [`heap`] what their heaps hold.
#![forbid(unsafe_code)]

pub mod calls;
pub mod exporter;
pub mod heap;
pub mod otlp;
pub mod profile;
pub mod report;
pub mod spans;
