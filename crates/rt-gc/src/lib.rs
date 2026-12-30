//! The memory of one core (011): the arenas of requests and tasks, freed at once when they end, and the heap of the
//! values that outlive them, with its non-moving collector. Every type here belongs to one thread; nothing is shared
//! between cores but the table of types, which is written before the cores start.
//!
//! `rt-abi` stands on this crate, so what both read is defined here and re-exported there (D-061): the object header
//! (010 FR-001), the core context (010 FR-010) and the ids of the built-in kinds.

pub mod arena;
mod cards;
pub mod census;
pub mod chunk_map;
mod collect;
mod conservative;
pub mod core_ctx;
#[cfg(all(target_os = "linux", not(miri)))]
mod core_tls;
mod dominators;
mod finalize;
pub mod generations;
pub mod header;
pub mod heap;
mod large;
mod mark;
mod memory;
pub mod object;
mod oom;
pub mod params;
mod parked;
mod pool;
pub mod roots;
mod run;
mod secret;
pub mod size_class;
mod space;
pub mod stats;
pub mod type_info;
mod verify;
pub mod weak;

pub use arena::{Arena, ArenaGuard, ArenaId, ArenaPins, ArenaTask, TaskKind};
pub use finalize::Finalizer;
pub use heap::Heap;
pub use oom::OutOfMemory;
pub use params::GcParams;
pub use parked::{TaskContext, park, while_parked};
pub use roots::{RootHandle, RootSource, Roots};
pub use run::CollectKind;
pub use stats::HeapStats;
pub use type_info::TypeInfo;
