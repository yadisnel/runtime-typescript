# Data model: 002 Runtime engine

## Runtime configuration

| Field | Type | Default | Source |
| --- | --- | --- | --- |
| cores | u32 | affinity ∩ cgroup quota | `RT_CORES`, `server.cores` |
| pin | bool | true | `server.pin` |
| memory_per_core | bytes | (RAM − 10 %) / cores, capped by `memory.max` | `server.memory_per_core` |
| reactor_backend | `io_uring` \| `epoll` \| `linux-aio` | io_uring when available | `RT_REACTOR` |
| blocking_threads | u32 | max(4, 2 × cores) | `blocking.threads` |
| blocking_queue | u32 | 1024 per core | `blocking.queue` |
| task_quota | duration | 500 µs | `server.task_quota` |
| stall_threshold | duration | 50 ms | `server.stall_threshold` |

## Listener

| Field | Type | Rule |
| --- | --- | --- |
| name | string | Matches `LISTEN_FDNAMES` entries |
| address | socket address | IPv4, IPv6 or `[::]` dual stack |
| backlog | u32 | Default 4096 |
| steer | `cpu` \| `hash` | Default `cpu` |
| descriptors | one per core | Owned by the core |

## Handover message

A Unix datagram with `SCM_RIGHTS` carrying up to 64 descriptors and a body of lines `name\taddress\n`; the receiver
answers `ok\n` or `error <reason>\n`.
