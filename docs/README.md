# Documentation

- [Install rt](install.md)
- [First steps](getting-started.md)
- [The language](language.md): what rt accepts and what it does not
- [Pages for search engines](search-engines.md): titles, canonical URLs and `rt check --seo`
- [Differences from JavaScript](js-divergences.md), one by one
- [The keys of `rt.toml`](../contracts/manifest-schema.md)
- [The variables of the environment and the flags of an executable](../contracts/api-lifecycle.md)
- [Threat model](security/threat-model.md)

`rt help <command>` has the options of each command, and `rt explain <code>` explains a diagnostic.

## Reference of the modules

| Module | What it is for |
| --- | --- |
| `rt:http` | [Servers](../contracts/api-rt-http-server.md), [their settings](../contracts/api-rt-http-settings.md), [clients](../contracts/api-rt-http-client.md), [server functions](../contracts/api-server-functions.md) and [scheduled jobs](../contracts/api-jobs.md) |
| `rt:ui` | [Pages](../contracts/api-rt-ui.md), [islands](../contracts/api-islands.md), [forms](../contracts/api-forms.md), [links and routes](../contracts/api-router.md), [metadata](../contracts/api-metadata.md) and [assets](../contracts/api-assets.md) |
| `rt:ws`, `rt:sse` | [WebSockets](../contracts/api-rt-ws.md) and [events of the server](../contracts/api-rt-sse.md) |
| `rt:auth` | [Sessions, passwords, tokens, OAuth and passkeys](../contracts/api-rt-auth.md) |
| `rt:validate` | [Validation of values against a type](../contracts/api-rt-validate.md) |
| `rt:i18n` | [Translations and locales](../contracts/api-rt-i18n.md) |
| `rt:content` | [Collections of Markdown and MDX](../contracts/api-content.md) |
| `rt:sql` | [Queries, transactions and migrations](../contracts/api-rt-sql.md) |
| `rt:sqlite`, `rt:postgres`, `rt:mysql` | The databases: [SQLite](../contracts/api-rt-sqlite.md), [PostgreSQL](../contracts/api-rt-postgres.md), [MySQL and MariaDB](../contracts/api-rt-mysql.md) |
| `rt:redis`, `rt:nats` | [Redis](../contracts/api-rt-redis.md) and [NATS](../contracts/api-rt-nats.md) |
| `rt:storage` | [Files in S3 or in a folder](../contracts/api-rt-storage.md) |
| `rt:cache` | [Caches in memory](../contracts/api-rt-cache.md) and [of data and pages](../contracts/api-cache.md) |
| `rt:config` | [Settings of the application](../contracts/api-rt-config.md) |
| `rt:log`, `rt:metrics`, `rt:trace` | [Logs](../contracts/api-rt-log.md), [metrics and traces](../contracts/api-observability.md) |
| `rt:mail` | [Mail](../contracts/api-rt-mail.md) |
| `rt:cli` | [Arguments, prompts and colours of a command](../contracts/api-rt-cli.md) |
| `rt:core`, `rt:sync`, `rt:timer` | [Work on other cores](../contracts/api-rt-core.md), [locks and channels](../contracts/api-rt-sync.md) and [timers](../contracts/api-rt-timer.md) |
| `rt:fs`, `rt:net` | [Files](../contracts/api-rt-fs.md) and [sockets](../contracts/api-rt-net.md) |
| `rt:time`, `rt:num`, `rt:text` | [Dates](../contracts/api-rt-time.md), [numbers](../contracts/api-rt-num.md) and [text](../contracts/api-rt-text.md) |
| `rt:json`, `rt:encoding`, `rt:bytes` | [JSON](../contracts/api-rt-json.md), [other formats](../contracts/api-rt-encoding.md) and [bytes](../contracts/api-rt-bytes.md) |
| `rt:crypto` | [Hashes, signatures and encryption](../contracts/api-rt-crypto.md) |
| `rt:collections`, `rt:result` | [Maps and queues](../contracts/api-rt-collections.md) and [`Result`](../contracts/api-rt-result.md) |
| `rt:test` | [Tests and benchmarks](../contracts/api-rt-test.md) |
| `rt:comptime` | [Code that runs while the program is built](../contracts/api-rt-comptime.md) |

The members of `Array`, `String`, `Map` and the rest of the language are in [their own folder](../contracts/language).
