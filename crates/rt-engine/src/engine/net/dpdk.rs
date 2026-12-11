//! The DPDK network device of the native stack (built with the `dpdk` feature).
//!
//! [`DpdkOptions`] are always available so that the command line is the same with and
//! without DPDK. With the feature, `DpdkDevice` initializes one DPDK Ethernet port (RSS
//! across one queue pair per shard, checksum offload, TSO, LRO, hardware flow control, port
//! statistics as metrics) and `DpdkQp` is the queue pair of one shard: it receives bursts
//! of mbufs from the PMD and turns them into packets (copying, or zero-copy when the memory
//! is backed by hugetlbfs and can be mapped to IO addresses), and sends packets as mbuf
//! clusters built by its `TxBufFactory`. The DPDK structures, symbols and inline helpers
//! it uses are in `crate::engine::net::dpdk_rte`.
//!
//! The device and its queues refer to one another through raw pointers kept by their
//! pollers, timers and metrics; they live in stable heap allocations and never move once
//! those pointers are taken.

use crate::engine::util::program_options::Unused;
use crate::engine::util::program_options::{OptionGroup, Value};

/// DPDK configuration.
#[repr(C)]
pub struct DpdkOptions {
    /// The option group these options belong to.
    pub group: OptionGroup,
    /// DPDK Port Index.
    ///
    /// Default: 0.
    pub dpdk_port_index: Value<u32>,
    /// Enable hardware flow control (`on` / `off`).
    ///
    /// Default: `on`.
    pub hw_fc: Value<String>,
}



impl Default for DpdkOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl DpdkOptions {
    /// The options with their defaults, not yet linked to a group (see
    /// [`DpdkOptions::link`]).
    pub fn new() -> Self {
               {
            DpdkOptions {
                group: OptionGroup::new_unused("DPDK net options", Unused),
                dpdk_port_index: Value::new_unused("dpdk-port-index", Unused),
                hw_fc: Value::new_unused("hw-fc", Unused),
            }
        }
    }

    /// Links the group under `parent_group` and registers every value with it, in place,
    /// in declaration order.
    pub fn link(
        self: std::pin::Pin<&mut Self>,
        parent_group: Option<std::pin::Pin<&mut OptionGroup>>,
    ) {
        crate::link_option_group!(self, parent_group, group, dpdk_port_index, hw_fc);
    }
}
