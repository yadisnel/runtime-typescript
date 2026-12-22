# Data model: 036 `rt:sql` and its drivers

Pool per core: the free connections with the time when they came back, how many are in use, and those who wait in their
order. A connection of PostgreSQL has its queries in order, each one with its step (queued, describing, executing), and
its statements with the types of their parameters and columns. One of MySQL has the same with one query at a time. Migration table `rt_migrations(version, name, checksum, applied_at, duration_ms)`.

## SQL checked against the schema

Record: query hash, parameter types, columns with type and nullability, database kind and version.
