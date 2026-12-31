# Contract: built-in metrics

| Metric | Type | Labels |
| --- | --- | --- |
| `rt_http_requests_total` | counter | `route`, `method`, `status` (class) |
| `rt_http_request_duration_seconds` | histogram | `route`, `method` |
| `rt_http_response_bytes_total` | counter | `route` |
| `rt_http_connections_open` | gauge | `protocol` |
| `rt_http_streams_open` | gauge | |
| `rt_http2_abuse_total` | counter | `kind` (resets, pings, settings, window_updates, others, continuations, fields, stalls) |
| `rt_gc_collections_total` | counter | `kind` (minor, major), `core` |
| `rt_gc_pause_seconds` | histogram | `kind` |
| `rt_heap_bytes` | gauge | `core` |
| `rt_heap_live_bytes` | gauge | `core` |
| `rt_arena_bytes_per_request` | histogram | |
| `rt_heap_allocations_per_request` | histogram | |
| `rt_reactor_tasks_total` | counter | `core` |
| `rt_reactor_stalls_total` | counter | `core` |
| `rt_blocking_queue_length` | gauge | |
| `rt_tls_cert_expiry_seconds` | gauge, the end in seconds since 1970 | `domain` |
| `rt_core_pinned` | gauge | `core` |
| `rt_sql_queries_total`, `rt_sql_errors_total`, `rt_sql_query_duration_seconds` | counters, histogram | `database`, `statement` (fingerprint) |
| `rt_sql_pool_wait_seconds` | histogram | `database` |
| `rt_fn_calls_total`, `rt_fn_duration_seconds` | counter, histogram | `function`, `kind` |
| `rt_redis_commands_total`, `rt_redis_errors_total`, `rt_redis_command_duration_seconds` | counters, histogram | `command` |
| `rt_nats_messages_total`, `rt_nats_errors_total`, `rt_nats_request_duration_seconds` | counters, histogram | `operation` |
| `rt_cache_reads_total` | counter | `result` (hit, stale, miss) |
| `rt_cache_refreshes_total`, `rt_cache_evictions_total`, `rt_cache_invalidations_total` | counters | |
| `rt_log_dropped_total`, `rt_spans_dropped_total`, `rt_channel_dropped_total` | counters | |
| `rt_error_reports_dropped_total` | counter, in a program with `observability.errors` | |
| `rt_web_vitals_lcp_seconds`, `rt_web_vitals_inp_seconds`, `rt_web_vitals_fcp_seconds`, `rt_web_vitals_ttfb_seconds`, `rt_web_vitals_cls` | histograms, in a program with `observability.rum` | `route` |
| `rt_build_info` | gauge (1) | `version`, `rt`, `target`, `mode` |

`rt_gc_pause_seconds` has one pause for each collection and for each slice of a mark that goes on while the core is idle.
`rt_arena_bytes_per_request` and `rt_heap_allocations_per_request` count a request when its code ends; the first one has the
bytes of all its arenas. Their limits are one less than the powers of two. `rt_reactor_stalls_total` counts what the stall
detector reports. `rt_blocking_queue_length` is of the whole program. A program that `rt build` did not make has no
`rt_build_info`.

The metrics `rt_http_*` count a request when its answer ends. `route` is the pattern of the route, as `/users/:id`, and is empty
for a request without one, so that no client makes a series. `method` is one of the nine of RFC 9110 and RFC 5789, or `_OTHER`.
The status of a request whose client left before the answer is 499. `rt_http_response_bytes_total` has the bytes of the
bodies. `protocol` is `http/1.1` or `h2`, and a connection counts from the bytes that say it. A stream is open from its
request to the end of its answer. A program without a server has none of them.

`rt_http2_abuse_total` counts the connections of HTTP/2 that the server ended for abusing it. `fields` is
a list that HPACK cannot decode, or more lists past `limits.headers` or `limits.header_count` than `resets_per_second` lets,
and `others` the frames that change nothing. `stalls` counts streams: those whose client opened no window for the answer in
`limits.idle_timeout`.

`database` is the name that `useDatabase` gave to the database, `default` when it gave none, and is empty for a database without
it. `statement` is the text of the query with `?` in the place of each parameter and of each list of them. A core has 500
statements at most, and the rest go together as `other`. The time of a query does not have the wait for its connection, and
that of a query with `stream()` ends when its cursor is open. The statements of a migration are not counted.

The metrics `rt_cache_*` are of the data cache. `stale` is an old result that is given while the new one is made. An
eviction is a result that went out for the limit of bytes, and an invalidation one that a tag made old.
