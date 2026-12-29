//! The native part of `rt:trace` (053). Each core puts the spans that ended in a [`spans::Buffer`] of its own, and the
//! thread of an [`exporter::Exporter`] sends those of every core to a collector as [`otlp`] writes them.
#![forbid(unsafe_code)]

pub mod calls;
pub mod exporter;
pub mod otlp;
pub mod spans;
