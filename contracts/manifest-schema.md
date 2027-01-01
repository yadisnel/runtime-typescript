# Contract: `rt.toml` schema

A text has one line, except `package.description`.

| Key | Type | Default |
| --- | --- | --- |
| `package.name` | string, `[a-z][a-z0-9-]*`, with `@scope/` before it or not | required |
| `package.version` | semver | required |
| `package.rt` | semver requirement | the toolchain's major |
| `package.description`, `license`, `repository`, `authors` | strings | none |
| `package.keywords` | list of strings, for the search of the registry | none |
| `server.port` | i32 | 3000 (`PORT` overrides) |
| `server.hostname` | an IP address, or `localhost` for `127.0.0.1` | `0.0.0.0` |
| `server.trust_proxy` | a list of address blocks | none: no proxy is trusted |
| `server.cores` | i32 | the CPUs that the process may use; `RT_CORES` overrides |
| `server.pin` | bool: each thread stays on its CPU | `true` |
| `server.steer` | `"hash" \| "cpu"`: how the kernel gives connections to the cores | `"hash"` |
| `server.memory_per_core` | size | the memory of the machine or of its cgroup, less 10 %, over the cores |
| `server.task_quota` | duration: how long a task runs before it yields | `"500us"` |
| `server.stall_threshold` | duration: from when a task that does not yield is reported | `"50ms"` |
| `limits.body` | size | `"1MiB"` |
| `limits.headers` | size of all the headers | `"64KiB"` |
| `limits.header_count` | i32 | `100` |
| `limits.request_timeout` | duration | `"30s"` |
| `limits.header_timeout` | duration | `"5s"` |
| `limits.idle_timeout` | duration | `"75s"` |
| `limits.h2_streams` | i32, for each connection | `100` |
| `build.inline_max`, `build.embed` | size, `"auto" \| "all" \| "none"` | 100 KiB, `"auto"` |
| `build.cpu` | `"baseline" \| "x86-64-v3" \| "native" \| …` | `"baseline"` |
| `build.deny_warnings` | bool | false |
| `build.cache_size` | most that the cache of the user takes, and that of the project | 10 GiB |
| `database.url`, `database.<name>.url` | string | none |
| `database.migrate` | bool | false; in a development build, whether there are files in `migrations/` |
| `log.level` | a level, `off`, or several with commas, as `"info,rt:sql=debug"` | `"info"`; `RT_LOG` overrides |
| `log.format` | `"json" \| "text" \| "pretty"` | `"json"`; `"pretty"` in a development build |
| `log.output` | `"stdout"`, `"stderr"` or the path of a file | `"stdout"` |
| `log.redact` | list of names of fields whose value is hidden, besides those of passwords and tokens | none |
| `log.requests` | bool: whether each request leaves a line in the log | `true` |
| `i18n.locales`, `i18n.default` | list, string | `["en"]`, `"en"` |
| `i18n.routing` | `"none" \| "prefix"`: whether the paths start with their locale | `"none"` |
| `comptime.read` | list of the folders that `comptime` may read | none |
| `comptime.timeout` | duration | `"30s"` |
| `comptime.memory` | size | `"2GiB"` |
| `observability.health` | path or `false` | `"/_rt/health"` |
| `observability.live` | path or `false` | `"/_rt/live"` |
| `observability.metrics` | path or `false` | `"/_rt/metrics"` |
| `observability.allow` | list of address blocks that may ask those paths | every address |
| `shutdown.delay`, `shutdown.drain` | durations | `"0s"`, `"30s"` |
| `gc.heap_growth` | how much the heap grows between two whole collections, over what lives | `1.0` |
| `gc.min_threshold` | size | `"8MiB"` |
| `gc.slice` | duration: how long the collector works at a time | `"1ms"` |
| `gc.arena_block` | size, a power of two from 32 KiB to 1 MiB | `"64KiB"` |
| `blocking.threads` | i32 | twice the cores, and 4 at least |
| `blocking.queue` | i32, for each core | `1024` |
| `features.rtx` | bool | false |
| `dependencies`, `dev-dependencies` | tables | none |
| `registries` | table; `default` is the address of the registry of the packages | the registry of rt |
| `crates` | table | none |
| `tls.mode` | `"auto" \| "files" \| "off"` | `"files"` with `tls.cert`, else `"off"` |
| `tls.cert`, `tls.key` | paths of the certificate and its key, for `"files"` | none |
| `tls.domains` | list of the domains of the certificate, for `"auto"` | none |
| `tls.email` | address of the account of the authority | none |
| `tls.ca` | name of the authority, or the URL of its ACME directory | `"letsencrypt"` |
| `tls.ca_roots` | path of the roots that the authority itself is checked with | those of the system |
| `tls.ca_account`, `tls.ca_account_key` | external account that some authorities ask for | none |
| `tls.storage`, `tls.storage_key` | the folder of the certificates, and the key that seals them | none |
| `tls.http_port` | port that redirects to HTTPS, or 0 | 80 with `"auto"`, else 0 |
| `limits.h2.resets_per_second` | i32 above 0 | `100` |
| `limits.h2.pings_per_second` | i32 above 0 | `10` |
| `limits.h2.settings_per_second` | i32 above 0 | `10` |
| `limits.h2.window_updates_per_second` | i32 above 0 | `1000` |
| `limits.h2.other_frames_per_second` | i32 above 0 | `100` |
| `limits.h2.hpack_table` | size | `"4KiB"` |
| `limits.multipart_parts` | i32 | `100` |
| `limits.multipart_files` | i32 | `10` |
| `limits.multipart_part` | size | that of `limits.body` |
| `limits.regex_max_steps` | i32 | `1000000` |
| `routing.trailing_slash` | `"never" \| "always"` | none: both paths are served |
| `routing.base_path` | path before every route | none |
| `routing.hosts` | list of the hosts that have folders of routes of their own | none |
| `[[redirects]]`, `[[rewrites]]` | rules with `source` and `destination` | none |
| `http.client.allow`, `http.client.deny` | CIDR lists | none |
| `cache.backend` | `"core" \| "redis" \| "nats"` | `"core"` |
| `cache.max_bytes` | size | `"256MiB"` |
| `cache.cdn_purge` | URL that is told which tags are no longer good | none |
| `cache.profiles.<name>` | table with the durations `stale`, `revalidate` and `expire` | none |
| `jobs.leader` | `"local" \| "database" \| "redis" \| "nats"` | `"local"` |
| `jobs.catch_up` | `"none" \| "latest" \| "all"` | `"none"` |
| `jobs.storage` | path of a folder | `".rt/jobs"` |
| `telemetry.service_name`, `telemetry.otlp_endpoint` | text | none |
| `telemetry.protocol` | `"http/protobuf"` or `"http/json"` | `"http/protobuf"` |
| `telemetry.sampler` | `"always"`, `"never"`, `"parent"` or `"ratio"` | `"parent"` |
| `telemetry.ratio` | number above 0, for the sampler `"ratio"` | `1` |
| `telemetry.export_interval` | duration | `"5s"` |
| `observability.traces` | bool | true |
| `observability.errors.endpoint` | text | none |
| `observability.errors.format` | `"sentry"` or `"otlp"` | `"sentry"` |
| `observability.profiling` | bool | `false` |
| `observability.config` | bool | `false` |
| `observability.rum` | whether the pages send what they measure in the browser: a switch, or a table with `sample` | `false` |
| `observability.rum.sample` | the part of the pages that send it, a number above 0 | 0.1 |
| `security.native` | `"allow" \| "deny" \| "allow-list"`: which packages may have native code | `"allow"` |
| `security.native_allow` | list of packages, for `"allow-list"` | none |
| `security.headers` | bool: the security headers of the pages | true |
| `security.csp` | policy of the pages, or `false` | none |
| `security.hsts` | duration or `false` | `"8760h"` |
| `security.frame` | `"deny" \| "sameorigin"`, a list of origins such as `"https://partner.example"`, or `false` | `"sameorigin"` |
| `storage.inline_types` | MIME list | AVIF, GIF, JPEG, PNG and WebP images |
| `content.allow_html` | bool | false |
| `test.database` | image of PostgreSQL, MySQL or MariaDB | none |
| `build.fonts.keep` | list of ranges of characters | `["U+0020-007E"]` |
| `build.assets.cdn` | URL where the assets are served from, instead of the program | none |
| `workspace.members`, `workspace.exclude`, `workspace.default-members` | lists of folders | none |
| `workspace.allow_cycles` | bool | `false` |
| `[workspace.dependencies]` | table of dependencies that the members share | none |
| `[workspace.boundaries]` | layers and rules between the members | none |
| `[boundaries]` | layers and rules | none |
| `package.exports` | entry map | `"." = "src/mod.ts"` |
| `package.include` | patterns of the files that `rt publish` takes | `src/**`, `README.md`, `LICENSE*` |
| `dependencies.policy.require_provenance` | bool | `false` |
| `dependencies.policy.vendor` | folder with the packages of `rt vendor` | none |
| `publishing.github` | trusted publishing identity: a table with `repository`, as `org/repo`, and `workflow`, the name of its file | none |
