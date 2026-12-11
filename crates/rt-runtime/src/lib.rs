//! The runtime of rt programs (002): it starts one engine thread per core and gives the standard library its cores,
//! listeners, handover, signals, blocking pool and hooks.

#![forbid(unsafe_code)]

pub mod cores;
