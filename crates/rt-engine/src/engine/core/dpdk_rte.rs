//! Start-up of the DPDK Environment Abstraction Layer (EAL), with the `dpdk` feature.
//!
//! When the DPDK network driver is used, the shards run on DPDK lcores instead of threads the
//! engine creates. `eal::init` initializes the EAL once per process for a CPU set and an optional
//! hugetlbfs mount, and `launch_thread_loops` starts one shard thread loop on each worker lcore.
//! Without the `dpdk` feature this module is empty.


