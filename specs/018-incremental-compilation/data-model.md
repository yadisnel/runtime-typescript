# Data model: 018 Incremental compilation and cache

See `contracts/cache-layout.md`. A key: 32 bytes. An entry: bytes and a trailing checksum. The index log: lines of
`key size last_use_unix`.
