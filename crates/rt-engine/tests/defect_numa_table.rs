//! The shard-to-NUMA-node table has one entry per shard, in shard order.
#![allow(unsafe_code)]
#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use rt_engine::engine::core::reactor::engine;
use rt_engine::engine::core::smp::Smp;
use rt_engine::engine_thread_test_case;

engine_thread_test_case!(the_numa_table_has_one_entry_per_shard, {
    // SAFETY: on this shard's reactor thread; the reference is used for this call only.
    let smp = unsafe { (*engine()).smp() };
    let table = smp.shard_to_numa_node_mapping().to_vec();
    assert_eq!(table.len(), Smp::count() as usize, "{table:?}");
});
