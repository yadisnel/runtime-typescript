# Contract: `rt.toml` schema

| Key | Type | Default | Owner |
| --- | --- | --- | --- |
| `package.name` | string, `[a-z][a-z0-9-]*` | required | 040 |
| `package.version` | semver | required | 040 |
| `package.rt` | semver requirement | the toolchain's major | 040, 058 |
| `package.description`, `license`, `repository`, `authors` | strings | none | 061 |
| `server.port` | i32 | 3000 (`PORT` overrides) | 014, 033 |
| `server.hostname` | an IP address, or `localhost` for `127.0.0.1` | `0.0.0.0` | 033 |
| `server.cores`, `server.pin`, `server.steer`, `server.memory_per_core`, `server.task_quota`, `server.stall_threshold` | see 002 | see 002 | 002 |
| `limits.body`, `limits.headers`, `limits.header_count`, `limits.request_timeout`, `limits.header_timeout`, `limits.idle_timeout`, `limits.h2_streams` | sizes and durations | D-035 | 033, 056 |
| `build.inline_max`, `build.embed` | size, `"auto" \| "all" \| "none"` | 100 KiB, `"auto"` | 045 |
| `build.cpu` | `"baseline" \| "x86-64-v3" \| "native" \| …` | `"baseline"` | 012, 052 |
| `build.deny_warnings` | bool | false | 016 |
| `build.cache_size` | size of the cache of the user | 10 GiB | 018 |
| `database.url`, `database.<name>.url` | string | none | 036 |
| `log.*` | see 038 | see 038 | 038 |
| `i18n.locales`, `i18n.default` | list, string | `["en"]`, `"en"` | 049 |
| `comptime.*` | see 015 | see 015 | 015 |
| `observability.health`, `live`, `metrics`, `allow` | paths or `false`, CIDR list | D-037 | 053 |
| `gc.*` | see 011 | see 011 | 011 |
| `blocking.threads`, `blocking.queue` | i32 | see 002 | 002 |
| `features.rtx` | bool | false | 040 |
| `dependencies`, `dev-dependencies` | tables | none | 059 |
| `registries` | table; `default` is the address of the registry of the packages | D-014 | 059, 061 |
| `crates` | table | none | 060 |
| `tls.mode`, `tls.domains`, `tls.email`, `tls.ca`, `tls.storage`, `tls.storage_key`, `tls.ca_account`, `tls.ca_account_key` | see 032 | `"files"` | 032 |
| `limits.h2.resets_per_second`, `limits.h2.pings_per_second`, `limits.h2.settings_per_second`, `limits.h2.window_updates_per_second`, `limits.h2.other_frames_per_second`, `limits.h2.hpack_table` | i32 above 0; a size for the table | see 033 | 033 |
| `limits.multipart_parts`, `limits.multipart_files`, `limits.multipart_part`, `limits.regex_max_steps` | see 033, 056 | see 033, 056 | 033, 056 |
| `routing.trailing_slash`, `routing.base_path`, `routing.hosts`, `[[redirects]]`, `[[rewrites]]` | see 033 | none | 033 |
| `http.client.allow`, `http.client.deny` | CIDR lists | none | 034 |
| `cache.backend`, `cache.max_bytes`, `cache.cdn_purge`, `cache.profiles.<name>` | see 066 | `"core"`, `"256MiB"` | 066 |
| `jobs.leader`, `jobs.catch_up` | see 044 | `"local"`, `"none"` | 044 |
| `telemetry.*` | see 053 | none | 053 |
| `observability.rum`, `observability.errors`, `observability.profiling` | see 053 | off | 053 |
| `security.native`, `security.native_allow`, `security.headers`, `security.csp`, `security.frame` | see 056 | `"allow"` | 056 |
| `storage.inline_types` | MIME list | images | 056 |
| `content.allow_html` | bool | false | 069 |
| `build.fonts.keep`, `build.assets.cdn` | see 045 | none | 045 |
| `workspace.members`, `workspace.exclude`, `workspace.default-members`, `workspace.allow_cycles`, `[workspace.dependencies]`, `[workspace.boundaries]` | see 059 | none | 059 |
| `[boundaries]` | layers and rules | none | 059 |
| `package.exports` | entry map | `"." = "src/mod.ts"` | 059 |
| `dependencies.policy.require_provenance` | bool | false | 061 |
| `publishing.github` | trusted publishing identity | none | 061 |
