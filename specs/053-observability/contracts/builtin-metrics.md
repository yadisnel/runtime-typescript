# Contract: built-in metrics

| Metric | Type | Labels |
| --- | --- | --- |
| `rt_http_requests_total` | counter | `route`, `method`, `status` (class) |
| `rt_http_request_duration_seconds` | histogram | `route`, `method` |
| `rt_http_response_bytes_total` | counter | `route` |
| `rt_http_connections_open` | gauge | `protocol` |
| `rt_http_streams_open` | gauge | |
| `rt_gc_collections_total` | counter | `kind` (minor, major), `core` |
| `rt_gc_pause_seconds` | histogram | `kind` |
| `rt_heap_bytes` | gauge | `core` |
| `rt_heap_live_bytes` | gauge | `core` |
| `rt_arena_bytes_per_request` | histogram | |
| `rt_heap_allocations_per_request` | histogram | |
| `rt_reactor_tasks_total` | counter | `core` |
| `rt_reactor_stalls_total` | counter | `core` |
| `rt_blocking_queue_length` | gauge | |
| `rt_core_pinned` | gauge | `core` |
| `rt_sql_queries_total`, `rt_sql_query_duration_seconds`, `rt_sql_pool_wait_seconds` | counter, histograms | `database`, `statement` (fingerprint) |
| `rt_fn_calls_total`, `rt_fn_duration_seconds` | counter, histogram | `function`, `kind` |
| `rt_log_dropped_total`, `rt_spans_dropped_total`, `rt_channel_dropped_total` | counters | |
| `rt_build_info` | gauge (1) | `version`, `rt`, `target`, `mode` |
