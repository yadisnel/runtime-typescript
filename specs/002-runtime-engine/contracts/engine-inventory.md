# Contract: what the copy keeps and removes

| Engine module | State | Used by |
| --- | --- | --- |
| `core/` (reactor, backends, tasks, futures, timers, `smp`, `sharded`, `alien`, memory, file, fstream, semaphores, gates, queues, metrics, Prometheus, thread pool, cgroup, resource, signal, stall detector) | kept | 002, 011, 030, 031, 053 |
| `core/scollectd*.rs`, `core/dpdk_rte.rs` | removed | |
| `coroutine/` | kept | 009 (async lowering uses its generator and `maybe_yield`) |
| `http/` | kept | 033, 034 |
| `websocket/` | kept | 035 |
| `json/` | kept | 053 (metrics JSON) |
| `lz4/` | removed with `rpc/` | |
| `net/posix_stack.rs`, `net/api.rs`, `net/socket_address.rs`, `net/inet_address.rs`, `net/ipv4_address.rs`, `net/ipv6_address.rs`, `net/unix_address.rs`, `net/socket_defs.rs`, `net/stack.rs`, `net/udp.rs`, `net/config.rs`, `net/const_.rs`, `net/byteorder.rs`, `net/hash.rs`, `net/net.rs`, `net/node_ptr.rs`, `net/packet_data_source.rs` | kept or adapted | 032 |
| `net/native_stack*.rs`, `net/tcp.rs`, `net/tcp_stack.rs`, `net/ip.rs`, `net/ip_checksum.rs`, `net/arp.rs`, `net/dhcp.rs`, `net/ethernet.rs`, `net/packet.rs`, `net/packet_util.rs`, `net/toeplitz.rs`, `net/proxy.rs`, `net/virtio*.rs`, `net/dpdk*.rs`, `net/md5.rs`, `net/tls.rs`, `net/dns.rs` | removed | |
| `rpc/` | removed | |
| `testing/` | kept | 055 |
| `util/` | kept | all |
