# Data model: 036 `rt:sql` and its drivers

Pool per core: connections, idle list, waiters, statement caches. Migration table `rt_migrations(version, name, checksum, applied_at, duration_ms)`.

## SQL checked against the schema

Record: query hash, parameter types, columns with type and nullability, database kind and version.
