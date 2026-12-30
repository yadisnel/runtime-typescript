# Contract: `rt.toml` schema

| Key | Type | Default | Owner |
| --- | --- | --- | --- |
| `package.name` | string, `[a-z][a-z0-9-]*`, with `@scope/` before it or not | required | 040, 059 |
| `package.version` | semver | required | 040 |
| `package.rt` | semver requirement | the toolchain's major | 040, 058 |
| `package.description`, `license`, `repository`, `authors` | strings | none | 061 |
| `package.keywords` | list of strings, for the search of the registry | none | 061 |
| `server.port` | i32 | 3000 (`PORT` overrides) | 014, 033 |
| `server.hostname` | an IP address, or `localhost` for `127.0.0.1` | `0.0.0.0` | 033 |
| `server.trust_proxy` | a list of address blocks | none: no proxy is trusted | 033 |
| `server.cores`, `server.pin`, `server.steer`, `server.memory_per_core`, `server.task_quota`, `server.stall_threshold` | see 002 | see 002 | 002 |
| `limits.body`, `limits.headers`, `limits.header_count`, `limits.request_timeout`, `limits.header_timeout`, `limits.idle_timeout`, `limits.h2_streams` | sizes and durations | D-035 | 033, 056 |
| `build.inline_max`, `build.embed` | size, `"auto" \| "all" \| "none"` | 100 KiB, `"auto"` | 045 |
| `build.cpu` | `"baseline" \| "x86-64-v3" \| "native" \| …` | `"baseline"` | 012, 052 |
| `build.deny_warnings` | bool | false | 016 |
| `build.cache_size` | size of the cache of the user | 10 GiB | 018 |
| `database.url`, `database.<name>.url` | string | none | 036 |
| `database.migrate` | bool | false; in a development build, whether there are files in `migrations/` | 054 |
| `log.level`, `log.format`, `log.output`, `log.redact` | see 038 | see 038 | 038 |
| `log.requests` | bool: whether each request leaves a line in the log | true | 033 |
| `i18n.locales`, `i18n.default` | list, string | `["en"]`, `"en"` | 049 |
| `i18n.routing` | `"none" \| "prefix"`: whether the paths start with their locale | `"none"` | 049 |
| `comptime.*` | see 015 | see 015 | 015 |
| `observability.health`, `live`, `metrics`, `allow` | paths or `false`, CIDR list | D-037 | 053 |
| `shutdown.delay`, `shutdown.drain` | durations | 0 s, 30 s | 054 |
| `gc.*` | see 011 | see 011 | 011 |
| `blocking.threads`, `blocking.queue` | i32 | see 002 | 002 |
| `features.rtx` | bool | false | 040 |
| `dependencies`, `dev-dependencies` | tables | none | 059 |
| `registries` | table; `default` is the address of the registry of the packages | D-014 | 059, 061 |
| `crates` | table | none | 060 |
| `tls.mode`, `tls.cert`, `tls.key`, `tls.http_port`, `tls.domains`, `tls.email`, `tls.ca`, `tls.ca_roots`, `tls.storage`, `tls.storage_key`, `tls.ca_account`, `tls.ca_account_key` | see 032 | see 032 | 032 |
| `limits.h2.resets_per_second`, `limits.h2.pings_per_second`, `limits.h2.settings_per_second`, `limits.h2.window_updates_per_second`, `limits.h2.other_frames_per_second`, `limits.h2.hpack_table` | i32 above 0; a size for the table | see 033 | 033 |
| `limits.multipart_parts`, `limits.multipart_files`, `limits.multipart_part`, `limits.regex_max_steps` | see 033, 056 | see 033, 056 | 033, 056 |
| `routing.trailing_slash`, `routing.base_path`, `routing.hosts`, `[[redirects]]`, `[[rewrites]]` | see 033 | none | 033 |
| `http.client.allow`, `http.client.deny` | CIDR lists | none | 034 |
| `cache.backend`, `cache.max_bytes`, `cache.cdn_purge`, `cache.profiles.<name>` | see 066 | `"core"`, `"256MiB"` | 066 |
| `jobs.leader`, `jobs.catch_up`, `jobs.storage` | see 044 | `"local"`, `"none"`, `".rt/jobs"` | 044 |
| `telemetry.service_name`, `telemetry.otlp_endpoint` | text | none | 053 |
| `telemetry.protocol` | `"http/protobuf"` or `"http/json"` | `"http/protobuf"` | 053 |
| `telemetry.sampler` | `"always"`, `"never"`, `"parent"` or `"ratio"` | `"parent"` | 053 |
| `telemetry.ratio` | number above 0, for the sampler `"ratio"` | `1` | 053 |
| `telemetry.export_interval` | duration | `"5s"` | 053 |
| `observability.traces` | bool | true | 053 |
| `observability.errors.endpoint` | text | none | 053 |
| `observability.errors.format` | `"sentry"` or `"otlp"` | `"sentry"` | 053 |
| `observability.profiling` | bool | false | 053 |
| `observability.config` | bool | false | 039 |
| `observability.rum` | see 053 | off | 053 |
| `security.native`, `security.native_allow`, `security.headers`, `security.csp`, `security.hsts`, `security.frame` | see 056 | `"allow"`, true, see 056, `"8760h"`, `"sameorigin"` | 056 |
| `storage.inline_types` | MIME list | AVIF, GIF, JPEG, PNG and WebP images | 056 |
| `content.allow_html` | bool | false | 069 |
| `test.database` | image of PostgreSQL, MySQL or MariaDB | none | 055 |
| `build.fonts.keep` | list of ranges of characters | `["U+0020-007E"]` | 045 |
| `build.assets.cdn` | see 045 | none | 045 |
| `workspace.members`, `workspace.exclude`, `workspace.default-members`, `workspace.allow_cycles`, `[workspace.dependencies]`, `[workspace.boundaries]` | see 059 | none | 059 |
| `[boundaries]` | layers and rules | none | 059 |
| `package.exports` | entry map | `"." = "src/mod.ts"` | 059 |
| `package.include` | patterns of the files that `rt publish` takes | `src/**`, `README.md`, `LICENSE*` | 061 |
| `dependencies.policy.require_provenance` | bool | false | 061 |
| `dependencies.policy.vendor` | folder with the packages of `rt vendor` | none | 059 |
| `publishing.github` | trusted publishing identity: a table with `repository`, as `org/repo`, and `workflow`, the name of its file | none | 061 |
